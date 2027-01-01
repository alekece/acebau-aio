import { expect, test } from '@playwright/test';

for (const [locale, settings, status] of [
	['fr', 'Paramètres', 'API disponible'],
	['en', 'Settings', 'API available']
]) {
	test(`the sidebar groups links by activity and omits API status in ${locale}`, async ({
		page
	}) => {
		await page.addInitScript((value) => localStorage.setItem('PARAGLIDE_LOCALE', value), locale);
		await page.route('**/api/health', (route) => route.fulfill({ status: 204 }));
		await page.route(/\/api\/(machines|machine-models|environments)(\?|$)/, (route) =>
			route.fulfill({ json: { records: [] } })
		);
		await page.goto('/machines', { waitUntil: 'networkidle' });

		const sidebar = page.locator('[data-sidebar="sidebar"]');
		await expect(sidebar.locator('[data-sidebar="group-label"]')).toHaveText([
			locale === 'fr' ? 'Atelier' : 'Workshop',
			locale === 'fr' ? 'Opérations' : 'Operations',
			'Finance'
		]);
		const groups = sidebar.locator('[data-sidebar="group"]');
		await expect(groups.first().getByRole('link')).toHaveText(
			locale === 'fr' ? ['Parc', 'Composants', 'Produits'] : ['Fleet', 'Components', 'Products']
		);
		await expect(groups.nth(1).getByRole('link')).toHaveText(['Stock']);
		await expect(groups.nth(1).getByRole('link')).toHaveAttribute('href', '/stock');
		await expect(groups.last().getByRole('link')).toHaveText(
			locale === 'fr'
				? ['Comptabilité', 'Déclarations', 'Banque']
				: ['Accounting', 'Declarations', 'Bank']
		);
		await expect(sidebar.getByRole('link', { name: settings })).toBeVisible();
		await expect(sidebar.getByText(status, { exact: true })).toHaveCount(0);
	});
}
