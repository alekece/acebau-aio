import { created, setBusinessDates } from './seed.js';
import { expect, test } from './services.js';

const desktop = { width: 1440, height: 900 };
const narrow = { width: 390, height: 844 };

test.use({ viewport: desktop });

test('finds both returns for a month and restores the list when returning', async ({
	api,
	context,
	page
}, testInfo) => {
	async function capture(name: string) {
		if (!process.env.PLAYWRIGHT_EVIDENCE) return;
		for (const viewport of [desktop, narrow]) {
			await page.setViewportSize(viewport);
			await page.screenshot({
				path: testInfo.outputPath(name + '-' + viewport.width + '.png'),
				animations: 'disabled'
			});
		}
		await page.setViewportSize(desktop);
	}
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
	await setBusinessDates(api);
	for (const month of ['07', '08', '09', '10', '11', '12']) {
		created(await api.POST('/api/declarations', { body: { period: `2020-${month}-01` } }));
	}
	const { declarations: returns } = created(
		await api.POST('/api/declarations', { body: { period: '2020-04-01' } })
	);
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
	await entry('TVA').getByRole('link').click();
	await expect(page.getByRole('heading', { name: /TVA.*avril 2020/ })).toBeVisible();
	await capture('vat-detail');
	await page.goBack();
	await expect(search).toHaveValue('avril 2020');
	await expect(page.getByText('2 déclarations', { exact: true })).toBeVisible();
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
	await capture('urssaf-detail');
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
	const deposit = page.getByRole('columnheader', { name: 'Date de dépôt' });
	const picker = page.getByRole('button', { name: 'Colonnes' });
	await picker.click();
	await page.getByRole('menuitemcheckbox', { name: 'Date de dépôt' }).click();
	await page.keyboard.press('Escape');
	await expect(deposit).toHaveCount(0);

	const period = page.getByRole('columnheader', { name: 'Période' });
	await period.getByRole('button').click();
	await period.getByRole('button').click();
	await choose('Lignes par page', '5 par page');
	await page.getByTitle('Page suivante').click();
	const first = table.getByRole('link').first();
	await expect(first).toHaveText(/juillet 2020/);
	await first.click();
	await expect(page.getByRole('heading', { name: 'Urssaf · juillet 2020' })).toBeVisible();

	const anotherTab = await context.newPage();
	try {
		await anotherTab.goto('/declarations');
		await expect(anotherTab.getByRole('columnheader', { name: 'Période' })).toBeVisible();
		const date = anotherTab.getByRole('columnheader', { name: 'Date de dépôt' });
		await expect(date).toHaveCount(0);
		await anotherTab.getByRole('button', { name: 'Colonnes' }).click();
		await anotherTab.getByRole('menuitemcheckbox', { name: 'Date de dépôt' }).click();
		await anotherTab.keyboard.press('Escape');
		await expect(date).toBeVisible();
	} finally {
		await anotherTab.close();
	}

	await page.goBack();
	await expect(first).toHaveText(/juillet 2020/);
	await expect(period).toHaveAttribute('aria-sort', 'descending');
	await expect(page.getByRole('combobox', { name: 'Lignes par page' })).toHaveText('5 par page');
	await expect(deposit).toBeVisible();
	await capture('filtered-return');

	await page.setViewportSize({ width: 375, height: 750 });
	await expect(search).toBeVisible();
	await expect(page.getByRole('button', { name: /Filtres/ })).toBeInViewport();
	await expect(page.getByRole('tablist')).toHaveCount(0);
	await expect(page.getByText('À traiter', { exact: true })).toHaveCount(0);
	expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(375);
});
