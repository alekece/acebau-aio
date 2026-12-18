import { mkdirSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import createClient from 'openapi-fetch';

import type { paths } from '../src/lib/api/schema.js';
import { test as base } from './coverage.js';
import type { Client } from './seed.js';
import { servicesStack as stack } from './services-setup.js';
import { CHECKOUT, inDatabase, launch, launchApi, listeningAddress, stop } from './stack.js';

export { expect } from './coverage.js';

/** How long the API and the web app of a worker may take to answer, once the API is built. */
const START_TIMEOUT = 60_000;

/** Empties every table but the record of the migrations that ran, and restarts their identifiers from 1. */
const EMPTY_TABLES = `DO $$ BEGIN
	EXECUTE (
		SELECT 'TRUNCATE ' || string_agg(format('%I', tablename), ', ') || ' RESTART IDENTITY CASCADE'
		FROM pg_tables
		WHERE schemaname = 'public' AND tablename <> '_sqlx_migrations'
	);
END $$;`;

/** The services a worker's tests run against. */
interface Services {
	/** The address of its web app, built for production, which forwards `/api` to its API. */
	url: string;
	/** The address of its API. */
	apiUrl: string;
	/** Brings its data back to what the migrations leave, without any stored file. */
	reset: () => void;
}

/**
 * Playwright's `test` against the real API. Each worker runs its own API, over its own database in the checkout's
 * stack, and its own server of the built web app, which `page` opens. Each test starts from the data the migrations
 * leave, and seeds what it needs or reads what it saved through `api`, a client of that API.
 *
 * The stack's database must run and the API be built first, which `prepareStack` does.
 */
export const test = base.extend<{ api: Client }, { services: Services }>({
	services: [
		// eslint-disable-next-line no-empty-pattern -- Playwright reads the fixtures a fixture needs from this pattern.
		async ({}, use, workerInfo) => {
			const name = `test-${workerInfo.workerIndex}`;
			const database = `acebau_test_${workerInfo.workerIndex}`;
			const storage = join(stack.directory, name, 'storage');
			rmSync(join(stack.directory, name), { recursive: true, force: true });
			mkdirSync(storage, { recursive: true });
			inDatabase(stack, 'psql', [
				'--dbname=acebau',
				'--quiet',
				`--command=DROP DATABASE IF EXISTS ${database} WITH (FORCE)`,
				`--command=CREATE DATABASE ${database}`
			]);

			const apiLog = join(name, 'api.log');
			const webLog = join(name, 'web.log');
			const api = launchApi(
				CHECKOUT,
				stack,
				{
					port: 0,
					database,
					storage,
					log: apiLog
				},
				{ ...process.env, RUST_LOG: 'info' }
			);
			const processes = [api];
			try {
				const address = await listeningAddress(
					api,
					join(stack.directory, apiLog),
					/address=(127\.0\.0\.1:\d+)/,
					START_TIMEOUT
				);
				const apiUrl = `http://${address}`;
				const web = launch(
					CHECKOUT,
					stack,
					webLog,
					'pnpm',
					[
						'--dir',
						join(CHECKOUT, 'web'),
						'exec',
						'vite',
						'preview',
						'--host',
						'127.0.0.1',
						'--port',
						String(stack.ports.web + workerInfo.parallelIndex),
						// Every worker serves the same build, which Vite would otherwise refuse to serve twice.
						'--bypass-lock'
					],
					{ ...process.env, API_URL: apiUrl }
				);
				processes.push(web);
				const url = await listeningAddress(
					web,
					join(stack.directory, webLog),
					/Local:\s+(http:\/\/127\.0\.0\.1:\d+)/,
					START_TIMEOUT
				);

				const migrated = inDatabase(stack, 'pg_dump', [
					`--dbname=${database}`,
					'--data-only',
					'--exclude-table-data=_sqlx_migrations'
				]);

				await use({
					url,
					apiUrl,
					reset() {
						inDatabase(
							stack,
							'psql',
							[`--dbname=${database}`, '--quiet', '--single-transaction', '--set=ON_ERROR_STOP=1'],
							`${EMPTY_TABLES}\n${migrated}`
						);
						rmSync(storage, { recursive: true, force: true });
						mkdirSync(storage);
					}
				});
			} finally {
				await stop(processes);
			}
		},
		{ scope: 'worker', timeout: 2 * START_TIMEOUT }
	],
	baseURL: async ({ services }, use) => use(services.url),
	api: [
		async ({ services }, use) => {
			services.reset();
			await use(createClient<paths>({ baseUrl: services.apiUrl }));
		},
		{ auto: true }
	]
});
