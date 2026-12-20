import { expect, test } from '@playwright/test';

for (const [locale, settings, status] of [
	['fr', 'Paramètres', 'API disponible'],
	['en', 'Settings', 'API available']
]) {
	test(`the sidebar leaves out API status in ${locale}`, async ({ page }) => {
		await page.addInitScript((value) => localStorage.setItem('PARAGLIDE_LOCALE', value), locale);
		await page.route('**/api/health', (route) => route.fulfill({ status: 204 }));
		await page.route(/\/api\/(machines|machine-models|environments)(\?|$)/, (route) =>
			route.fulfill({ json: { records: [] } })
		);
		await page.goto('/machines', { waitUntil: 'networkidle' });

		const sidebar = page.locator('[data-sidebar="sidebar"]');
		await expect(sidebar.getByRole('link', { name: settings })).toBeVisible();
		await expect(sidebar.getByText(status, { exact: true })).toHaveCount(0);
	});
}
