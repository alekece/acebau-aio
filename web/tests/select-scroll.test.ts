import { expect, test } from './services.js';

test('keeps the page scroll position and scrolling available while a select is open', async ({
	page
}) => {
	await page.setViewportSize({ width: 430, height: 480 });
	await page.addInitScript(() => localStorage.setItem('PARAGLIDE_LOCALE', 'fr'));

	await page.goto('/settings?tab=display');
	const length = page.getByLabel('Longueur');
	await length.scrollIntoViewIfNeeded();
	const scrollPosition = await page.evaluate(() => window.scrollY);
	expect(scrollPosition).toBeGreaterThan(0);

	await length.click();
	const metres = page.getByRole('option', { name: 'm', exact: true });
	await expect(metres).toBeVisible();
	expect(await page.evaluate(() => window.scrollY)).toBe(scrollPosition);
	await expect(length).toBeInViewport();

	await metres.click();
	await expect(length).toHaveText('m');

	await length.click();
	await expect(page.getByRole('listbox')).toBeVisible();
	const beforeWheel = await page.evaluate(() => window.scrollY);
	await page.mouse.move(215, 10);
	await page.mouse.wheel(0, -100);
	await expect.poll(() => page.evaluate(() => window.scrollY)).toBeLessThan(beforeWheel);
});
