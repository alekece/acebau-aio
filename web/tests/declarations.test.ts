import { created } from './seed.js';
import { expect, test } from './services.js';

test('finds both returns for a month and restores the list when returning', async ({
	api,
	page
}) => {
	created(
		await api.POST('/api/receipts', {
			body: {
				collection_date: '2020-04-04',
				customer: 'Lodge',
				origin: 'Orbit',
				activity: 'Design',
				nature: 'Plan',
				payment_method: 'Carte',
				net: '10',
				vat: '2',
				gross: '12'
			}
		})
	);
	const returns = created(await api.POST('/api/declarations', { body: { period: '2020-04-01' } }));
	const urssaf = returns.find((row) => row.authority === 'urssaf')!;
	const params = { path: { id: urssaf.id } };
	created(
		await api.POST('/api/declarations/{id}/filing', {
			params,
			body: { filing_date: '2020-05-28', amount: '85', figures: [] }
		})
	);
	created(
		await api.POST('/api/declarations/{id}/settlement', {
			params,
			body: { payment: '2020-06-02' }
		})
	);

	await page.goto('/accounting');
	await page.getByRole('link', { name: 'Déclarations', exact: true }).click();
	const search = page.getByRole('searchbox');
	const table = page.getByRole('table');
	const entry = (authority: string) =>
		table.getByRole('row', { name: new RegExp(`avril 2020 · ${authority}`) });
	await search.fill('avril 2020');
	await expect(page.getByText('2 déclarations', { exact: true })).toBeVisible();
	await expect(entry('TVA')).toContainText('En préparation');
	const filed = entry('Urssaf');
	await expect(filed).toContainText('Payée');
	await expect(filed).toContainText('28/05/2020');
	await expect(filed).toContainText('02/06/2020');
	await expect(filed).toContainText(/85,00\s*€/);

	await page.getByRole('button', { name: 'Filtres' }).click();
	const choose = async (label: string, value: string) => {
		await page.getByRole('combobox', { name: label, exact: true }).click();
		await page.getByRole('option', { name: value, exact: true }).click();
	};
	await choose('Organisme', 'Urssaf');
	await page.keyboard.press('Escape');
	await expect(page.getByText('1 déclaration', { exact: true })).toBeVisible();
	await expect(entry('TVA')).toHaveCount(0);

	const link = filed.getByRole('link');
	await link.focus();
	await page.keyboard.press('Enter');
	await expect(page.getByRole('heading', { name: 'Urssaf · avril 2020' })).toBeVisible();
	await page.locator('a[href="/accounting"]').first().click();
	await expect(page.getByRole('heading', { name: /Comptabilité/ })).toBeVisible();
	await page.goBack();
	await expect(page.getByRole('heading', { name: 'Urssaf · avril 2020' })).toBeVisible();
	await page
		.getByRole('navigation', { name: /Fil d.Ariane/ })
		.getByRole('link', { name: 'Déclarations' })
		.click();
	await expect(search).toHaveValue('avril 2020');
	await expect(page.getByText('1 déclaration', { exact: true })).toBeVisible();

	await search.fill('');
	await page.getByRole('button', { name: /Filtres/ }).click();
	await choose('Année', '2020');
	await choose('Mois', 'avril');
	await choose('Statut', 'Payée');
	await expect(page.getByText('1 résultat', { exact: true })).toBeVisible();
	await page.getByRole('button', { name: 'Réinitialiser' }).click();
	await choose('Année', '2020');
	await choose('Organisme', 'Urssaf');
	await page.keyboard.press('Escape');
	await choose('Lignes par page', '5 par page');
	await page.getByTitle('Page suivante').click();
	const first = table.getByRole('link').first();
	await expect(first).toHaveText(/juillet 2020/);
	await first.click();
	await expect(page.getByRole('heading', { name: 'Urssaf · juillet 2020' })).toBeVisible();
	await page.goBack();
	await expect(first).toHaveText(/juillet 2020/);

	await page.setViewportSize({ width: 375, height: 750 });
	await expect(search).toBeVisible();
	await expect(page.getByRole('button', { name: /Filtres/ })).toBeInViewport();
	await expect(page.getByRole('tablist')).toHaveCount(0);
	await expect(page.getByText('À traiter', { exact: true })).toHaveCount(0);
	expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(375);
});
