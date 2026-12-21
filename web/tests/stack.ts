/**
 * The isolated stack of a checkout: its own PostgreSQL, API and web app development server, seeded with synthetic data,
 * on ports, a database and a file storage that neither the development stack nor another checkout uses. It runs in
 * the background until stopped.
 *
 * `pnpm stack start|status|stop [checkout]` from `web/`, or `startStack` and `stopStack` from a script or Playwright.
 * The checkout defaults to this file's; another one, such as a pull request's from before the stack existed, gets its
 * database from this file's `compose.yaml`.
 */
import {
	execFileSync,
	spawn,
	type ExecFileSyncOptionsWithStringEncoding
} from 'node:child_process';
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
import { stripVTControlCharacters } from 'node:util';

import { stackPorts } from './port.ts';
import { seed } from './seed.ts';

/** The checkout this file belongs to, whose `compose.yaml` runs every stack's database. */
export const CHECKOUT = fileURLToPath(new URL('../..', import.meta.url));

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
		return execFileSync('ps', ['-o', 'lstart=', '-p', String(pid)], {
			encoding: 'utf8',
			env: { ...process.env, LC_ALL: 'C', TZ: 'UTC' }
		}).trim();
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

/** Runs the database's Docker Compose `args` on the stack's own project, showing its output unless `options` say otherwise. */
function compose(
	stack: Stack,
	args: string[],
	options: ExecFileSyncOptionsWithStringEncoding = { encoding: 'utf8', stdio: 'inherit' }
): string {
	return execFileSync(
		'docker',
		['compose', '--project-name', stack.project, '--file', join(CHECKOUT, 'compose.yaml'), ...args],
		{ ...options, env: { ...process.env, DATABASE_PORT: String(stack.ports.database) } }
	);
}

/**
 * Runs the PostgreSQL client program `command` with `args` in the stack's database container, giving it `input`, and
 * returns its output; throws with its errors when it fails.
 */
export function inDatabase(stack: Stack, command: string, args: string[], input?: string): string {
	return compose(stack, ['exec', '--no-TTY', 'database', command, '--username=acebau', ...args], {
		encoding: 'utf8',
		input,
		stdio: 'pipe'
	});
}

/**
 * Starts `command` from the checkout at `root` in its own process group, detached from this one, logging to `log` in
 * the stack's directory.
 */
export function launch(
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

/** Returns the address the running server announced, or fails if it stopped or timed out. */
export async function listeningAddress(
	launched: Launched,
	log: string,
	address: RegExp,
	timeout: number
) {
	const deadline = Date.now() + timeout;
	while (Date.now() < deadline && isAlive(launched)) {
		const match = address.exec(stripVTControlCharacters(readFileSync(log, 'utf8')));
		if (match) return match[1];
		await sleep(200);
	}
	throw new Error(`The server did not announce a listening address; see ${log}.`);
}

/** Waits until `url` answers, failing when `launched` exits first or the timeout passes. */
export async function waitFor(url: string, launched: Launched, log: string, timeout: number) {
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

/** Starts the database of the stack of the checkout at `root`, unless it runs, and builds its API. */
export function prepareStack(root: string, stack: Stack): void {
	compose(stack, ['up', '--detach', '--wait', 'database']);
	execFileSync('cargo', ['build', '--locked', '--bin', 'acebau-api'], {
		cwd: root,
		stdio: 'inherit'
	});
}

/**
 * Starts an API of the checkout at `root` on `port`, over the stack's database named `database`, keeping its files in
 * `storage` and logging to `log` in the stack's directory. It never reads the checkout's `config.toml`.
 */
export function launchApi(
	root: string,
	stack: Stack,
	{
		port,
		database,
		storage,
		log
	}: { port: number; database: string; storage: string; log: string },
	env = process.env
): Launched {
	// Every setting the API would read from a file comes from here instead, so the development data stays out of reach.
	const environment = { ...env };
	delete environment.ACEBAU_CONFIG;

	return launch(
		root,
		stack,
		log,
		'cargo',
		['run', '--locked', '--bin', 'acebau-api', '--', 'serve'],
		{
			...environment,
			ACEBAU_HOST: '127.0.0.1',
			ACEBAU_PORT: String(port),
			ACEBAU_DATABASE_URL: `postgres://acebau:acebau-local-only@127.0.0.1:${stack.ports.database}/${database}`,
			ACEBAU_STORAGE_DIR: storage
		}
	);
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
	prepareStack(root, stack);

	const apiUrl = `http://127.0.0.1:${stack.ports.api}`;

	const api = launchApi(root, stack, {
		port: stack.ports.api,
		database: 'acebau',
		storage: join(stack.directory, 'storage'),
		log: 'api.log'
	});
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
		{ ...process.env, API_URL: apiUrl }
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

/** Stops the processes in `launched` that still run, and waits until they have stopped. */
export async function stop(launched: Launched[]) {
	// Only signals a group the stack started: after a crash or a restart, its identifier may lead another one.
	for (const { pid } of launched.filter(isAlive)) {
		try {
			process.kill(-pid, 'SIGTERM');
		} catch {
			// Stopped meanwhile.
		}
	}

	const deadline = Date.now() + 10_000;
	while (Date.now() < deadline && launched.some(isAlive)) {
		await sleep(200);
	}
}

/** Stops the stack's API and web app, if they run. */
async function stopProcesses(stack: Stack) {
	const processes = processesOf(stack);
	if (processes === undefined) return;

	await stop([processes.api, processes.web]);
	rmSync(join(stack.directory, 'processes.json'));
}

/** Stops a stack and deletes its database and files, which only it uses. */
export async function stopStack(root: string | Stack = CHECKOUT): Promise<void> {
	const stack = typeof root === 'string' ? stackOf(root) : root;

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
