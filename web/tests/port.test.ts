import { expect, test } from '@playwright/test';
import { checkoutPort, portAt } from './port';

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
