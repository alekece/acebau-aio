/**
 * The isolated stack of a checkout: its own PostgreSQL, API and web app development server, seeded with synthetic data,
 * on ports, a database and a file storage that neither the development stack nor another checkout uses. It runs in
 * the background until stopped.
 *
 * `pnpm stack start|status|stop [checkout]` from `web/`, or `startStack` and `stopStack` from a script or Playwright.
 * The checkout defaults to this file's; another one, such as a pull request's from before the stack existed, gets its
 * database from this file's `compose.yaml`.
 */
import { execFileSync, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
	closeSync,
	existsSync,
	mkdirSync,
	openSync,
	readFileSync,
	rmSync,
	writeFileSync
} from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { stackPorts } from './port.ts';
import { seed } from './seed.ts';

/** The checkout this file belongs to, whose `compose.yaml` runs every stack's database. */
const CHECKOUT = fileURLToPath(new URL('../..', import.meta.url));

/** How long the API may take to start, its first build in a new checkout included. */
const START_TIMEOUT = 15 * 60_000;

/** Where a checkout's stack listens and keeps its state. */
export interface Stack {
	/** The Docker Compose project of its database, which names its container and volume. */
	project: string;
	ports: { web: number; api: number; database: number };
	/** The address of its web app, which forwards `/api` to its API. */
	url: string;
	/** Its file storage, its logs and the processes it runs. */
	directory: string;
}

/** The stack of the checkout at `root`, whether it runs or not. */
export function stackOf(root = CHECKOUT): Stack {
	const path = resolve(root);
	const project = `acebau-stack-${createHash('sha256').update(path).digest('hex').slice(0, 8)}`;
	const ports = stackPorts(path);

	return {
		project,
		ports,
		url: `http://127.0.0.1:${ports.web}`,
		directory: join(tmpdir(), project)
	};
}

/** A process the stack started, which leads its own process group, and when it started. */
type Launched = { pid: number; started: string };

/** The processes a stack runs. */
type Processes = { api: Launched; web: Launched };

function processesOf(stack: Stack): Processes | undefined {
	const file = join(stack.directory, 'processes.json');

	return existsSync(file) ? (JSON.parse(readFileSync(file, 'utf8')) as Processes) : undefined;
}

/** When the process `pid` started, if it runs. */
function startOf(pid: number): string | undefined {
	try {
		return execFileSync('ps', ['-o', 'lstart=', '-p', String(pid)], { encoding: 'utf8' }).trim();
	} catch {
		return undefined;
	}
}

/** Whether `launched` still runs, rather than another process that reused its identifier. */
function isAlive(launched: Launched): boolean {
	return startOf(launched.pid) === launched.started;
}

/** Whether the stack's API and web app both run. */
export function isRunning(stack: Stack): boolean {
	const processes = processesOf(stack);

	return processes !== undefined && isAlive(processes.api) && isAlive(processes.web);
}

/** Runs the database's Docker Compose `args` on the stack's own project. */
function compose(stack: Stack, args: string[]) {
	execFileSync(
		'docker',
		['compose', '--project-name', stack.project, '--file', join(CHECKOUT, 'compose.yaml'), ...args],
		{
			env: { ...process.env, DATABASE_PORT: String(stack.ports.database) },
			stdio: 'inherit'
		}
	);
}

/**
 * Starts `command` from the checkout at `root` in its own process group, detached from this one, logging to `log` in
 * the stack's directory.
 */
function launch(
	root: string,
	stack: Stack,
	log: string,
	command: string,
	args: string[],
	env: NodeJS.ProcessEnv
) {
	const output = openSync(join(stack.directory, log), 'a');
	const child = spawn(command, args, {
		cwd: root,
		detached: true,
		stdio: ['ignore', output, output],
		env
	});
	closeSync(output);
	child.unref();

	return { pid: child.pid!, started: startOf(child.pid!)! } satisfies Launched;
}

function sleep(milliseconds: number) {
	return new Promise((resolve) => setTimeout(resolve, milliseconds));
}

/** Waits until `url` answers, failing when `launched` exits first or the timeout passes. */
async function waitFor(url: string, launched: Launched, log: string, timeout: number) {
	const deadline = Date.now() + timeout;

	while (Date.now() < deadline) {
		if (!isAlive(launched)) throw new Error(`It stopped before answering at ${url}; see ${log}.`);

		try {
			if ((await fetch(url)).ok) return;
		} catch {
			// Not listening yet.
		}

		await sleep(500);
	}

	throw new Error(`Nothing answered at ${url} in time; see ${log}.`);
}

/**
 * Starts the stack of the checkout at `root` and seeds it when its database is empty; does nothing when it already
 * runs. Its API never reads the checkout's `config.toml`.
 */
export async function startStack(root = CHECKOUT): Promise<Stack> {
	const stack = stackOf(root);
	if (isRunning(stack)) return stack;

	await stopProcesses(stack);
	mkdirSync(join(stack.directory, 'storage'), { recursive: true });
	compose(stack, ['up', '--detach', '--wait', 'database']);
	execFileSync('cargo', ['build', '--locked', '--bin', 'acebau-api'], {
		cwd: root,
		stdio: 'inherit'
	});

	// Every setting the API would read from a file comes from here instead, so the development data stays out of reach.
	const environment = { ...process.env };
	delete environment.ACEBAU_CONFIG;
	const apiUrl = `http://127.0.0.1:${stack.ports.api}`;

	const api = launch(
		root,
		stack,
		'api.log',
		'cargo',
		['run', '--locked', '--bin', 'acebau-api', '--', 'serve'],
		{
			...environment,
			ACEBAU_HOST: '127.0.0.1',
			ACEBAU_PORT: String(stack.ports.api),
			ACEBAU_DATABASE_URL: `postgres://acebau:acebau-local-only@127.0.0.1:${stack.ports.database}/acebau`,
			ACEBAU_STORAGE_DIR: join(stack.directory, 'storage')
		}
	);
	const web = launch(
		root,
		stack,
		'web.log',
		'pnpm',
		[
			'--dir',
			join(root, 'web'),
			'exec',
			'vite',
			'dev',
			'--host',
			'127.0.0.1',
			'--port',
			String(stack.ports.web),
			'--strictPort'
		],
		{ ...environment, API_URL: apiUrl }
	);
	writeFileSync(
		join(stack.directory, 'processes.json'),
		JSON.stringify({ api, web } satisfies Processes)
	);

	try {
		await waitFor(`${apiUrl}/api/health`, api, join(stack.directory, 'api.log'), START_TIMEOUT);
		await seed(apiUrl);
		await waitFor(stack.url, web, join(stack.directory, 'web.log'), 60_000);
	} catch (error) {
		await stopProcesses(stack);
		throw error;
	}

	return stack;
}

/** Stops the stack's API and web app, if they run. */
async function stopProcesses(stack: Stack) {
	const processes = processesOf(stack);
	if (processes === undefined) return;

	// Only signals a group the stack started: after a crash or a restart, its identifier may lead another one.
	for (const launched of [processes.api, processes.web].filter(isAlive)) {
		try {
			process.kill(-launched.pid, 'SIGTERM');
		} catch {
			// Stopped meanwhile.
		}
	}

	const deadline = Date.now() + 10_000;
	while (Date.now() < deadline && [processes.api, processes.web].some(isAlive)) {
		await sleep(200);
	}

	rmSync(join(stack.directory, 'processes.json'));
}

/** Stops the stack of the checkout at `root` and deletes its database and files, which only it uses. */
export async function stopStack(root = CHECKOUT): Promise<void> {
	const stack = stackOf(root);

	await stopProcesses(stack);
	compose(stack, ['down', '--volumes']);
	rmSync(stack.directory, { recursive: true, force: true });
}

if (import.meta.main) {
	const [command, checkout] = process.argv.slice(2);
	// pnpm runs the script from `web/`: a relative checkout is relative to where it was called from.
	const root = checkout ? resolve(process.env.INIT_CWD ?? process.cwd(), checkout) : CHECKOUT;
	const stack = stackOf(root);

	if (command === 'start') {
		await startStack(root);
		console.log(`The stack runs at ${stack.url}; its logs are in ${stack.directory}.`);
	} else if (command === 'status') {
		console.log(isRunning(stack) ? `The stack runs at ${stack.url}.` : 'The stack is stopped.');
	} else if (command === 'stop') {
		await stopStack(root);
		console.log('The stack is stopped and its data deleted.');
	} else {
		console.error('Usage: pnpm stack start|status|stop [checkout]');
		process.exitCode = 2;
	}
}
