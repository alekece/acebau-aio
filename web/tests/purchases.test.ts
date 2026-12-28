import { execFileSync } from 'node:child_process';
import type { Download } from '@playwright/test';
import { created } from './seed.js';
import { expect, test } from './services.js';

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

const bookNames = {
	fr: {
		accounting: 'Comptabilité',
		receipts: 'Livre des recettes',
		purchases: 'Registre des achats'
	},
	en: {
		accounting: 'Accounting',
		receipts: 'Receipts book',
		purchases: 'Purchase register'
	}
};

for (const viewport of [
	{ width: 1440, height: 900 },
	{ width: 390, height: 844 }
]) {
	for (const [locale, names] of Object.entries(bookNames)) {
		test(`keeps accounting book names readable in ${locale} at ${viewport.width} × ${viewport.height}`, async ({
			page,
			api
		}, testInfo) => {
			await page.setViewportSize(viewport);
			await page.addInitScript((value) => localStorage.setItem('PARAGLIDE_LOCALE', value), locale);
			created(await api.POST('/api/purchases', { body: purchase }));
			created(
				await api.POST('/api/receipts', {
					body: {
						collection_date: '2025-12-12',
						customer: 'Camille Martin',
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

			const receipts = page.getByRole('tab', { name: names.receipts, exact: true });
			const purchases = page.getByRole('tab', { name: names.purchases, exact: true });
			const breadcrumb = page.locator('header').getByRole('navigation');
			const supplier = page.getByRole('link', { name: purchase.supplier, exact: true });
			const tabList = page.getByRole('tablist');

			async function capture(name: string) {
				if (testInfo.project.use.screenshot === 'on')
					await page.screenshot({
						path: testInfo.outputPath(name + '.png'),
						animations: 'disabled'
					});
			}

			async function expectBook(book: 'receipts' | 'purchases') {
				const active = book === 'receipts' ? receipts : purchases;
				await expect(active).toHaveAttribute('aria-selected', 'true');
				await expect(
					breadcrumb.getByRole('link', { name: names[book], exact: true })
				).toHaveAttribute('aria-current', 'page');
				await expect(page.getByRole('heading', { level: 1 })).toHaveAccessibleName(
					`${names.accounting} — ${names[book]}`
				);
				await expect(page.locator('html')).toHaveJSProperty('scrollWidth', viewport.width);
				for (const tab of [receipts, purchases]) await expect(tab).toBeInViewport({ ratio: 1 });
				await expect(tabList).toHaveJSProperty(
					'scrollWidth',
					await tabList.evaluate((list) => list.clientWidth)
				);
			}

			await page.goto('/accounting?tab=receipts');
			await expectBook('receipts');
			await expect(page.getByRole('link', { name: 'Camille Martin', exact: true })).toBeVisible();
			await capture('receipts');

			await receipts.press('ArrowRight');
			await expect(purchases).toBeFocused();
			await expectBook('purchases');
			await expect(page).toHaveURL(/\/accounting\?tab=purchases$/);
			await expect(supplier).toBeVisible();
			await capture('purchases');

			await supplier.press('Enter');
			const returnLink = breadcrumb.getByRole('link', { name: names.purchases, exact: true });
			await expect(returnLink).toHaveAttribute('href', '/accounting?tab=purchases');
			await expect(returnLink).toBeInViewport({ ratio: 1 });
			await expect(page.getByRole('heading', { level: 1 })).toHaveAccessibleName(purchase.supplier);
			await capture('purchase');

			await page.goBack();
			await expectBook('purchases');
			await expect(supplier).toBeVisible();
			await purchases.press('ArrowLeft');
			await expect(receipts).toBeFocused();
			await expectBook('receipts');

			await page.goto('/accounting?tab=purchases');
			await expectBook('purchases');
			await expect(supplier).toBeVisible();
		});
	}
}

test('retains April VAT on a shared December payment and keeps the original proof and correction', async ({
	page,
	api
}) => {
	await page.setContent('<h1>Facture F-2</h1>');
	const proof = { name: 'facture.pdf', mimeType: 'application/pdf', buffer: await page.pdf() };
	await page.goto('/accounting');
	await page.getByRole('tab', { name: bookNames.fr.purchases }).click();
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
	const upload = page.getByLabel('Joindre un justificatif');
	await expect(upload).toBeVisible();
	await upload.setInputFiles({ ...proof, buffer: Buffer.from('bad') });
	await expect(page.getByRole('alert')).toBeVisible();
	await page.goBack();
	await expect(page.getByText('1 dépense')).toBeVisible();
	await page.getByRole('button', { name: /^Filtres/ }).click();
	await page.getByRole('combobox', { name: 'Justificatif' }).click();
	await page.getByRole('option', { name: 'Justificatif manquant' }).click();
	await page.keyboard.press('Escape');
	await page.getByRole('link', { name: 'Justificatif manquant' }).click();
	await expect(upload).toBeFocused();
	await upload.setInputFiles(proof);
	const download = page.getByRole('link', { name: 'Télécharger' });
	await expect(download).toBeVisible();
	await page.getByRole('button', { name: 'Aperçu' }).click();
	await expect(page.locator('iframe')).toBeVisible();
	await expect(page.locator('iframe')).toHaveAttribute('src', /^blob:.*#view=Fit/);
	const original = await download.getAttribute('href');
	await page.getByRole('link', { name: bookNames.fr.purchases }).click();
	await expect(page.getByText('0 dépenses', { exact: true })).toBeVisible();
	await page.getByRole('button', { name: /^Filtres/ }).click();
	await page.getByRole('combobox', { name: 'Justificatif' }).click();
	await page.getByRole('option', { name: 'Justificatif joint' }).click();
	await page.keyboard.press('Escape');
	await page.getByRole('link', { name: 'Atelier' }).click();
	await page.getByRole('textbox', { name: 'HT', exact: true }).fill('50,50');
	await page.getByLabel('TTC').fill('61,50');
	await page.getByLabel('Motif de la correction').fill('Montant corrigé');
	await page.getByRole('button', { name: 'Corriger la dépense' }).click();
	await expect(
		page.getByText(
			'HT 50,50 € · TVA facturée 10,00 € · Autres taxes 1,00 € · TTC 61,50 € · TVA retenue 5,00 €'
		)
	).toBeVisible();
	await page.setViewportSize({ width: 390, height: 844 });
	await expect(page.locator('html')).toHaveJSProperty('scrollWidth', 390);
	const supplier = page.getByRole('link', { name: 'Atelier' });
	await supplier.focus();
	await page.keyboard.press('Enter');
	await expect(page.getByRole('spinbutton', { name: 'Part professionnelle' })).toHaveValue('50');
	await expect(page.locator('html')).toHaveJSProperty('scrollWidth', 390);
	await expect(page.getByLabel('Justification de la part professionnelle')).toHaveValue(
		'Usage mixte'
	);
	await expect(page.getByLabel('Mois de déduction')).toHaveValue('2026-04');
	await expect(page.getByLabel('Motif du rattrapage')).toHaveValue('Facture tardive');
	await expect(download).toHaveAttribute('href', original!);
	await page
		.locator('input[type=file]')
		.setInputFiles({ ...proof, name: 'remplacement.pdf', buffer: await page.pdf() });
	await expect(download).not.toHaveAttribute('href', original!);
	const replacement = await download.getAttribute('href');
	const correction = page.locator('details').filter({ hasText: 'Montant corrigé' });
	await correction.locator('summary').click();
	await expect(correction.getByRole('link', { name: 'Justificatif', exact: true })).toHaveAttribute(
		'href',
		replacement!
	);
	await page.getByText('Justificatifs précédents').click();
	await expect(page.getByRole('link', { name: 'Version 1' })).toHaveAttribute('href', original!);
	await expect(page.getByText(/\d{4}-\d{2}-\d{2} · Montant corrigé/)).toBeVisible();
	const initial = page.locator('details').filter({ hasText: 'Saisie initiale' });
	await initial.locator('summary').click();
	await expect(page.getByText('60,00 €')).toBeVisible();
	await expect(initial.getByRole('link', { name: 'Justificatif', exact: true })).toHaveAttribute(
		'href',
		original!
	);

	await page.getByRole('combobox', { name: 'Statut de la TVA' }).click();
	await page.getByRole('option', { name: 'Exclue' }).click();
	await page.getByLabel('Motif de la correction').fill('Déduction annulée');
	await page.getByRole('button', { name: 'Corriger la dépense' }).click();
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
	const header = page.getByRole('checkbox', { name: 'Sélectionner la page' });
	await header.click();
	await expect(page.getByText('5 lignes sélectionnées')).toBeVisible();
	await page.getByTitle('Page suivante').click();
	await expect(header).not.toBeChecked();
	await expect(page.getByRole('row').last().getByRole('checkbox')).not.toBeChecked();
	await header.click();
	await expect(page.getByText('6 lignes sélectionnées')).toBeVisible();
	await header.click();
	await expect(page.getByText('5 lignes sélectionnées')).toBeVisible();
	await page.getByRole('button', { name: 'Tout sélectionner' }).click();
	await expect(page.getByRole('row').last().getByRole('checkbox')).toBeChecked();
	await page.getByRole('link', { name: 'Atelier' }).click();
	await expect(page.getByRole('heading', { name: 'Atelier' })).toBeVisible();
	await page.goBack();
	await expect(page.getByText('6 lignes sélectionnées')).toBeVisible();
	await expect(page.getByRole('row')).toHaveCount(2);
	await expect(page.getByText('TTC 72,00 € · TVA retenue 12,00 €')).toBeVisible();
	await page.getByRole('button', { name: /^Filtres/ }).click();
	await from.fill('2025-12-02');
	await expect(page.getByText('6 dépenses')).toBeVisible();
	await expect(page.getByRole('button', { name: 'Dossier ZIP' })).toHaveCount(0);
	await page.getByRole('combobox', { name: 'Statut de la TVA' }).click();
	await page.getByRole('option', { name: 'Exclue' }).click();
	await expect(page.getByText('0 dépenses', { exact: true })).toBeVisible();
	await page.getByRole('combobox', { name: 'Statut de la TVA' }).click();
	await page.getByRole('option', { name: 'Retenue' }).click();
	await page.getByRole('combobox', { name: 'Mois de déduction' }).click();
	await page.getByRole('option', { name: '2026-05' }).click();
	await page.keyboard.press('Escape');
	await expect(page.getByText('1 dépense', { exact: true })).toBeVisible();
	await expect(page.getByRole('button', { name: 'Dossier ZIP' })).toHaveCount(0);
	await page.getByRole('tab', { name: bookNames.fr.receipts }).click();
	await expect(page.getByRole('button', { name: 'Ajouter une recette' })).toBeVisible();
});

for (const viewport of [
	{ width: 1440, height: 900 },
	{ width: 390, height: 844 }
]) {
	test(`collects checked proofs or every April match at ${viewport.width} × ${viewport.height}`, async ({
		page,
		api
	}, testInfo) => {
		await page.setViewportSize(viewport);
		async function capture(name: string) {
			await expect(page.locator('html')).toHaveJSProperty('scrollWidth', viewport.width);
			if (testInfo.project.use.screenshot === 'on')
				await page.screenshot({ path: testInfo.outputPath(name + '.png'), animations: 'disabled' });
		}
		await page.setContent('<h1>Justificatif de décembre</h1>');
		const decemberProof = await page.pdf();
		await page.setContent('<h1>Justificatif de mai</h1>');
		const mayProof = await page.pdf();
		for (let i = 0; i < 8; i++) {
			const row = created(
				await api.POST('/api/purchases', {
					body: {
						...purchase,
						supplier: [
							'Forma 3D',
							'Énergie Atelier',
							'Atelier République',
							'Nuage Studio',
							'Filament Lab',
							'Carton Nord',
							'Studio Vert',
							'Céramique Nord'
						][i],
						category: 'Matériel et machines',
						reference: i === 7 ? 'Hors recherche' : 'Archive-' + i,
						deduction_month: i === 6 ? '2026-05-01' : purchase.deduction_month
					}
				})
			);
			if (i === 0 || i === 6) {
				const form = new FormData();
				form.append(
					'file',
					new Blob([Uint8Array.from(i === 0 ? decemberProof : mayProof)]),
					'preuve.pdf'
				);
				created(
					await api.POST('/api/purchases/{purchase_id}/evidence', {
						params: { path: { purchase_id: row.id } },
						body: { file: 'preuve.pdf' },
						bodySerializer: () => form
					})
				);
			}
		}

		await page.goto('/accounting?tab=purchases');
		await expect(page.getByText('8 dépenses')).toBeVisible();
		const payment = page.getByRole('columnheader', { name: 'Date de paiement' });
		await expect(payment).toHaveAttribute('aria-sort', 'descending');
		await expect(page.getByRole('columnheader')).toHaveText(
			viewport.width === 390
				? ['', 'Date de paiement', 'Fournisseur', 'TTC']
				: [
						'',
						'Date de paiement',
						'Fournisseur',
						'Catégorie',
						'HT',
						'TVA facturée',
						'TTC',
						'Statut de la TVA',
						'Mois de déduction'
					]
		);
		await capture('purchases');
		await page.getByRole('searchbox').fill(' Archive- ');
		await page.getByRole('button', { name: /^Filtres/ }).click();
		await page.getByRole('combobox', { name: 'Mois de déduction' }).click();
		await page.getByRole('option', { name: '2026-04' }).click();
		await page.keyboard.press('Escape');
		await expect(page.getByText('6 dépenses')).toBeVisible();
		await page.getByRole('combobox', { name: 'Lignes par page' }).click();
		await page.getByRole('option', { name: '5 par page', exact: true }).click();

		const button = page.getByRole('button', { name: 'Dossier ZIP' });
		const header = page.getByRole('checkbox', { name: 'Sélectionner la page' });
		const missing = page.getByRole('checkbox', { name: 'Sélectionner la dépense Archive-5' });
		await expect(button).toHaveCount(0);
		await missing.click();
		await expect(header).toHaveAttribute('aria-checked', 'mixed');
		await expect(button).toBeEnabled();
		await page.getByTitle('Page suivante').click();
		await expect(header).not.toBeChecked();
		await page.getByRole('checkbox', { name: 'Sélectionner la dépense Archive-0' }).click();
		await expect(header).toBeChecked();
		await expect(
			page.getByText('12/12/2025', { exact: true }).filter({ visible: true })
		).toBeVisible();
		await page.getByTitle('Page précédente').click();
		await expect(missing).toBeChecked();
		await expect(page.getByText('2 lignes sélectionnées')).toBeVisible();
		await expect(page.getByText('1 justificatif manquant')).toBeVisible();
		await expect(button).toBeInViewport();
		await capture('selection');
		async function collect(method: 'GET' | 'POST') {
			const [download, request] = await Promise.all([
				page.waitForEvent('download'),
				page.waitForRequest((r) => r.url().includes('/api/purchases/evidence?')),
				button.click()
			]);
			expect(request.method()).toBe(method);
			const query = new URL(request.url()).searchParams;
			expect(query.get('deduction_month')).toBe('2026-04-01');
			expect(query.get('search')).toBe('Archive-');
			expect(download.suggestedFilename()).toBe('justificatifs.zip');
			return readEvidence(download);
		}
		const subset = await collect('POST');
		expect(subset.manifest.missing).toBe(1);
		expect(subset.manifest.purchases.map(({ reference }) => reference)).toEqual([
			'Archive-5',
			'Archive-0'
		]);
		expect(subset.manifest.purchases[0].file).toBeNull();
		expect(subset.entries).toEqual([subset.manifest.purchases[1].file, 'manifest.json']);
		expect(subset.read(subset.manifest.purchases[1].file!)).toEqual(decemberProof);
		await page.getByRole('button', { name: 'Tout sélectionner' }).click();
		await expect(header).toBeChecked();
		await expect(page.getByText('6 lignes sélectionnées')).toBeVisible();
		await expect(page.getByText('5 justificatifs manquants')).toBeVisible();
		const before = await collect('GET');
		expect(before.manifest.missing).toBe(5);
		expect(before.manifest.purchases.map(({ reference }) => reference)).toEqual([
			'Archive-5',
			'Archive-4',
			'Archive-3',
			'Archive-2',
			'Archive-1',
			'Archive-0'
		]);
		expect(before.manifest.purchases.filter(({ file }) => file === null)).toHaveLength(5);
		const december = before.manifest.purchases.find(({ reference }) => reference === 'Archive-0');
		expect(december?.file).toMatch(/\.pdf$/);
		expect(before.entries).toEqual([december?.file, 'manifest.json']);
		expect(before.read(december!.file!)).toEqual(decemberProof);

		await page.getByRole('button', { name: 'Tout désélectionner' }).click();
		await expect(missing).not.toBeChecked();
		await expect(button).toHaveCount(0);
		const warning = page
			.getByRole('row')
			.filter({ has: missing })
			.getByRole('link', { name: 'Justificatif manquant' });
		await expect(warning).toBeInViewport();
		await warning.click();
		const upload = page.getByLabel('Joindre un justificatif');
		await expect(upload).toBeFocused();
		await expect(upload).toBeInViewport();
		await upload.setInputFiles({
			name: 'facture.pdf',
			mimeType: 'application/pdf',
			buffer: mayProof
		});
		const current = page.getByRole('link', { name: 'Télécharger' });
		await expect(current).toBeVisible();
		const original = await current.getAttribute('href');
		const replacement = await page.pdf();
		const [picker] = await Promise.all([
			page.waitForEvent('filechooser'),
			page.getByRole('button', { name: 'Remplacer le justificatif' }).click()
		]);
		await picker.setFiles({
			name: 'nouveau.pdf',
			mimeType: 'application/pdf',
			buffer: replacement
		});
		await expect(current).not.toHaveAttribute('href', original!);
		await page.getByText('Justificatifs précédents').click();
		await expect(page.getByRole('link', { name: 'Version 1' })).toHaveAttribute('href', original!);
		await page.goBack();
		await expect(page.getByRole('searchbox')).toHaveValue(' Archive- ');
		await expect(page.getByText('6 dépenses')).toBeVisible();
		await expect(warning).toHaveCount(0);
		await missing.click();
		await page.getByRole('button', { name: 'Tout sélectionner' }).click();
		const after = await collect('GET');
		expect(after.manifest.missing).toBe(4);
		const attached = after.manifest.purchases.find(({ reference }) => reference === 'Archive-5');
		expect(attached?.file).toMatch(/\.pdf$/);
		expect(after.entries).toEqual([attached?.file, december?.file, 'manifest.json']);

		expect(after.read(attached!.file!)).toEqual(replacement);
		await page.route('**/api/purchases/evidence?*', (route) =>
			route.fulfill({ status: 422, json: { code: 'invalid_input' } })
		);
		await button.click();
		await expect(page.getByRole('alert')).toHaveText(
			'Une valeur est manquante ou invalide ; corrigez-la puis réessayez.'
		);
		await expect(page.getByText('6 dépenses')).toBeVisible();
		await page.getByRole('button', { name: 'Fermer et désélectionner' }).click();
		await expect(button).toHaveCount(0);
		await expect(header).not.toBeChecked();
		const total = page.getByRole('columnheader', { name: 'TTC' });
		await total.getByRole('button').click();
		await page.getByTitle('Page suivante').click();
		const supplier = page.getByRole('link', { name: 'Forma 3D' });
		await supplier.hover();
		await supplier.focus();
		await page.keyboard.press('Enter');
		await expect(page.getByRole('heading', { name: 'Forma 3D' })).toBeVisible();
		await expect(page.getByRole('dialog')).toHaveCount(0);
		await expect(page.getByText('preuve.pdf')).toBeVisible();
		await capture('purchase');
		await page.getByRole('link', { name: bookNames.fr.purchases }).click();
		await expect(page.getByRole('row')).toHaveCount(2);
		await expect(total).toHaveAttribute('aria-sort', 'ascending');
		await expect(page.getByRole('searchbox')).toHaveValue(' Archive- ');
		await page.getByText('12/12/2025', { exact: true }).filter({ visible: true }).click();
		await expect(page.getByRole('heading', { name: 'Forma 3D' })).toBeVisible();
	});
}
async function readEvidence(download: Download) {
	const path = await download.path();
	const read = (file: string) => execFileSync('unzip', ['-p', path, file]);
	return {
		read,
		entries: execFileSync('unzip', ['-Z1', path], { encoding: 'utf8' }).trim().split('\n'),
		manifest: JSON.parse(read('manifest.json').toString('utf8')) as {
			missing: number;
			purchases: { reference: string; file: string | null }[];
		}
	};
}
