import type { Page, TestInfo } from '@playwright/test';

import { created, setBusinessDates } from './seed.js';
import { expect, test } from './services.js';

const desktop = { width: 1440, height: 900 };
const narrow = { width: 390, height: 844 };

test.use({ viewport: desktop, locale: 'fr-FR' });

async function capture(page: Page, testInfo: TestInfo, name: string) {
	if (!process.env.PLAYWRIGHT_EVIDENCE) return;
	const previous = page.viewportSize() ?? desktop;
	for (const viewport of [desktop, narrow]) {
		await page.setViewportSize(viewport);
		await page.screenshot({
			path: testInfo.outputPath(name + '-' + viewport.width + '.png'),
			animations: 'disabled'
		});
	}
	await page.setViewportSize(previous);
}

test('finds both returns for a month and restores the list when returning', async ({
	api,
	context,
	page
}, testInfo) => {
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
	await capture(page, testInfo, 'vat-detail');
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
	await capture(page, testInfo, 'urssaf-detail');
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
	await capture(page, testInfo, 'filtered-return');

	await page.setViewportSize({ width: 375, height: 750 });
	await expect(search).toBeVisible();
	await expect(page.getByRole('button', { name: /Filtres/ })).toBeInViewport();
	await expect(page.getByRole('tablist')).toHaveCount(0);
	await expect(page.getByText('À traiter', { exact: true })).toHaveCount(0);
	expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(375);
});

test('opens the same pre-VAT return when adding a past month twice', async ({
	api,
	page
}, testInfo) => {
	created(
		await api.PATCH('/api/settings/business', {
			body: { business_start: '2020-03-19', vat_liability: { from: '2020-06-15' } }
		})
	);
	await page.goto('/declarations');
	await expect(page.getByText('2 déclarations', { exact: true })).toBeVisible();
	const table = page.getByRole('table');
	await expect(table.getByText('En préparation')).toHaveCount(2);
	await capture(page, testInfo, 'quiet-current-month');

	const add = page.getByRole('button', { name: 'Ajouter un mois passé' });
	const picker = page.getByRole('dialog', { name: 'Ajouter un mois passé' });
	const open = async (value: string) => {
		await add.focus();
		await page.keyboard.press('Enter');
		await expect(picker.getByLabel('Mois')).toBeFocused();
		await picker.getByLabel('Mois').fill(value);
	};
	const submit = picker.getByRole('button', { name: 'Ajouter', exact: true });

	await page.setViewportSize(narrow);
	await open('2020-04');
	expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(narrow.width);
	await capture(page, testInfo, 'month-picker');
	await submit.focus();
	await page.keyboard.press('Enter');
	const heading = page.getByRole('heading', { name: 'Urssaf · avril 2020' });
	await expect(heading).toBeVisible();
	const returnUrl = page.url();

	await page.goBack();
	await expect(page.getByText('3 déclarations', { exact: true })).toBeVisible();
	await open('2020-04');
	await submit.click();
	await expect(heading).toBeVisible();
	expect(page.url()).toBe(returnUrl);
	await page.goBack();
	await page.reload();
	await expect(page.getByText('3 déclarations', { exact: true })).toBeVisible();
	const april = table.getByRole('row', { name: /avril 2020/ });
	await expect(april).toHaveCount(1);
	await expect(april).toContainText('Urssaf');
	await capture(page, testInfo, 'retained-past-month');

	await open('2020-06');
	await submit.click();
	await expect(picker.getByRole('link', { name: 'Ouvrir la déclaration Urssaf' })).toBeVisible();
	await picker.getByRole('link', { name: 'Ouvrir la déclaration TVA' }).click();
	await expect(page.getByRole('heading', { name: 'TVA · juin 2020' })).toBeVisible();
	await page.goBack();
	await expect(page.getByText('5 déclarations', { exact: true })).toBeVisible();
});

test('keeps filed history visible when preparation fails or needs business settings', async ({
	api,
	page
}, testInfo) => {
	await setBusinessDates(api);
	const { declarations } = created(
		await api.POST('/api/declarations', { body: { period: '2020-04-01' } })
	);
	const urssaf = declarations.find((row) => row.authority === 'urssaf')!;
	created(
		await api.POST('/api/declarations/{id}/filing', {
			params: { path: { id: urssaf.id } },
			body: { filing_date: '2020-05-28', amount: '85', figures: [] }
		})
	);
	created(
		await api.PATCH('/api/settings/business', {
			body: { business_start: null, vat_liability: null }
		})
	);

	let failedCurrent = false;
	let failedPast = false;
	await page.route('**/api/declarations', async (route) => {
		const request = route.request();
		if (request.method() !== 'POST') return route.continue();
		const { period } = request.postDataJSON() as { period?: string };
		if (!period && !failedCurrent) failedCurrent = true;
		else if (period === '2020-05-01' && !failedPast) failedPast = true;
		else return route.continue();
		await route.fulfill({ status: 503, json: { code: 'unavailable' } });
	});

	await page.goto('/declarations');
	const filed = page.getByRole('row', { name: /avril 2020 · Urssaf/, includeHidden: true });
	const unavailable = /L'API ne peut pas répondre/;
	await expect(page.getByRole('alert')).toHaveText(unavailable);
	await expect(filed).toContainText('28/05/2020');
	await capture(page, testInfo, 'current-request-error');
	await page.getByRole('searchbox').fill('avril 2020');
	await page.getByRole('button', { name: 'Réessayer' }).click();
	await expect(page.getByRole('alert')).toHaveCount(0);
	const missingStart = /Renseignez la date de début d’activité/;
	const missingVat = /Renseignez la date de début d’assujettissement à la TVA/;
	await expect(page.getByText(missingStart)).toBeVisible();
	await expect(page.getByText(missingVat)).toBeVisible();
	await expect(page.getByRole('searchbox')).toHaveValue('avril 2020');
	await expect(filed).toContainText('28/05/2020');
	await capture(page, testInfo, 'missing-current-settings');

	await page.getByRole('button', { name: 'Ajouter un mois passé' }).click();
	const picker = page.getByRole('dialog');
	const input = picker.getByLabel('Mois');
	const submit = picker.getByRole('button', { name: 'Ajouter', exact: true });
	await input.fill('2020-05');
	await submit.click();
	await expect(picker.getByRole('alert')).toHaveText(unavailable);
	await expect(input).toHaveValue('2020-05');
	await expect(filed).toContainText('28/05/2020');
	await capture(page, testInfo, 'past-request-error');
	await submit.click();
	await expect(picker.getByRole('alert')).toHaveCount(0);
	await expect(picker.getByText(missingStart)).toBeVisible();
	await expect(picker.getByText(missingVat)).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(picker).toHaveCount(0);

	created(
		await api.PATCH('/api/settings/business', {
			body: { business_start: '2020-01-01', vat_liability: 'exempt' }
		})
	);
	await page.reload();
	await expect(filed).toContainText('28/05/2020');
	await expect(page.getByText(missingVat)).toHaveCount(0);
	await page.getByRole('button', { name: 'Ajouter un mois passé' }).click();
	await input.fill('2019-12');
	await submit.click();
	await expect(picker.getByRole('status')).toHaveText(
		'Aucune déclaration ne s’applique à ce mois.'
	);
	await expect(picker.getByText(missingVat)).toHaveCount(0);
	await page.keyboard.press('Escape');
	await filed.getByRole('link').click();
	await expect(page.getByRole('heading', { name: 'Urssaf · avril 2020' })).toBeVisible();
});
