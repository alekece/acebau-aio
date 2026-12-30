import { textPdf } from './invoice-pdf.js';
import type { Page, TestInfo } from '@playwright/test';

import {
	attachFiling,
	proof,
	documentUpload,
	type Client,
	created,
	setBusinessDates
} from './seed.js';
import { expect, test } from './services.js';

const desktop = { width: 1440, height: 900 };
const narrow = { width: 390, height: 844 };

test.use({ viewport: desktop, locale: 'fr-FR' });

async function capture(page: Page, testInfo: TestInfo, name: string) {
	if (testInfo.project.use.screenshot !== 'on') return;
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
	await attachFiling(api, params.path.id);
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
	await expect(page.getByRole('button', { name: 'Colonnes' })).toHaveCount(0);
	await expect(deposit).toBeVisible();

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
	await expect(page.getByRole('heading', { name: 'TVA · CA3 · juin 2020' })).toBeVisible();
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
	await attachFiling(api, urssaf.id);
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
		if (period && period > '2020-05-01' && !failedCurrent) failedCurrent = true;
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
	await expect(page.getByText(missingVat)).toHaveCount(0);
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
	await expect(picker.getByText(missingVat)).toHaveCount(0);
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

test('reads the attached return, rejects a different period and waits for confirmation', async ({
	api,
	page
}, testInfo) => {
	await setBusinessDates(api);
	await api.POST('/api/declarations', { body: { period: '2020-04-01' } });
	await page.goto('/declarations');
	await page.getByRole('searchbox').fill('avril 2020');
	await page.getByRole('link', { name: /avril 2020 · Urssaf/ }).click();
	const open = page.getByRole('button', { name: 'Enregistrer le dépôt' });
	await page.getByRole('button', { name: 'Joindre', exact: true }).click();
	const dialog = page.getByRole('dialog');
	const attach = async (month: string) =>
		dialog.locator('input[type=file]').setInputFiles(
			textPdf(
				'return.pdf',
				'Print',
				`12 Récapitulatif de votre déclaration en ligne
12 Régime micro-social simplifié - ${month} 2020
12 Montant totaux 1 200 € 155 € 140 € 3 € 12 €
12 (BIC prestations) 200 €
12 (BIC ventes) 1 000 €
12 (BNC) 0 €
12 (LMTC) 0 €`
			)
		);
	await attach('mars');
	await expect(dialog.getByRole('alert')).toContainText('autre période');
	await expect(dialog.getByLabel('Montant dû')).toHaveCount(0);
	await attach('avril');
	await expect(dialog.getByLabel('Montant dû')).toHaveValue('155');
	await expect(dialog.getByLabel('Ventes de marchandises')).toHaveValue('1000');
	await expect(dialog.getByLabel('Cotisations sociales').first()).toHaveValue('140');
	await expect(dialog.getByLabel('Date de dépôt')).toHaveValue('');
	await capture(page, testInfo, 'prefilled');
	await dialog.getByRole('button', { name: 'Annuler' }).click();
	await open.click();
	await expect(dialog.getByLabel('Montant dû')).toHaveValue('155');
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
	const category = page.getByRole('button', { name: /Voir le détail · Ventes de marchandises/ });
	await expect(page.getByRole('button', { name: /Copier le montant/ })).toHaveCount(1);
	await expect(page.getByText('Aucune recette à vérifier.')).toHaveCount(0);
	await expect(page.getByRole('table').locator('tfoot')).toHaveCount(0);
	await capture(page, testInfo, 'turnover');
	await category.click();
	await expect(page.getByRole('dialog').getByText('Atelier')).toBeVisible();
	await expect(page.getByText('Boutique')).toBeVisible();
	await expect(page.getByRole('dialog').getByRole('link')).toHaveAttribute(
		'href',
		'/settings?tab=business'
	);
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
		const source = page.getByRole('dialog', { name: customer, exact: true });
		await expect(source).toContainText(customer);
		await expect(page.locator('[role="dialog"]')).toHaveCount(1);
		await expect(source).toContainText(amount + ',00');
		await expect(source.getByRole('textbox')).toHaveCount(0);
		await expect(source.getByRole('button', { name: 'Corriger la recette' })).toHaveCount(0);
		await capture(page, testInfo, 'source-' + customer);
		await page.goBack();
		await expect(receipt).toBeFocused();
		await expect(dialog.getByText('Atelier')).toBeVisible();
	}
	await page.keyboard.press('Escape');
	await page.getByRole('button', { name: /Copier le montant · Ventes/ }).click();
	await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toBe('300');
	await page.goBack();
	await expect(search).toHaveValue('avril 2020');
	await expect(page.getByText('1 déclaration', { exact: true })).toBeVisible();
	await april.click();
	await page.setViewportSize(desktop);

	const proofs = page.getByRole('button', { name: 'Justificatifs', exact: true });
	const attach = async (label: string, name: string) => {
		await dialog.getByRole('region', { name: label }).getByLabel(new RegExp(label)).setInputFiles({
			name,
			mimeType: 'image/png',
			buffer: proof
		});
		await expect(dialog.getByText(name)).toBeVisible();
	};
	const close = async () => {
		await page.keyboard.press('Escape');
		await expect(dialog).toHaveCount(0);
	};
	await page.getByRole('button', { name: 'Joindre', exact: true }).click();
	await attach('Justificatif de dépôt', 'depot.png');
	await close();
	const file = page.getByRole('button', { name: 'Enregistrer le dépôt' });
	await file.click();
	await dialog.getByLabel('Date de dépôt').fill('2020-05-28');
	await expect(
		dialog.getByLabel('Prestations de services commerciales ou artisanales')
	).toBeHidden();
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
	await page.getByRole('button', { name: 'Détail du montant dû' }).click();
	await expect(page.getByText('Non renseigné')).toHaveCount(2);
	await expect(page.getByText(/30,00\s*€/)).toBeVisible();
	await capture(page, testInfo, 'payment-due');
	await close();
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
	await page.getByText('Livre actuel', { exact: true }).click();
	await expect(page.getByRole('table').last()).toContainText(/310,00\s*€/);
	await expect(page.getByRole('table').first()).toContainText(/300,00\s*€/);
	await page.getByRole('button', { name: 'Détail du montant dû' }).click();
	await expect(page.getByText(/80,00\s*€/)).toBeVisible();
	await close();
	await capture(page, testInfo, 'corrected');
	await category.first().click();
	await page.getByRole('button', { name: /Lodge/ }).click();
	await expect(page.getByRole('dialog', { name: 'Lodge', exact: true })).toContainText(
		/100,00\s*€/
	);
	await page.goBack();
	await close();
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

async function provideProof(page: Page) {
	const dialog = page.getByRole('dialog');
	await expect(dialog.getByRole('button', { name: 'Enregistrer le dépôt' })).toBeHidden();
	await dialog
		.getByRole('button', { name: /Justificatif de dépôt/ })
		.setInputFiles({ name: 'retour.png', mimeType: 'image/png', buffer: proof });
	await expect(dialog.getByText('retour.png')).toBeVisible();
}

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
	await expect(
		page
			.getByRole('table')
			.locator('tbody')
			.getByText(/^0,00\s*€$/)
	).toHaveCount(3);
	await page.getByRole('button', { name: 'Joindre', exact: true }).click();
	const dialog = page.getByRole('dialog');
	await provideProof(page);
	await dialog.getByLabel('Date de dépôt').fill('2020-06-15');
	await dialog.getByLabel('Montant dû').fill('0');
	await dialog.getByLabel('Cotisations sociales').fill('0');
	await dialog.getByRole('button', { name: 'Enregistrer le dépôt' }).click();
	await expect(page.getByText('Aucun montant dû')).toBeVisible();
	await page.getByRole('button', { name: 'Détail du montant dû' }).click();
	await expect(page.getByText('Non renseigné')).toHaveCount(2);
	await expect(page.getByRole('button', { name: 'Confirmer le paiement' })).toHaveCount(0);
	expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(narrow.width);
	await capture(page, testInfo, 'zero');
});

async function openAprilCa3(api: Client, page: Page, includeZeroRated: boolean) {
	created(
		await api.PATCH('/api/settings/business', {
			body: { business_start: '2025-01-01', vat_liability: { from: '2025-04-01' } }
		})
	);
	created(await api.POST('/api/declarations', { body: { period: '2025-04-01' } }));
	for (const zero of includeZeroRated ? [false, true] : [false]) {
		const invoice = created(
			await api.POST('/api/invoices', {
				body: {
					source: 'Orbit',
					customer: zero ? 'Lodge' : 'Studio',
					activity: 'Design',
					reference: zero ? 'F-2' : 'F-1',
					issue_date: '2025-04-10',
					due_date: '2025-05-10',
					...(zero
						? {
								net: '320',
								vat: '0',
								gross: '320',
								lines: [{ description: 'Lampe', net: '320', vat: '0' }]
							}
						: {
								net: '7470',
								vat: '1494',
								gross: '8964',
								lines: Array.from({ length: 30 }, (_, i) => ({
									description: 'Cadre ' + (i + 1),
									net: '249',
									vat: '49.80'
								}))
							})
				}
			})
		);
		const params = { path: { invoice_id: invoice.id } };
		created(
			await api.POST('/api/invoices/{invoice_id}/originals', { params, ...documentUpload() })
		);
		created(
			await api.PATCH('/api/invoices/{invoice_id}/sale', {
				params,
				body: { supply: 'goods', sale_date: '2025-04-10' }
			})
		);
		created(
			await api.POST('/api/invoices/{invoice_id}/payments', {
				params,
				body: {
					balance: {
						key: 'paid-' + invoice.id,
						collection_date: '2025-04-13',
						payment_method: 'Carte',
						gross: invoice.issued.gross
					}
				}
			})
		);
	}
	if (includeZeroRated)
		created(
			await api.POST('/api/receipts', {
				body: {
					activity: 'Design',
					collection_date: '2025-04-15',
					origin: 'Site',
					nature: 'Conseil',
					customer: 'Atelier Sud',
					payment_method: 'Virement',
					net: '640',
					vat: '0',
					gross: '640'
				}
			})
		);
	for (const vat_box of ['19', '20'] as const) {
		const item = created(
			await api.POST('/api/purchases', {
				body: {
					supplier: 'Carton Nord',
					reference: 'FA-' + vat_box,
					issue_date: '2025-04-10',
					payment_date: '2025-04-15',
					activity: 'Design',
					category: 'Atelier',
					payment_method: 'Carte',
					other_taxes: '0',
					professional_share: '1',
					vat_status: 'retained',
					vat_box,
					...(vat_box === '19'
						? { net: '1250', vat: '250', gross: '1500', retained_vat: '250' }
						: { net: '990', vat: '198', gross: '1188', retained_vat: '198' }),
					original_month: '2025-04-01',
					deduction_month: '2025-04-01'
				}
			})
		);
		created(
			await api.POST('/api/purchases/{purchase_id}/evidence', {
				params: { path: { purchase_id: item.id } },
				...documentUpload()
			})
		);
	}
	await page.goto('/declarations');
	const search = page.getByRole('searchbox');
	await search.fill('avril 2025');
	await page.getByRole('button', { name: 'Filtres' }).click();
	await page.getByRole('combobox', { name: 'Organisme' }).click();
	await page.getByRole('option', { name: 'TVA' }).click();
	await page.keyboard.press('Escape');
	await page.getByRole('link', { name: /avril 2025 · TVA/ }).click();
	const button = (name: RegExp | string) => page.getByRole('button', { name });
	const dialog = page.getByRole('dialog');
	const a1 = button(/Voir le détail · A1.*Ventes/);
	return { button, dialog, a1, search };
}

test('inspects CA3 sources, documents untaxed sales and copies deductions', async ({
	api,
	page,
	context
}, testInfo) => {
	await context.grantPermissions(['clipboard-write', 'clipboard-read']);
	const { button, dialog, a1 } = await openAprilCa3(api, page, true);
	await expect(button('Lodge')).toBeVisible();
	await capture(page, testInfo, 'ca3-review');
	await a1.click();
	await expect(page.getByText('Design', { exact: true })).toBeVisible();
	for (const viewport of [desktop, narrow]) {
		await page.setViewportSize(viewport);
		const source = button(/Facture F-1/);
		await source.focus();
		const prior = await source.boundingBox();
		await source.press('Enter');
		await expect(dialog.getByRole('img')).toHaveJSProperty('naturalWidth', 1);
		await expect(dialog.getByRole('textbox')).toHaveCount(0);
		await dialog.getByText('Cadre 30').scrollIntoViewIfNeeded();
		if (testInfo.project.use.screenshot === 'on')
			await page.screenshot({
				path: testInfo.outputPath('long-invoice-' + viewport.width + '.png'),
				animations: 'disabled'
			});
		await page.goBack();
		await expect(source).toBeFocused();
		await expect(a1).toHaveAttribute('aria-expanded', 'true');
		expect((await source.boundingBox())?.y).toBe(prior?.y);
		expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(viewport.width);
	}
	const complete = (party: string) =>
		page
			.getByRole('row')
			.filter({ has: button(party) })
			.getByRole('button', { name: 'Compléter la vente' });
	await complete('Atelier Sud').click();
	await dialog.getByLabel('Date de livraison ou de prestation').fill('2025-04-15');
	await dialog.getByRole('combobox', { name: 'Nature de la vente' }).click();
	await page.getByRole('option', { name: 'Services' }).click();
	await dialog.getByRole('combobox', { name: 'Motif d’absence de TVA' }).click();
	await page.getByRole('option', { name: 'Prestation hors de France' }).click();
	await dialog.getByLabel('Élément justificatif').fill('Contrat BE');
	await dialog.getByRole('button', { name: 'Enregistrer' }).click();
	await expect(button(/Voir le détail · E2.*Autres/)).toBeVisible();
	await complete('Lodge').click();
	await expect(dialog.getByRole('heading')).toContainText('Facture F-2');
	await dialog.getByRole('combobox', { name: 'Motif d’absence de TVA' }).click();
	await page.getByRole('option', { name: /Livraisons intracommunautaires/ }).click();
	const evidence = dialog.getByLabel('Élément justificatif');
	await evidence.fill('Bon de livraison 12');
	await page.route(
		'**/api/invoices/*/sale',
		(route) => route.fulfill({ status: 503, json: { code: 'unavailable' } }),
		{ times: 1 }
	);
	const save = dialog.getByRole('button', { name: 'Enregistrer' });
	await save.click();
	await expect(dialog.getByRole('alert')).toHaveText(/L'API ne peut pas répondre/);
	await expect(evidence).toHaveValue('Bon de livraison 12');
	await save.click();
	await expect(page.getByRole('heading', { name: 'Opérations à vérifier' })).toHaveCount(0);
	await a1.click();
	await capture(page, testInfo, 'ca3-boxes');
	await button(/Voir le détail · F2.*Livraisons/).click();
	await button(/Facture F-2/).click();
	await expect(dialog).toContainText('Bon de livraison 12');
	await expect(dialog.getByRole('img')).toHaveJSProperty('naturalWidth', 1);
	await page.keyboard.press('Escape');
	await expect(button(/Facture F-2/)).toBeFocused();
	await button(/Voir le détail · 08.*TVA collectée/).click();
	await expect(page.getByRole('table').first()).toContainText(/1\s*494,00/);
	const first = page
		.getByRole('row')
		.filter({ has: page.getByRole('link', { name: 'Carton Nord' }) })
		.first();
	await first.click();
	await expect(page).toHaveURL(/accounting\/purchases\/1$/);
	await expect(page.getByRole('heading', { name: /Carton Nord/ })).toBeVisible();
	await page.goBack();
	await first.getByRole('checkbox').check();
	await page.getByRole('button', { name: 'Exclure', exact: true }).click();
	await expect(page.getByRole('table').first()).toContainText(/1\s*296,00/);
	await first.getByRole('checkbox').check();
	await page.getByRole('button', { name: 'Réintégrer', exact: true }).click();
	await expect(page.getByRole('table').first()).toContainText(/1\s*046,00/);
	await button(/Copier le montant · 20/).click();
	await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toBe('198');
	await capture(page, testInfo, 'ca3-deductions');
	await page.getByRole('button', { name: 'Joindre', exact: true }).click();
	await provideProof(page);
	await expect(dialog.getByLabel('Solde déclaré')).toHaveValue('1046');
});

test('preserves CA3 filing, payment and evidence after the original records change', async ({
	api,
	page
}, testInfo) => {
	const { button, dialog, a1, search } = await openAprilCa3(api, page, false);
	const attach = async (kind: string, name: string) => {
		await dialog
			.getByRole('button', { name: new RegExp('Justificatif de ' + kind) })
			.setInputFiles({ name, mimeType: 'image/png', buffer: proof });
		await expect(dialog.getByText(name, { exact: true })).toBeVisible();
	};
	await page.getByRole('button', { name: 'Joindre', exact: true }).click();
	await attach('dépôt', 'depot.png');
	await page.keyboard.press('Escape');
	await button('Enregistrer le dépôt').click();
	await dialog.getByLabel('Date de dépôt').fill('2025-05-10');
	await expect(dialog.getByLabel('Solde déclaré')).toHaveValue('1046');
	await dialog.getByLabel('Solde déclaré').fill('1047');
	await dialog.getByRole('button', { name: 'Enregistrer le dépôt' }).click();
	await expect(page.getByText('À payer', { exact: true })).toBeVisible();
	await button('Confirmer le paiement').click();
	await expect(dialog).toContainText(/1\s*047,00/);
	await dialog.getByLabel('Date du prélèvement').fill('2025-05-14');
	await dialog.getByRole('button', { name: 'Confirmer le paiement' }).click();
	await expect(page.getByText('Payée', { exact: true })).toBeVisible();
	await button('Justificatifs').click();
	await attach('paiement', 'paiement.png');
	await attach('dépôt', 'nouveau.png');
	await page.keyboard.press('Escape');
	created(
		await api.PATCH('/api/invoices/{invoice_id}/sale', {
			params: { path: { invoice_id: 1 } },
			body: { sale_date: '2025-05-01' }
		})
	);
	await page.reload();
	await expect(page.getByText(/données ont changé/)).toBeVisible();
	await expect(page.getByText('14/05/2025')).toBeVisible();
	await expect(page.getByText('Montants figurant sur la déclaration')).toBeVisible();
	await expect(page.getByText(/Un montant déclaré diffère/)).toBeVisible();
	await page.getByText('Calcul au dépôt', { exact: true }).click();
	await expect(page.getByRole('table').first()).toContainText(/7\s*470/);
	await capture(page, testInfo, 'ca3-filed');
	await a1.click();
	await button(/Facture F-1/).click();
	await expect(dialog).toContainText('10/04/2025');
	await page.goBack();
	const invoice = { path: { invoice_id: 1 } };
	const purchase = { path: { purchase_id: 1 } };
	const original = created(await api.GET('/api/invoices/{invoice_id}', { params: invoice }))
		.original_ids[0];
	const evidence = created(await api.GET('/api/purchases/{purchase_id}', { params: purchase }))
		.evidence_ids[0];
	created(
		await api.POST('/api/invoices/{invoice_id}/originals', { params: invoice, ...documentUpload() })
	);
	expect((await api.DELETE('/api/invoices/{invoice_id}', { params: invoice })).response.ok).toBe(
		true
	);
	expect((await api.DELETE('/api/purchases/{purchase_id}', { params: purchase })).response.ok).toBe(
		true
	);
	await page.reload();
	await page.getByText('Calcul au dépôt', { exact: true }).click();
	await a1.click();
	await button(/Facture F-1/).click();
	await expect(dialog).toContainText(/7\s*470,00/);
	await expect(dialog).toContainText(/1\s*494,00/);
	await expect(dialog.getByRole('img')).toHaveAttribute('src', `/api/files/${original}/content`);
	await page.goBack();
	await button(/Voir le détail · 19/).click();
	const supplier = button('Carton Nord').first();
	for (const source of [button(/Achat 1/), supplier]) {
		await source.press('Enter');
		await expect(dialog).toContainText('FA-19');
		await expect(dialog).toContainText('250,00');
		await expect(dialog.getByRole('img')).toHaveAttribute('src', `/api/files/${evidence}/content`);
		await expect(dialog.getByRole('img')).toHaveJSProperty('naturalWidth', 1);
		await page.goBack();
		await expect(source).toBeFocused();
	}
	await button('Justificatifs').click();
	for (const kind of ['dépôt', 'paiement']) {
		const region = dialog.getByRole('region', { name: 'Justificatif de ' + kind });
		await expect(region).toContainText(kind === 'dépôt' ? 'nouveau.png' : 'paiement.png');
		await region.getByRole('button', { name: 'Aperçu' }).click();
		await expect(region.getByRole('img')).toHaveJSProperty('naturalWidth', 1);
	}
	await page.keyboard.press('Escape');
	await page.goBack();
	await expect(search).toHaveValue('avril 2025');
	await expect(page.getByText('1 déclaration', { exact: true })).toBeVisible();
});

test('highlights a declared CA3 box absent from the proposal even when the balance matches', async ({
	api,
	page
}) => {
	created(
		await api.PATCH('/api/settings/business', {
			body: { business_start: '2025-01-01', vat_liability: { from: '2025-04-01' } }
		})
	);
	created(await api.POST('/api/declarations', { body: { period: '2025-04-01' } }));
	await page.goto('/declarations');
	await page.getByRole('link', { name: /avril 2025 · TVA/ }).click();
	await page.getByRole('button', { name: 'Joindre', exact: true }).click();
	const dialog = page.getByRole('dialog');
	await provideProof(page);
	await dialog.getByLabel('Date de dépôt').fill('2025-05-10');
	await expect(dialog.getByLabel('Solde déclaré')).toHaveValue('0');
	await expect(dialog.getByLabel(/E2 ·/)).toBeHidden();
	await dialog.getByText('Autres cases').click();
	await expect(dialog.getByLabel(/E2 ·/)).toHaveValue('');
	await dialog.getByLabel(/E2 ·/).fill('350');
	await dialog.getByRole('button', { name: 'Enregistrer le dépôt' }).click();
	await expect(page.getByText(/Un montant déclaré diffère/)).toBeVisible();
	await expect(page.getByText(/E2 · Autres opérations/)).toBeVisible();
	await expect(page.getByText(/350,00\s*€/)).toBeVisible();
});

test('records a CA3 refund separately and carries only box 27 to the next month', async ({
	api,
	page
}, testInfo) => {
	created(
		await api.PATCH('/api/settings/business', {
			body: { business_start: '2025-01-01', vat_liability: { from: '2025-03-01' } }
		})
	);
	for (const period of ['2025-03-01', '2025-04-01'])
		created(await api.POST('/api/declarations', { body: { period } }));
	await page.goto('/declarations');
	await page.getByRole('link', { name: /mars 2025 · TVA/ }).click();
	const file = page.getByRole('button', { name: 'Joindre', exact: true });
	const receive = page.getByRole('button', { name: 'Confirmer le remboursement' });
	const dialog = page.getByRole('dialog');
	await file.click();
	await provideProof(page);
	await dialog.getByLabel('Date de dépôt').fill('2025-04-10');
	await dialog.getByLabel('Solde déclaré').fill('-800');
	await dialog.getByText('Autres cases').click();
	await dialog.getByLabel(/26 ·/).fill('785');
	await dialog.getByLabel(/27 ·/).fill('15');
	await capture(page, testInfo, 'ca3-split');
	await dialog.getByRole('button', { name: 'Enregistrer le dépôt' }).click();
	await receive.click();
	await expect(dialog).toContainText(/785,00/);
	await dialog.getByLabel('Date de réception').fill('2025-04-17');
	await dialog.getByRole('button', { name: 'Confirmer le remboursement' }).click();
	await expect(page.getByText('17/04/2025')).toBeVisible();
	await capture(page, testInfo, 'ca3-refund');
	await page.goBack();
	await page.getByRole('link', { name: /avril 2025 · TVA/ }).click();
	await expect(page.getByRole('table').first()).toContainText(/15,00\s*€/);
	await page.getByRole('button', { name: /Voir le détail · 22.*Crédit/ }).click();
	await expect(page.getByRole('link', { name: /mars 2025 · 27/ })).toBeVisible();
	await capture(page, testInfo, 'ca3-carry');
	await file.click();
	await provideProof(page);
	await dialog.getByLabel('Date de dépôt').fill('2025-05-10');
	await expect(dialog.getByLabel(/22 ·/)).toHaveValue('15');
	await expect(dialog.getByLabel('Solde déclaré')).toHaveValue('-15');
	await dialog.getByLabel(/27 ·/).fill('15');
	await dialog.getByRole('button', { name: 'Enregistrer le dépôt' }).click();
	await expect(page.getByText('Crédit reporté', { exact: true })).toBeVisible();
	await expect(page.getByText(/Un montant déclaré diffère/)).toHaveCount(0);
	await expect(receive).toHaveCount(0);
});

async function aprilServiceInvoice(api: Client) {
	created(
		await api.PATCH('/api/settings/business', {
			body: { business_start: '2025-01-01', vat_liability: { from: '2025-04-01' } }
		})
	);
	created(await api.POST('/api/declarations', { body: { period: '2025-04-01' } }));
	const sale = { customer: 'Lodge', activity: 'Design' };
	const invoice = created(
		await api.POST('/api/invoices', {
			body: {
				...sale,
				source: 'Orbit',
				reference: 'F-25',
				issue_date: '2025-04-20',
				due_date: '2025-06-02',
				net: '100',
				vat: '20',
				gross: '120',
				lines: [{ description: 'Conseil', net: '100', vat: '20' }]
			}
		})
	);
	return { sale, invoice };
}

test('reports only collected sales and links the previous VAT period when carry-forward is unknown', async ({
	api,
	page,
	context
}) => {
	await context.grantPermissions(['clipboard-write', 'clipboard-read']);
	const { invoice } = await aprilServiceInvoice(api);
	const params = { path: { invoice_id: invoice.id } };
	created(
		await api.PATCH('/api/invoices/{invoice_id}/sale', {
			params,
			body: {
				supply: 'services',
				sale_date: '2025-04-20',
				service_timing: 'debits',
				debit_date: '2025-04-25'
			}
		})
	);
	created(await api.POST('/api/declarations', { body: { period: '2025-05-01' } }));
	created(
		await api.POST('/api/invoices/{invoice_id}/payments', {
			params,
			body: {
				balance: {
					collection_date: '2025-05-06',
					key: 'collected',
					payment_method: 'Virement',
					gross: '120'
				}
			}
		})
	);
	await page.goto('/declarations');
	await page.getByRole('link', { name: /mai 2025 · TVA/ }).click();
	await expect(page.getByRole('heading', { name: 'Opérations à vérifier' })).toHaveCount(0);
	await expect(page.getByText('Ventes selon les encaissements')).toBeVisible();
	await page.getByRole('button', { name: /Copier le montant · A1/ }).click();
	await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toBe('100');
	await page.getByRole('button', { name: /Voir le détail · A1.*Ventes/ }).click();
	await page.getByRole('button', { name: /Facture F-25.*06.05.2025/ }).click();
	const dialog = page.getByRole('dialog');
	await expect(dialog).toContainText('06/05/2025');
	await expect(dialog.locator('input')).toHaveCount(0);
	await page.goBack();
	await expect(page.getByRole('row', { name: /Solde estimé/ })).toContainText('—');
	await page.getByRole('button', { name: /Vérifier le report · avril 2025/ }).click();
	await expect(page.getByRole('heading', { name: /TVA.*avril 2025/ })).toBeVisible();
	await expect(page.getByRole('button', { name: /Copier le montant · A1/ })).toHaveCount(0);
	await expect(page.getByRole('row', { name: /Solde estimé/ })).toContainText('0,00');
});

test('shows the invoice instalment behind current and filed CA3 amounts', async ({
	api,
	page
}, testInfo) => {
	const { sale, invoice } = await aprilServiceInvoice(api);
	const params = { path: { invoice_id: invoice.id } };
	created(
		await api.PATCH('/api/invoices/{invoice_id}/sale', {
			params,
			body: { supply: 'services', sale_date: '2025-04-25', service_timing: 'collection' }
		})
	);
	const april = {
		...sale,
		origin: 'Orbit',
		nature: 'Conseil',
		collection_date: '2025-04-24',
		payment_method: 'Carte',
		net: '25',
		vat: '5',
		gross: '30'
	};
	const receipt = created(await api.POST('/api/receipts', { body: april }));
	created(
		await api.POST('/api/invoices/{invoice_id}/payments', {
			params,
			body: { existing: { receipt_id: receipt.id } }
		})
	);
	created(
		await api.POST('/api/invoices/{invoice_id}/payments', {
			params,
			body: {
				new: {
					key: 'june',
					receipt: {
						...april,
						collection_date: '2025-06-02',
						payment_method: 'Virement',
						net: '75',
						vat: '15',
						gross: '90'
					}
				}
			}
		})
	);

	await page.goto('/declarations');
	await page.getByRole('link', { name: /avril 2025 · TVA/ }).click();
	const dialog = page.getByRole('dialog');
	const inspect = async () => {
		await page.getByRole('button', { name: /Facture F-25/ }).click();
		await expect(dialog).toContainText('F-25');
		await expect(dialog).toContainText('100,00');
		await expect(dialog).toContainText('Carte');
		await expect(dialog).toContainText('25,00');
		await expect(dialog).not.toContainText('Virement');
	};
	await page.getByRole('button', { name: /Voir le détail · A1.*Ventes/ }).click();
	await inspect();
	await capture(page, testInfo, 'ca3-instalment');
	await page.goBack();
	await page.getByRole('button', { name: 'Joindre', exact: true }).click();
	await provideProof(page);
	await dialog.getByLabel('Date de dépôt').fill('2025-05-10');
	await dialog.getByRole('button', { name: 'Enregistrer le dépôt' }).click();
	await expect(page.getByText('À payer', { exact: true })).toBeVisible();
	created(
		await api.POST('/api/receipts/{receipt_id}/corrections', {
			params: { path: { receipt_id: receipt.id } },
			body: {
				reason: 'Encaissement en mai',
				receipt: { ...april, collection_date: '2025-05-01', payment_method: 'Virement' }
			}
		})
	);
	await page.reload();
	await expect(page.getByText(/données ont changé/)).toBeVisible();
	await page.setViewportSize(narrow);
	await page.getByText('Calcul au dépôt', { exact: true }).click();
	await page.getByRole('button', { name: /Voir le détail · 08.*TVA collectée/ }).click();
	await inspect();
	await dialog.getByText('Carte').scrollIntoViewIfNeeded();
	await expect(dialog.getByText('24/04/2025', { exact: true })).toBeInViewport();
	await expect(dialog.getByText(/25,00/)).toBeInViewport();
	await page.goBack();
	expect((await api.DELETE('/api/invoices/{invoice_id}', { params })).response.ok).toBe(true);
	await page.reload();
	await page.getByText('Calcul au dépôt', { exact: true }).click();
	await page.getByRole('button', { name: /Voir le détail · 08.*TVA collectée/ }).click();
	await inspect();
	await expect(dialog).toContainText('24/04/2025');
	await expect(dialog.getByRole('alert')).toHaveCount(0);
});

test('prepares only the last completed month and confirms deposit and payment from the shortcuts', async ({
	api,
	page,
	context
}, testInfo) => {
	await page.clock.install({ time: new Date('2025-12-15T12:00:00Z') });
	await context.grantPermissions(['clipboard-write', 'clipboard-read']);
	created(
		await api.PATCH('/api/settings/business', {
			body: {
				business_start: '2025-10-01',
				vat_liability: { from: '2025-10-01' },
				activities: [
					{ activity: 'Atelier', category: 'bic_goods' },
					{ activity: 'Studio', category: 'bic_services' }
				]
			}
		})
	);
	const october = created(await api.POST('/api/declarations', { body: { period: '2025-10-01' } }));
	const prior = october.declarations.find((row) => row.authority === 'tva')!;
	await attachFiling(api, prior.id);
	created(
		await api.POST('/api/declarations/{id}/filing', {
			params: { path: { id: prior.id } },
			body: { filing_date: '2025-11-10', amount: '-40', figures: [{ field: '27', amount: '40' }] }
		})
	);
	for (const [activity, net, vat, gross] of [
		['Atelier', '2050', '410', '2460'],
		['Studio', '2600', '520', '3120']
	]) {
		const receipt = created(
			await api.POST('/api/receipts', {
				body: {
					activity,
					net,
					vat,
					gross,
					customer: 'Maison Nord',
					collection_date: '2025-11-18',
					nature: 'Vente',
					origin: 'Site',
					payment_method: 'Virement'
				}
			})
		);
		created(
			await api.PATCH('/api/receipts/{receipt_id}/sale', {
				params: { path: { receipt_id: receipt.id } },
				body: { sale_date: '2025-11-18', supply: 'goods' }
			})
		);
	}
	const purchase = created(
		await api.POST('/api/purchases', {
			body: {
				supplier: 'Fil du Nord',
				reference: 'F-25',
				issue_date: '2025-11-12',
				payment_date: '2025-11-12',
				activity: 'Atelier',
				category: 'Filaments',
				payment_method: 'Carte',
				other_taxes: '0',
				professional_share: '1',
				vat_status: 'retained',
				vat_box: '20',
				net: '500',
				vat: '100',
				gross: '600',
				retained_vat: '100'
			}
		})
	);
	created(
		await api.POST('/api/purchases/{purchase_id}/evidence', {
			params: { path: { purchase_id: purchase.id } },
			...documentUpload()
		})
	);
	await page.goto('/declarations');
	const actions = page.getByRole('region', { name: 'Obligations du mois écoulé' });
	await expect(actions).toContainText(/790,00/);
	await expect(page.getByRole('table')).not.toContainText(/décembre 2025/i);
	await capture(page, testInfo, 'previous-month');
	await actions.getByRole('button', { name: /Copier le montant · Ventes/ }).click();
	await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toBe('2050');
	await actions.getByRole('button', { name: /Copier le montant · TVA à 20/ }).click();
	await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toBe('930');
	const search = page.getByRole('searchbox');
	await search.fill('octobre');
	await expect(actions).toBeHidden();
	await search.clear();
	await actions.getByRole('button', { name: /Joindre la déclaration · TVA/ }).click();
	await provideProof(page);
	const dialog = page.getByRole('dialog');
	await expect(dialog.getByLabel('Date de dépôt')).toHaveValue('2025-12-15');
	await expect(dialog.getByLabel('Solde déclaré')).toHaveValue('790');
	await dialog.getByRole('button', { name: 'Enregistrer le dépôt' }).click();
	const confirm = actions.getByRole('button', { name: /Confirmer le paiement · TVA/ });
	await expect(confirm).toBeVisible();
	await capture(page, testInfo, 'after-deposit');
	await confirm.click();
	await dialog.getByRole('button', { name: 'Annuler' }).click();
	await expect(confirm).toBeVisible();
	await confirm.click();
	await dialog.getByRole('button', { name: 'Confirmer le paiement' }).click();
	await expect(confirm).toHaveCount(0);
	await expect(
		actions.getByRole('button', { name: /Joindre la déclaration · Urssaf/ })
	).toBeVisible();
	const rows = created(await api.GET('/api/declarations'));
	const november = rows.find((row) => row.period === '2025-11-01' && row.authority === 'tva')!;
	expect(november.status).toBe('paid');
	expect(november.filing_receipt_ids).toHaveLength(1);
	expect(november.payment_proof_ids).toHaveLength(0);
	expect(rows).toHaveLength(4);
	await page.goto('/declarations?authority=tva&period=2025-11');
	await expect(page.getByRole('table').locator('tbody tr')).toHaveCount(1);
	await expect(page.getByRole('table')).toContainText('Payée');
	await page.goto('/declarations?status=paid&authority=tva&paid=2025-12');
	await expect(page.getByRole('table').locator('tbody tr')).toHaveCount(1);
	await expect(page.getByRole('table')).toContainText('Payée');
	await expect(actions).toBeHidden();
	await expect(page.getByText('TVA payée en décembre 2025')).toBeVisible();
	await page.getByRole('button', { name: 'Voir toutes les périodes' }).click();
	await expect(actions).toBeVisible();
});
