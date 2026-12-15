import { createHash } from 'node:crypto';

// Ports in the checkout range that Chrome refuses to open (`ERR_UNSAFE_PORT`).
const BLOCKED_PORTS = [4190, 5060, 5061];

/** The port of the `offset`th slot above 4173: the first one Chrome does not block. */
export function portAt(offset: number): number {
	let port = 4174 + offset;
	while (BLOCKED_PORTS.includes(port)) port++;
	return port;
}

/** The port a checkout serves its build on, stable for its path and never one Chrome blocks. */
export function checkoutPort(cwd: string): number {
	return portAt(createHash('sha256').update(cwd).digest().readUInt16BE() % 1000);
}
