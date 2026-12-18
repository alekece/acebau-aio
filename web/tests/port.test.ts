import { expect, test } from '@playwright/test';
import { checkoutPort, portAt, stackPorts } from './port';

test('no slot of the range lands on a port Chrome blocks', () => {
	const ports = Array.from({ length: 1000 }, (_, offset) => portAt(offset));

	expect(ports).not.toContain(4190);
	expect(ports).not.toContain(5060);
	expect(ports).not.toContain(5061);
});

test('a checkout keeps its port and differs from a sibling', () => {
	expect(checkoutPort('/work/a')).toBe(checkoutPort('/work/a'));
	expect(checkoutPort('/work/a')).not.toBe(checkoutPort('/work/b'));
});

test("a checkout's stack keeps its ports, apart from its build, the development ports and a sibling's", () => {
	const ports = stackPorts('/work/a');
	const all = [ports.web, ports.api, ports.database];

	expect(stackPorts('/work/a')).toEqual(ports);
	expect(new Set([...all, checkoutPort('/work/a'), 5173, 8080, 5432]).size).toBe(7);
	expect(stackPorts('/work/b')).not.toEqual(ports);
});
