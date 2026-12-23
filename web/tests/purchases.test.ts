import { created } from './seed.js';
import { expect, test } from './services.js';

test('retains April VAT on a shared December payment and keeps the original proof and correction', async ({
	page,
	api
}) => {
	await page.setContent('<h1>Facture F-2</h1>');
	const proof = { name: 'facture.pdf', mimeType: 'application/pdf', buffer: await page.pdf() };
	await page.goto('/accounting');
	await page.getByRole('tab', { name: 'Livre des dépenses' }).click();
	await page.getByRole('button', { name: 'Ajouter une dépense' }).click();
	const dialog = page.getByRole('dialog');
	for (const [name, value] of Object.entries({
		Fournisseur: 'Atelier',
		Référence: 'F-2',
		Catégorie: 'Fournitures',
		'Mode de paiement': 'Carte',
		'Justification de la part professionnelle': 'Usage mixte',
		HT: '49',
		'TVA facturée': '10',
		'Autres taxes': '1',
		TTC: '60'
	})) {
		await dialog.getByRole('textbox', { name, exact: true }).fill(value);
	}
	await dialog.getByLabel('Date d’émission').fill('2025-12-01');
	await dialog.getByLabel('Date de paiement').fill('2025-12-10');
	await dialog.getByRole('spinbutton', { name: 'Part professionnelle' }).fill('50');
	await dialog.getByRole('checkbox', { name: 'Dépense commune' }).click();
	await dialog.getByRole('combobox', { name: 'Statut de la TVA' }).click();
	await page.getByRole('option', { name: 'Retenue' }).click();
	await dialog.getByLabel('TVA retenue').fill('5');
	await dialog.getByRole('combobox', { name: 'Case CA3' }).click();
	await page.getByRole('option', { name: /20 ·/ }).click();
	await dialog.getByLabel('Mois d’origine').fill('2025-12');
	await dialog.getByLabel('Mois de déduction').fill('2026-04');
	await dialog.getByLabel('Motif du rattrapage').fill('Facture tardive');
	const save = dialog.getByRole('button', { name: 'Enregistrer' });
	await save.click();
	const upload = dialog.getByLabel('Joindre un justificatif');
	await expect(upload).toBeVisible();
	await upload.setInputFiles({ ...proof, buffer: Buffer.from('bad') });
	await expect(dialog.getByRole('alert')).toBeVisible();
	await page.keyboard.press('Escape');
	await expect(page.getByText('1 dépense')).toBeVisible();
	await page.getByRole('button', { name: /^Filtres/ }).click();
	await page.getByRole('combobox', { name: 'Justificatif' }).click();
	await page.getByRole('option', { name: 'Justificatif manquant' }).click();
	await page.keyboard.press('Escape');
	await page.getByRole('button', { name: 'Justificatif manquant' }).click();
	await expect(upload).toBeFocused();
	await upload.setInputFiles(proof);
	const download = dialog.getByRole('link', { name: 'Télécharger' });
	await expect(download).toBeVisible();
	await expect(dialog.locator('iframe')).toHaveAttribute('src', /^blob:.*#view=Fit/);
	const original = await download.getAttribute('href');
	await page.keyboard.press('Escape');
	await expect(page.getByText('0 dépenses', { exact: true })).toBeVisible();
	await page.getByRole('button', { name: /^Filtres/ }).click();
	await page.getByRole('combobox', { name: 'Justificatif' }).click();
	await page.getByRole('option', { name: 'Justificatif joint' }).click();
	await page.keyboard.press('Escape');
	await page.getByRole('button', { name: 'Atelier' }).click();
	await dialog.getByRole('button', { name: 'Corriger la dépense' }).click();
	await dialog.getByRole('textbox', { name: 'HT', exact: true }).fill('50,50');
	await dialog.getByLabel('TTC').fill('61,50');
	await dialog.getByLabel('Motif de la correction').fill('Montant corrigé');
	await save.click();
	await expect(
		page.getByText(
			'HT 50,50 € · TVA facturée 10,00 € · Autres taxes 1,00 € · TTC 61,50 € · TVA retenue 5,00 €'
		)
	).toBeVisible();
	await page.setViewportSize({ width: 390, height: 844 });
	await expect(page.locator('html')).toHaveJSProperty('scrollWidth', 390);
	const supplier = page.getByRole('button', { name: 'Atelier' });
	await supplier.focus();
	await page.keyboard.press('Enter');
	await expect(dialog.getByRole('definition').filter({ hasText: '50 %' })).toBeVisible();
	expect(await dialog.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
	await expect(dialog.getByRole('definition').filter({ hasText: 'Usage mixte' })).toBeVisible();
	await expect(dialog.getByRole('definition').filter({ hasText: '2026-04' })).toBeVisible();
	await expect(dialog.getByRole('definition').filter({ hasText: 'Facture tardive' })).toBeVisible();
	await expect(download).toHaveAttribute('href', original!);
	await dialog
		.getByLabel('Remplacer le justificatif')
		.setInputFiles({ ...proof, name: 'remplacement.pdf', buffer: await page.pdf() });
	await expect(download).not.toHaveAttribute('href', original!);
	await dialog.getByText('Justificatifs précédents').click();
	await expect(dialog.getByRole('link', { name: 'Version 1' })).toHaveAttribute('href', original!);
	await expect(dialog.getByText(/\d{4}-\d{2}-\d{2} · Montant corrigé/)).toBeVisible();
	await dialog.getByText(/Saisie initiale/).click();
	await expect(dialog.getByText('60,00 €')).toBeVisible();
	await expect(dialog.getByRole('link', { name: 'Justificatif' })).toHaveAttribute(
		'href',
		original!
	);
	await dialog.getByRole('button', { name: 'Corriger la dépense' }).click();
	await dialog.getByRole('combobox', { name: 'Statut de la TVA' }).click();
	await page.getByRole('option', { name: 'Exclue' }).click();
	await dialog.getByLabel('Motif de la correction').fill('Déduction annulée');
	await save.click();
	await expect(page.getByText('TVA retenue 0,00 €')).toBeVisible();
	const book = created(await api.GET('/api/purchases'));
	expect(book.page.total).toBe(1);
	expect(book.page.records[0].payment).toMatchObject({
		vat_status: 'excluded',
		deduction_month: null,
		vat_box: null,
		catch_up_reason: null
	});
});

test('filters by deduction month separately from payment and selects shared costs across pages', async ({
	page,
	api
}) => {
	const purchase = {
		supplier: 'Atelier',
		reference: 'F-3',
		category: 'Fournitures',
		payment_method: 'Carte',
		payment_date: '2025-12-12',
		issue_date: '2025-12-10',
		net: '10',
		vat: '2',
		other_taxes: '0',
		gross: '12',
		professional_share: '1',
		vat_status: 'retained',
		retained_vat: '2',
		vat_box: '20',
		original_month: '2025-12-01',
		deduction_month: '2026-04-01',
		catch_up_reason: 'Retard'
	} as const;
	for (let i = 0; i < 8; i++) {
		created(
			await api.POST('/api/purchases', {
				body: {
					...purchase,
					reference: 'F-' + i,
					activity: i === 0 ? 'Studio' : null,
					deduction_month: i === 1 ? '2026-05-01' : purchase.deduction_month
				}
			})
		);
	}
	await page.goto('/accounting?tab=purchases');
	await expect(page.getByText('8 dépenses')).toBeVisible();
	const search = page.getByRole('searchbox');
	await search.fill('f-7');
	await expect(page.getByText('1 dépense', { exact: true })).toBeVisible();
	await search.fill('TELier');
	await expect(page.getByText('8 dépenses')).toBeVisible();
	await page.getByRole('button', { name: /^Filtres/ }).click();
	for (const [name, choice] of [
		['Statut de la TVA', 'Retenue'],
		['Justificatif', 'Justificatif manquant'],
		['Mois de déduction', '2026-04'],
		['Affectation', 'Dépense commune'],
		['Catégorie', 'Fournitures'],
		['Mode de paiement', 'Carte']
	]) {
		await page.getByRole('combobox', { name }).click();
		await page.getByRole('option', { name: choice }).click();
	}
	const from = page.getByLabel('Payée à partir du');
	await from.fill('2026-04-01');
	await expect(page.getByText('0 dépenses', { exact: true })).toBeVisible();
	await from.fill('2025-12-01');
	await page.getByLabel('Payée jusqu’au').fill('2025-12-31');
	await page.keyboard.press('Escape');
	await expect(page.getByText('6 dépenses')).toBeVisible();
	await expect(page.getByText('TTC 72,00 € · TVA retenue 12,00 €')).toBeVisible();
	await page.getByRole('combobox', { name: 'Lignes par page' }).click();
	await page.getByRole('option', { name: '5 par page', exact: true }).click();
	await page.getByRole('checkbox', { name: /toutes les dépenses/ }).click();
	await page.getByTitle('Page suivante').click();
	await expect(page.getByRole('row').last().getByRole('checkbox')).toBeChecked();
	await page.getByRole('button', { name: 'Atelier' }).click();
	await page.keyboard.press('Escape');
	await expect(page.getByText('TTC 72,00 € · TVA retenue 12,00 €')).toBeVisible();
	await page.getByRole('button', { name: /^Filtres/ }).click();
	await page.getByRole('combobox', { name: 'Statut de la TVA' }).click();
	await page.getByRole('option', { name: 'Exclue' }).click();
	await expect(page.getByText('0 dépenses', { exact: true })).toBeVisible();
	await page.getByRole('combobox', { name: 'Statut de la TVA' }).click();
	await page.getByRole('option', { name: 'Retenue' }).click();
	await page.getByRole('combobox', { name: 'Mois de déduction' }).click();
	await page.getByRole('option', { name: '2026-05' }).click();
	await page.keyboard.press('Escape');
	await expect(page.getByText('1 dépense', { exact: true })).toBeVisible();
	await expect(page.getByRole('button', { name: /Sélection \(/ })).toHaveCount(0);
	await page.getByRole('tab', { name: 'Livre de recettes' }).click();
	await expect(page.getByRole('button', { name: 'Ajouter une recette' })).toBeVisible();
});
