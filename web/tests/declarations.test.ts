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

test('reviews collected Urssaf turnover, preserves the filing and replaces each proof independently', async ({
	api,
	page,
	context
}, testInfo) => {
	await setBusinessDates(api);
	const collection = {
		activity: 'Atelier',
		customer: 'Lodge',
		collection_date: '2020-04-04',
		nature: 'Lampe',
		origin: 'Site',
		payment_method: 'Carte',
		net: '100',
		vat: '20',
		gross: '120'
	};
	const original = created(await api.POST('/api/receipts', { body: collection }));
	created(
		await api.POST('/api/receipts', {
			body: {
				...collection,
				customer: 'Orbit',
				activity: 'Boutique',
				net: '200',
				vat: '40',
				gross: '240'
			}
		})
	);
	created(
		await api.PATCH('/api/settings/business', {
			body: {
				activities: [
					{ activity: 'Atelier', category: 'bic_goods' },
					{ activity: 'Boutique', category: 'bic_goods' }
				]
			}
		})
	);
	created(await api.POST('/api/declarations', { body: { period: '2020-04-01' } }));
	await context.grantPermissions(['clipboard-write', 'clipboard-read']);
	await page.goto('/declarations');
	const search = page.getByRole('searchbox');
	await search.fill('avril 2020');
	await page.getByRole('button', { name: 'Filtres' }).click();
	await page.getByRole('combobox', { name: 'Organisme' }).click();
	await page.getByRole('option', { name: 'Urssaf' }).click();
	await page.keyboard.press('Escape');
	const april = page.getByRole('link', { name: /avril 2020 · Urssaf/ });
	await april.click();
	const category = page.getByRole('button', { name: 'Ventes de marchandises', exact: true });
	await expect(page.getByRole('button', { name: /Copier le montant/ })).toHaveCount(3);
	await expect(page.getByText('Aucune recette à vérifier.')).toBeVisible();
	await capture(page, testInfo, 'turnover');
	await category.click();
	await expect(page.getByRole('table').getByText('Atelier')).toBeVisible();
	await expect(page.getByText('Boutique')).toBeVisible();
	await capture(page, testInfo, 'activities');
	const dialog = page.getByRole('dialog');
	for (const [customer, amount] of [
		['Lodge', '100'],
		['Orbit', '200']
	]) {
		const receipt = page.getByRole('button', { name: new RegExp(customer) });
		if (customer === 'Lodge') await receipt.click();
		else {
			await page.setViewportSize(narrow);
			await receipt.focus();
			await page.keyboard.press('Enter');
		}
		await expect(dialog).toContainText(customer);
		await expect(dialog).toContainText(amount + ',00');
		await expect(dialog.getByRole('textbox')).toHaveCount(0);
		await expect(dialog.getByRole('button', { name: 'Corriger la recette' })).toHaveCount(0);
		await capture(page, testInfo, 'source-' + customer);
		await page.goBack();
		await expect(receipt).toBeFocused();
		await expect(category).toHaveAttribute('aria-expanded', 'true');
	}
	await page.getByRole('button', { name: /Copier le montant · Ventes/ }).click();
	await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toBe('300');
	await page.goBack();
	await expect(search).toHaveValue('avril 2020');
	await expect(page.getByText('1 déclaration', { exact: true })).toBeVisible();
	await april.click();
	await page.setViewportSize(desktop);

	const proofs = page.getByRole('button', { name: 'Justificatifs', exact: true });
	const attach = async (proof: string, name: string) => {
		await dialog
			.getByRole('region', { name: proof })
			.getByLabel(new RegExp(proof))
			.setInputFiles({
				name,
				mimeType: 'image/png',
				buffer: Buffer.from(
					'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=',
					'base64'
				)
			});
		await expect(dialog.getByText(name)).toBeVisible();
	};
	const close = async () => {
		await page.keyboard.press('Escape');
		await expect(dialog).toHaveCount(0);
	};
	await page.getByRole('button', { name: 'Joindre un document' }).click();
	await attach('Justificatif de dépôt', 'depot.png');
	await close();
	const file = page.getByRole('button', { name: 'Enregistrer le dépôt' });
	await file.click();
	await dialog.getByLabel('Date de dépôt').fill('2020-05-28');
	await expect(dialog.getByLabel('Ventes de marchandises')).toHaveValue('300');
	await dialog.getByLabel('Montant dû').fill('85');
	await dialog.getByLabel('Cotisations sociales').first().fill('80,00');
	await dialog.getByLabel('Formation professionnelle').first().fill('5');
	await dialog.getByLabel('Versement libératoire').first().fill('0');
	await dialog.getByText('Montants indiqués par activité').click();
	await dialog
		.getByRole('group', { name: 'Atelier' })
		.getByLabel('Cotisations sociales')
		.fill('30');
	await capture(page, testInfo, 'filing');
	await dialog.getByRole('button', { name: 'Enregistrer le dépôt' }).click();
	await expect(page.getByText('À payer', { exact: true })).toBeVisible();
	await expect(page.getByText('28/05/2020')).toBeVisible();
	await expect(page.getByText('Non renseigné')).toHaveCount(2);
	await expect(page.getByText(/30,00\s*€/)).toBeVisible();
	await capture(page, testInfo, 'payment-due');
	await page.getByRole('button', { name: 'Confirmer le paiement' }).click();
	await expect(dialog).toContainText(/85,00\s*€/);
	await dialog.getByLabel('Date du prélèvement').fill('2020-06-02');
	await dialog.getByRole('button', { name: 'Confirmer le paiement' }).click();
	await expect(page.getByText('Payée', { exact: true })).toBeVisible();
	await proofs.click();
	await attach('Justificatif de paiement', 'paiement.png');
	await attach('Justificatif de dépôt', 'nouveau-depot.png');
	await expect(dialog.getByText('paiement.png', { exact: true })).toBeVisible();
	await attach('Justificatif de paiement', 'nouveau-paiement.png');
	await close();

	created(
		await api.POST('/api/receipts/{receipt_id}/corrections', {
			params: { path: { receipt_id: original.id } },
			body: { reason: 'Ajustement', receipt: { ...collection, net: '110', gross: '130' } }
		})
	);
	await page.reload();
	await expect(page.getByText(/données ont changé/)).toBeVisible();
	await expect(page.getByText('02/06/2020')).toBeVisible();
	await expect(page.getByText('28/05/2020')).toBeVisible();
	await expect(page.getByRole('table').first()).toContainText(/310\s*€/);
	await expect(page.getByRole('table').last()).toContainText(/300,00\s*€/);
	await expect(page.getByText(/80,00\s*€/)).toBeVisible();
	await capture(page, testInfo, 'corrected');
	await category.last().click();
	await page.getByRole('button', { name: /Lodge/ }).click();
	await expect(dialog).toContainText(/100,00\s*€/);
	await page.goBack();
	await proofs.click();
	for (const kind of ['dépôt', 'paiement']) {
		const region = dialog.getByRole('region', { name: 'Justificatif de ' + kind });
		await expect(region).toContainText(
			kind === 'dépôt' ? 'nouveau-depot.png' : 'nouveau-paiement.png'
		);
		await region.getByRole('button', { name: 'Aperçu' }).click();
		await expect(region.getByRole('img')).toHaveJSProperty('naturalWidth', 1);
		await capture(page, testInfo, 'proof-' + kind);
	}
});

test('keeps unassigned receipts visible and records a quiet month without inventing charges or a payment', async ({
	api,
	page
}, testInfo) => {
	await setBusinessDates(api);
	created(
		await api.POST('/api/receipts', {
			body: {
				activity: 'Studio',
				customer: 'Orbit',
				collection_date: '2020-04-04',
				nature: 'Plan',
				origin: 'Site',
				payment_method: 'Carte',
				net: '120',
				vat: '0',
				gross: '120'
			}
		})
	);
	for (const month of ['04', '05'])
		created(await api.POST('/api/declarations', { body: { period: `2020-${month}-01` } }));
	await page.setViewportSize(narrow);
	await page.goto('/declarations');
	await page.getByRole('link', { name: /avril 2020 · Urssaf/ }).click();
	await expect(page.getByText(/Activités sans catégorie fiscale/)).toBeVisible();
	await expect(page.getByRole('button', { name: /Orbit/ })).toContainText(/120,00\s*€/);
	await capture(page, testInfo, 'unassigned');
	await page.goBack();
	await page.getByRole('link', { name: /mai 2020 · Urssaf/ }).click();
	await expect(page.getByRole('table').getByText(/^0\s*€$/)).toHaveCount(3);
	await page.getByRole('button', { name: 'Enregistrer le dépôt' }).click();
	const dialog = page.getByRole('dialog');
	await dialog.getByLabel('Date de dépôt').fill('2020-06-15');
	await dialog.getByLabel('Montant dû').fill('0');
	await dialog.getByLabel('Cotisations sociales').fill('0');
	await dialog.getByRole('button', { name: 'Enregistrer le dépôt' }).click();
	await expect(page.getByText('Aucun montant dû')).toBeVisible();
	await expect(page.getByText('Non renseigné')).toHaveCount(2);
	await expect(page.getByRole('button', { name: 'Confirmer le paiement' })).toHaveCount(0);
	expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(narrow.width);
	await capture(page, testInfo, 'zero');
});
