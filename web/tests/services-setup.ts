import { join } from 'node:path';
import { CHECKOUT, prepareStack, stackOf, stopStack } from './stack.js';

// The browser suite owns a Compose project distinct from both development and preview.
const directory = join(CHECKOUT, 'target', 'browser-tests');
export const servicesStack = { ...stackOf(directory), directory };

/** Provides a database for the duration of the browser suite. */
export default async function setup() {
	const teardown = () => stopStack(servicesStack);
	try {
		prepareStack(CHECKOUT, servicesStack);
		return teardown;
	} catch (error) {
		await teardown();
		throw error;
	}
}
