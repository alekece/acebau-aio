import { execFileSync } from 'node:child_process';
import type { Download } from '@playwright/test';
import { attachFiling, created, proof as imageProof } from './seed.js';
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
		invoices: 'Factures',
		purchases: 'Achats'
	},
	en: {
		accounting: 'Accounting',
		invoices: 'Invoices',
		purchases: 'Purchases'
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
			const invoices = page.getByRole('tab', { name: names.invoices, exact: true });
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

			async function expectBook(book: 'invoices' | 'purchases') {
				const active = book === 'invoices' ? invoices : purchases;
				await expect(active).toHaveAttribute('aria-selected', 'true');
				await expect(
					breadcrumb.getByRole('link', { name: names[book], exact: true })
				).toHaveAttribute('aria-current', 'page');
				await expect(page.getByRole('heading', { level: 1 })).toHaveAccessibleName(
					`${names.accounting} — ${names[book]}`
				);
				await expect(page.locator('html')).toHaveJSProperty('scrollWidth', viewport.width);
				for (const tab of [invoices, purchases]) await expect(tab).toBeInViewport({ ratio: 1 });
				await expect(tabList).toHaveJSProperty(
					'scrollWidth',
					await tabList.evaluate((list) => list.clientWidth)
				);
			}

			await page.goto('/accounting?tab=invoices');
			await expectBook('invoices');
			await expect(page.getByRole('tab', { name: /Livre des recettes|Receipts book/ })).toHaveCount(
				0
			);
			await capture('invoices');

			await invoices.press('ArrowRight');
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
			await expect(invoices).toBeFocused();
			await expectBook('invoices');

			await page.goto('/accounting?tab=purchases');
			await expectBook('purchases');
			await expect(supplier).toBeVisible();
		});
	}
}

test('records TTC now and completes that same payment from the reminder before the VAT filing', async ({
	page,
	api
}, testInfo) => {
	created(
		await api.PATCH('/api/settings/business', {
			body: { business_start: '2025-01-01', vat_liability: { from: '2025-03-15' } }
		})
	);
	await page.setContent('<h1>Facture F-2</h1>');
	const proof = { name: 'facture.pdf', mimeType: 'application/pdf', buffer: await page.pdf() };
	const capture = async (name: string) => {
		if (testInfo.project.use.screenshot === 'on')
			await page.screenshot({ path: testInfo.outputPath(name + '.png'), animations: 'disabled' });
	};
	await page.goto('/accounting?tab=purchases');
	await page.getByRole('button', { name: 'Ajouter une dépense' }).click();
	const dialog = page.getByRole('dialog');
	await dialog.getByRole('combobox', { name: 'Fournisseur' }).click();
	await page.getByPlaceholder('Rechercher…').last().fill('Atelier papier');
	await page.getByRole('option', { name: /Créer « Atelier papier »/ }).click();
	await dialog.getByLabel('Date de paiement').fill('2025-04-04');
	await dialog.getByLabel('TTC').fill('96');
	await expect(dialog.getByRole('textbox', { name: 'HT', exact: true })).toHaveCount(0);
	await expect(dialog.getByLabel('Date d’émission')).toHaveCount(0);
	await expect(dialog.getByRole('combobox', { name: 'Catégorie' })).toHaveText('Choisir…');
	await expect(dialog.getByRole('combobox', { name: 'Mode de paiement' })).toHaveText(
		'Carte bancaire'
	);
	await capture('ttc');
	await page.route(
		'**/api/purchases',
		async (route) => {
			const saved = await route.fetch();
			expect(saved.status()).toBe(201);
			await route.abort();
		},
		{ times: 1 }
	);
	await dialog.getByRole('button', { name: 'Ajouter la dépense' }).click();
	await expect(dialog.getByRole('alert')).toBeVisible();
	await dialog.getByRole('button', { name: 'Ajouter la dépense' }).click();
	await expect(dialog).toHaveCount(0);
	const row = page.getByRole('row').filter({ hasText: 'Atelier papier' });
	await expect(row).toContainText('À justifier');
	const read = async () => created(await api.GET('/api/purchases'));
	const initial = await read();
	const id = initial.page.records[0].id;
	expect(initial.page.total).toBe(1);
	expect(initial.page.records[0].payment).toMatchObject({
		gross: '96',
		net: null,
		vat: null,
		vat_status: 'pending'
	});
	await capture('achats');
	await page.goto('/accounting');
	await page.getByRole('link', { name: /1 justificatif manquant/ }).click();
	await expect(page).toHaveURL(/missing_evidence/);
	await expect(row).toBeVisible();
	const attach = async (file: typeof proof) => {
		const [picker] = await Promise.all([
			page.waitForEvent('filechooser'),
			page.getByRole('button', { name: 'Ajouter un justificatif' }).click()
		]);
		await picker.setFiles(file);
		await dialog.getByRole('textbox', { name: 'HT', exact: true }).fill('80');
		await dialog.getByRole('textbox', { name: 'TVA', exact: true }).fill('16');
		await expect(dialog.getByLabel('TTC')).toBeDisabled();
		await expect(dialog.getByLabel('TTC')).toHaveValue('96,00');
	};
	const save = dialog.getByRole('button', { name: 'Enregistrer' });
	await attach({ ...proof, buffer: Buffer.from('bad') });
	await save.click();
	await expect(dialog.getByRole('alert')).toBeVisible();
	expect(await read()).toEqual(initial);
	await dialog.getByRole('button', { name: 'Annuler' }).click();
	await attach(proof);
	await dialog.getByRole('textbox', { name: 'TVA', exact: true }).fill('17');
	await expect(dialog.getByRole('alert')).toContainText('96,00');
	await dialog.getByRole('textbox', { name: 'TVA', exact: true }).fill('16');
	await save.click();
	await expect(dialog).toHaveCount(0);
	await expect(row).toHaveCount(0);
	await expect(page.getByText('Tous les achats sont justifiés')).toBeVisible();
	await page.getByRole('button', { name: 'Voir les achats' }).click();
	await expect(row).toHaveCount(1);
	const updated = await read();
	expect(updated.page.total).toBe(1);
	expect(updated.page.records[0]).toMatchObject({
		id,
		claimed_month: null,
		payment: {
			net: '80',
			vat: '16',
			gross: '96',
			retained_vat: '16',
			vat_status: 'retained',
			payment_date: '2025-04-04'
		}
	});
	await page.goto('/accounting/purchases/' + id);
	await expect(page.getByText('À déduire')).toBeVisible();
	await expect(page.getByText('facture.pdf')).toBeVisible();
	await expect(page.getByLabel('TVA déductible')).toHaveValue('16,00');
	await capture('deduction');
	const issued = page.getByLabel('Date d’émission');
	await expect(issued).toHaveValue('');
	await issued.fill('2025-03-10');
	await expect(page.getByText('À vérifier', { exact: true })).toBeVisible();
	await expect(page.getByLabel('TVA déductible')).toHaveValue('0,00');
	await expect(page.getByRole('textbox', { name: 'TVA', exact: true })).toHaveValue('16');
	await issued.fill('2025-04-02');
	await expect(page.getByText('À déduire')).toBeVisible();
	await expect(page.getByLabel('TVA déductible')).toHaveValue('16,00');
	await expect
		.poll(async () => (await read()).page.records[0].payment.issue_date)
		.toBe('2025-04-02');
	await page.getByRole('button', { name: 'Aperçu' }).click();
	await expect(dialog.locator('iframe')).toHaveAttribute('src', /^blob:.*#view=Fit/);
	await page.keyboard.press('Escape');
	const { declarations } = created(
		await api.POST('/api/declarations', { body: { period: '2025-04-01' } })
	);
	const vat = declarations.find((r) => r.authority === 'tva')!;
	await attachFiling(api, vat.id);
	created(
		await api.POST('/api/declarations/{id}/filing', {
			params: { path: { id: vat.id } },
			body: { filing_date: '2025-05-20', amount: '-16', figures: [{ field: '20', amount: '16' }] }
		})
	);
	await page.reload();
	await expect(page.getByText('Déduite', { exact: true })).toBeVisible();
	await expect(page.getByText('2025-04', { exact: true })).toBeVisible();
	await page.getByRole('link', { name: 'Achats', exact: true }).click();
	await expect(row).toContainText('Déduite');
	await expect(row).toContainText('2025-04');
});

test('shows no deductible VAT on a supplier invoice for an exempt business', async ({
	page,
	api
}) => {
	created(await api.PATCH('/api/settings/business', { body: { vat_liability: 'exempt' } }));
	await page.setContent('<h1>Facture F-3</h1>');
	const row = created(
		await api.POST('/api/purchases/confirm', {
			body: {
				purchase: {
					...purchase,
					original_month: null,
					deduction_month: null,
					catch_up_reason: null
				},
				file: { name: 'papier.pdf', content: (await page.pdf()).toString('base64') }
			}
		})
	);
	await page.goto('/accounting/purchases/' + row.id);
	await expect(page.getByText('Exclue', { exact: true })).toBeVisible();
	await expect(page.getByLabel('TVA déductible')).toHaveValue('0,00');
	await expect(page.getByRole('textbox', { name: 'TVA', exact: true })).toHaveValue('2');
});

test('preserves excluded and partially deductible VAT when correcting dates or retyping a value', async ({
	page,
	api
}) => {
	for (const vat_status of ['excluded', 'retained'] as const) {
		const retained = vat_status === 'retained';
		const retained_vat = retained ? '8' : '0';
		const row = created(
			await api.POST('/api/purchases', {
				body: {
					...purchase,
					reference: vat_status,
					net: '80',
					vat: '16.00',
					gross: '96',
					vat_status,
					retained_vat,
					vat_box: retained ? '20' : null,
					original_month: null,
					deduction_month: null,
					catch_up_reason: null
				}
			})
		);
		const read = async () =>
			created(
				await api.GET('/api/purchases/{purchase_id}', { params: { path: { purchase_id: row.id } } })
			).payment;
		await page.goto('/accounting/purchases/' + row.id);
		await page.getByLabel('Date de paiement').fill('2026-01-03');
		await expect.poll(read).toMatchObject({
			payment_date: '2026-01-03',
			deduction_month: retained ? '2026-01-01' : null,
			vat_status,
			retained_vat
		});
		const vat = page.getByRole('textbox', { name: 'TVA', exact: true });
		await vat.fill('16');
		await vat.blur();
		await expect.poll(read).toMatchObject({ vat: '16', vat_status, retained_vat });
		await page.reload();
		await expect(page.getByLabel('TVA déductible')).toHaveValue(retained_vat + ',00');
	}
});

test('adds an invoice at purchase time and edits its amounts in place without exposing the audit trail', async ({
	page,
	api
}, testInfo) => {
	await page.setContent('<h1>Fournitures</h1>');
	const proof = { name: 'papier.pdf', mimeType: 'application/pdf', buffer: await page.pdf() };
	await page.goto('/accounting?tab=purchases');
	await page.getByRole('button', { name: 'Ajouter une dépense' }).click();
	const dialog = page.getByRole('dialog');
	await dialog.getByRole('combobox', { name: 'Fournisseur' }).click();
	await page.getByPlaceholder('Rechercher…').last().fill('Atelier');
	await page.getByRole('option', { name: /Créer « Atelier »/ }).click();
	await dialog.getByLabel('TTC').fill('96');
	await dialog.locator('input[type=file]').setInputFiles(proof);
	await expect(dialog.getByText(/Payé · 96,00/)).toBeVisible();
	await expect(dialog.getByLabel('TTC')).toHaveValue('96,00');
	await dialog.getByRole('textbox', { name: 'HT', exact: true }).fill('80');
	await dialog.getByRole('button', { name: /Utiliser 16,00/ }).click();
	await expect(dialog.getByRole('textbox', { name: 'TVA', exact: true })).toHaveValue('16');
	await expect(dialog.getByLabel('TTC')).toHaveValue('96,00');
	if (testInfo.project.use.screenshot === 'on')
		await page.screenshot({
			path: testInfo.outputPath('justificatif.png'),
			animations: 'disabled'
		});
	await dialog.getByRole('button', { name: 'Ajouter la dépense' }).click();
	await page.getByRole('link', { name: 'Atelier' }).click();
	await expect(page.getByText('Historique')).toHaveCount(0);
	await expect(page.getByLabel('TTC')).toBeDisabled();
	await page.getByRole('textbox', { name: 'HT', exact: true }).fill('81,50');
	await page.getByRole('textbox', { name: 'HT', exact: true }).blur();
	await expect(page.getByLabel('TTC')).toHaveValue('97,50');
	await page.getByRole('spinbutton', { name: 'Part professionnelle' }).fill('50');
	await page.getByRole('spinbutton', { name: 'Part professionnelle' }).blur();
	await expect(page.getByLabel('TVA déductible')).toHaveValue('8,00');
	const payment = async () => created(await api.GET('/api/purchases')).page.records[0].payment;
	await expect.poll(async () => (await payment()).professional_share).toBe('0.5');
	await page.reload();
	await expect(page.getByLabel('TTC')).toHaveValue('97,50');
	await expect(page.getByLabel('TVA déductible')).toHaveValue('8,00');
	await page.getByRole('link', { name: 'Achats', exact: true }).click();
	await page.getByRole('button', { name: 'Supprimer', exact: true }).click();
	await page.getByRole('alertdialog').getByRole('button', { name: 'Supprimer' }).click();
	await expect(page.getByRole('link', { name: 'Atelier' })).toHaveCount(0);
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
		['Statut', 'À déduire'],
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
	await expect(page.getByRole('cell', { name: '12,00 €' }).first()).toBeVisible();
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
	await expect(page.getByRole('cell', { name: '12,00 €' }).first()).toBeVisible();
	await page.getByRole('button', { name: /^Filtres/ }).click();
	await from.fill('2025-12-02');
	await expect(page.getByText('6 dépenses')).toBeVisible();
	await expect(page.getByRole('button', { name: 'Dossier ZIP' })).toHaveCount(0);
	await page.getByRole('combobox', { name: 'Statut' }).click();
	await page.getByRole('option', { name: 'Exclue' }).click();
	await expect(page.getByText('0 dépenses', { exact: true })).toBeVisible();
	await page.getByRole('combobox', { name: 'Statut' }).click();
	await page.getByRole('option', { name: 'À déduire' }).click();
	await page.getByRole('combobox', { name: 'Mois de déduction' }).click();
	await page.getByRole('option', { name: '2026-05' }).click();
	await page.keyboard.press('Escape');
	await expect(page.getByText('1 dépense', { exact: true })).toBeVisible();
	await expect(page.getByRole('button', { name: 'Dossier ZIP' })).toHaveCount(0);
	await page.getByRole('tab', { name: bookNames.fr.invoices }).click();
	await expect(page.getByRole('button', { name: 'Importer une facture' })).toBeVisible();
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
				? ['', 'Date de paiement', 'Fournisseur', 'TTC', 'Actions']
				: [
						'',
						'Date de paiement',
						'Fournisseur',
						'Catégorie',
						'HT',
						'TVA',
						'TTC',
						'Statut',
						'Mois de déduction',
						'Actions'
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
			.getByRole('link', { name: 'Joindre un justificatif' });
		await expect(warning).toBeInViewport();
		await warning.click();
		const upload = page.getByRole('button', { name: 'Joindre un justificatif' });
		await expect(upload).toBeFocused();
		await expect(upload).toBeInViewport();
		await page.locator('input[type=file]').setInputFiles({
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
		await expect(page.getByText('Justificatifs précédents')).toHaveCount(0);
		const proofs = created(await api.GET('/api/purchases')).page.records.find(
			(row) => row.payment.reference === 'Archive-5'
		)!.evidence_ids;
		expect(proofs).toHaveLength(2);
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

test('checks the proposed VAT against the paid amount when attaching the last missing proof on mobile', async ({
	page,
	api
}, testInfo) => {
	await page.setViewportSize({ width: 390, height: 844 });
	created(
		await api.PATCH('/api/settings/business', {
			body: { business_start: '2025-01-01', vat_liability: { from: '2025-01-01' } }
		})
	);
	const payment = created(
		await api.POST('/api/purchases', {
			body: {
				supplier: 'Papier Iris',
				payment_date: '2025-06-11',
				payment_method: 'Carte',
				gross: '96',
				other_taxes: '0',
				professional_share: '1',
				vat_status: 'pending',
				retained_vat: '0'
			}
		})
	);
	await page.goto('/accounting?tab=purchases&missing_evidence');
	const [picker] = await Promise.all([
		page.waitForEvent('filechooser'),
		page.getByRole('button', { name: 'Ajouter un justificatif' }).click()
	]);
	await picker.setFiles({ name: 'papier.png', mimeType: 'image/png', buffer: imageProof });
	const dialog = page.getByRole('dialog');
	await expect(dialog.getByText(/Payé · 96,00/)).toBeVisible();
	await expect(dialog.getByText(/Papier Iris/)).not.toContainText('96,00');
	const net = dialog.getByRole('textbox', { name: 'HT', exact: true });
	const vat = dialog.getByRole('textbox', { name: 'TVA', exact: true });
	await net.fill('79,50');
	await expect(dialog.getByRole('button', { name: /Utiliser 16,50/ })).toBeVisible();
	await net.fill('80');
	await expect(vat).toHaveValue('');
	await dialog.getByRole('button', { name: /Utiliser 16,00/ }).click();
	await expect(vat).toHaveValue('16');
	await expect(dialog.getByLabel('TTC')).toHaveValue('96,00');
	await vat.fill('15');
	await expect(dialog.getByRole('alert')).toContainText('96,00');
	const save = dialog.getByRole('button', { name: 'Enregistrer' });
	await save.click();
	await expect(dialog).toBeVisible();
	await vat.fill('');
	await dialog.getByRole('button', { name: /Utiliser 16,00/ }).click();
	await expect(dialog.getByLabel('TTC')).toHaveValue('96,00');
	await expect(save).toBeEnabled();
	if (testInfo.project.use.screenshot === 'on')
		await page.screenshot({ path: testInfo.outputPath('confirmed-amounts-390.png') });
	await save.click();
	await expect(page.getByText('Tous les achats sont justifiés')).toBeVisible();
	await page.getByRole('button', { name: 'Voir les achats' }).click();
	await expect(page).not.toHaveURL(/missing_evidence/);
	await expect(page.getByRole('row').filter({ hasText: 'Papier Iris' })).toBeVisible();
	const book = created(await api.GET('/api/purchases'));
	expect(book.page.records).toMatchObject([
		{ id: payment.id, payment: { gross: '96', net: '80', vat: '16' } }
	]);
});
