import { createHash } from 'node:crypto';
import { createServer, type AddressInfo } from 'node:net';

// Ports in the checkout range that Chrome refuses to open (`ERR_UNSAFE_PORT`).
const BLOCKED_PORTS = [4190, 5060, 5061];

/** The port of the `offset`th slot above 4173: the first one Chrome does not block. */
export function portAt(offset: number): number {
	let port = 4174 + offset;
	while (BLOCKED_PORTS.includes(port)) port++;
	return port;
}

/** The slot of a checkout among 1000, stable for its path. */
function slotOf(path: string): number {
	return createHash('sha256').update(path).digest().readUInt16BE() % 1000;
}

/** The port a checkout serves its build on, stable for its path and never one Chrome blocks. */
export function checkoutPort(cwd: string): number {
	return portAt(slotOf(cwd));
}

/**
 * The ports the isolated stack of the checkout at `root` listens on, stable for its path: each in its own range, away
 * from the build's, from the development ports and from those Chrome blocks.
 */
export function stackPorts(root: string): { web: number; api: number; database: number } {
	const slot = slotOf(root);

	return { web: 7001 + slot, api: 17001 + slot, database: 27001 + slot };
}

/** A port no process listens on now, which the system picked. */
export function freePort(): Promise<number> {
	return new Promise((resolve, reject) => {
		const server = createServer();

		server.on('error', reject);
		server.listen(0, '127.0.0.1', () => {
			const { port } = server.address() as AddressInfo;
			server.close(() => resolve(port));
		});
	});
}
