import { created } from './seed.js';
import { expect, test } from './services.js';

const receipt = {
	collection_date: '2026-04-04',
	customer: 'Lodge',
	origin: 'Orbit',
	activity: 'Design',
	nature: 'Plan',
	payment_method: 'Carte',
	net: '10',
	vat: '2',
	gross: '12'
};
for (const width of [1440, 390]) {
	test(`remembers different hidden columns in receipts and invoices at ${width}px`, async ({
		page,
		browser,
		baseURL,
		api
	}) => {
		await page.setViewportSize({ width, height: 900 });
		created(await api.POST('/api/receipts', { body: receipt }));
		await page.goto('/accounting');

		const vat = page.getByRole('columnheader', { name: 'TVA', exact: true });
		const activity = page.getByRole('columnheader', { name: 'Activité' });
		const gross = page.getByRole('columnheader', { name: 'TTC', exact: true });
		async function expectReceiptColumns() {
			await expect(activity).toBeVisible();
			await expect(gross).toBeVisible();
			await expect(vat).toHaveCount(0);
		}
		const hiddenInvoiceColumn = width === 390 ? 'TTC' : 'Activité';
		const visibleInvoiceColumn = width === 390 ? 'Émission' : 'Facture';
		const hiddenInvoiceHeader = page.getByRole('columnheader', {
			name: hiddenInvoiceColumn,
			exact: true
		});
		const visibleInvoiceHeader = page.getByRole('columnheader', {
			name: visibleInvoiceColumn,
			exact: true
		});
		const columns = page.getByRole('button', { name: 'Colonnes' });
		async function openInvoices() {
			if (width === 390) {
				await page.getByRole('button', { name: 'Afficher ou masquer le menu' }).click();
			}
			await page.getByRole('link', { name: 'Factures' }).click();
			if (width === 390) {
				await expect(
					page.getByRole('heading', { name: 'Factures', includeHidden: true })
				).toBeAttached();
				await page.keyboard.press('Control+b');
				await expect(page.getByRole('dialog', { name: 'Sidebar' })).toBeHidden();
			}
		}
		await expect(vat).toBeVisible();
		await expect(activity).toBeVisible();
		await expect(gross).toBeVisible();
		await columns.click();
		await page.getByRole('menuitemcheckbox', { name: 'TVA', exact: true }).click();
		await page.keyboard.press('Escape');
		await expect(vat).toHaveCount(0);

		await openInvoices();
		await expect(visibleInvoiceHeader).toBeVisible();
		await expect(hiddenInvoiceHeader).toBeVisible();
		await columns.click();
		await page.getByRole('menuitemcheckbox', { name: hiddenInvoiceColumn, exact: true }).click();
		await page.keyboard.press('Escape');
		await expect(hiddenInvoiceHeader).toHaveCount(0);
		await expect(visibleInvoiceHeader).toBeVisible();

		await page.goBack();
		await expect(page.getByRole('button', { name: 'Lodge' })).toBeVisible();
		await expectReceiptColumns();
		await page.reload();
		await expectReceiptColumns();

		await openInvoices();
		await expect(visibleInvoiceHeader).toBeVisible();
		await expect(hiddenInvoiceHeader).toHaveCount(0);
		await page.reload();
		await expect(visibleInvoiceHeader).toBeVisible();
		await expect(hiddenInvoiceHeader).toHaveCount(0);

		await page.goto('about:blank');
		await page.goto('/invoices');
		await expect(visibleInvoiceHeader).toBeVisible();
		await expect(hiddenInvoiceHeader).toHaveCount(0);
		await page.goto('/accounting');
		await expectReceiptColumns();
		await columns.click();
		await page.getByRole('menuitemcheckbox', { name: 'TVA', exact: true }).click();
		await page.keyboard.press('Escape');
		await page.reload();
		await expect(vat).toBeVisible();
		await expect(activity).toBeVisible();
		await expect(gross).toBeVisible();

		const fresh = await browser.newContext({ baseURL, viewport: { width, height: 900 } });
		try {
			const defaults = await fresh.newPage();
			await defaults.goto('/accounting');
			await expect(defaults.getByRole('columnheader', { name: 'TVA', exact: true })).toBeVisible();
			await expect(
				defaults.getByRole('columnheader', { name: 'Activité', exact: true })
			).toBeVisible();
			await expect(defaults.getByRole('columnheader', { name: 'TTC', exact: true })).toBeVisible();
			await defaults.goto('/invoices');
			await expect(
				defaults.getByRole('columnheader', { name: visibleInvoiceColumn, exact: true })
			).toBeVisible();
			await expect(
				defaults.getByRole('columnheader', { name: hiddenInvoiceColumn, exact: true })
			).toBeVisible();
		} finally {
			await fresh.close();
		}
	});
}

test('filters collections across pages and keeps the original manual entry after correction', async ({
	page,
	api
}) => {
	for (const extra of [
		{ activity: 'Studio' },
		{ collection_date: '2025-04-04' },
		{ payment_method: 'Espèces' },
		{},
		{},
		{},
		{}
	]) {
		created(await api.POST('/api/receipts', { body: { ...receipt, ...extra } }));
	}
	const lines = Array.from({ length: 24 }, (_, i) => ({
		description: 'Plan ' + (i + 1),
		net: '1',
		vat: '0'
	}));
	const invoice = created(
		await api.POST('/api/invoices', {
			body: {
				source: 'Orbit',
				reference: 'L-54',
				customer: 'Lodge',
				activity: 'Design',
				issue_date: '2026-04-01',
				due_date: '2026-04-30',
				net: '24',
				vat: '0',
				gross: '24',
				lines
			}
		})
	);
	const params = { path: { invoice_id: invoice.id } };
	created(
		await api.POST('/api/invoices/{invoice_id}/payments', {
			params,
			body: { new: { key: 'paid', receipt: { ...receipt, net: '24', vat: '0', gross: '24' } } }
		})
	);
	await page.setContent(
		'<h1>L-54</h1>' + lines.map((l) => '<p>' + l.description + '</p>').join('')
	);
	created(
		await api.POST('/api/invoices/{invoice_id}/originals', {
			params,
			body: { name: 'L-54.pdf', content: (await page.pdf()).toString('base64') }
		})
	);
	await page.goto('/accounting');
	await expect(page.getByText('8 recettes')).toBeVisible();
	await page.getByRole('button', { name: 'Colonnes' }).click();
	await page.getByRole('menuitemcheckbox', { name: 'Origine' }).click();
	await page.keyboard.press('Escape');
	await expect(page.getByRole('columnheader', { name: 'Origine' })).toHaveCount(0);
	await page.getByRole('button', { name: 'Ajouter une recette' }).click();
	const dialog = page.getByRole('dialog');
	await dialog.getByLabel('Date d’encaissement').fill(receipt.collection_date);
	for (const [name, value] of Object.entries({
		Client: 'Halo',
		Origine: 'Orbit',
		Nature: 'Plan',
		Activité: 'Design',
		'Mode de paiement': 'Carte',
		HT: '10',
		TVA: '2',
		TTC: '12'
	})) {
		await dialog.getByRole('textbox', { name, exact: true }).fill(value);
	}
	const save = dialog.getByRole('button', { name: 'Enregistrer' });
	await save.click();
	await expect(page.getByText('9 recettes')).toBeVisible();
	await page.getByRole('button', { name: 'Filtres' }).click();
	for (const [name, choice] of [
		['Activité', 'Design'],
		['Mois d’encaissement', '2026-04'],
		['Mode de paiement', 'Carte']
	]) {
		await page.getByRole('combobox', { name }).click();
		await page.getByRole('option', { name: choice }).click();
	}
	await page.keyboard.press('Escape');
	await expect(page.getByText('6 recettes')).toBeVisible();
	await page.getByRole('combobox', { name: 'Lignes par page' }).click();
	await page.getByRole('option', { name: '5 par page', exact: true }).click();
	await page.getByRole('checkbox', { name: /toutes les recettes/ }).click();
	await page.getByTitle('Page suivante').click();
	await expect(page.getByRole('row').last().getByRole('checkbox')).toBeChecked();
	await page.getByTitle('Page précédente').click();
	await page.getByText('L-54').click();
	await expect(dialog.getByText('Plan 24')).toBeAttached();
	await expect(dialog.locator('iframe')).toHaveAttribute('src', /^blob:.*#view=Fit/);
	await page.keyboard.press('Escape');
	await expect(page.getByText('HT 74,00 € · TVA 10,00 € · TTC 84,00 €')).toBeVisible();
	const manual = page.getByRole('button', { name: 'Halo' });
	await manual.focus();
	await page.keyboard.press('Enter');
	await expect(dialog.getByText('Aucune facture jointe')).toBeVisible();
	await dialog.getByRole('button', { name: 'Corriger la recette' }).click();
	await dialog.getByRole('textbox', { name: 'HT', exact: true }).fill('15,50');
	await dialog.getByRole('textbox', { name: 'TTC', exact: true }).fill('17,50');
	await dialog.getByLabel('Motif de la correction').fill('Relevé');
	await save.click();
	await expect(page.getByText('HT 79,50 € · TVA 10,00 € · TTC 89,50 €')).toBeVisible();
	expect(created(await api.GET('/api/invoices')).map((i) => i.outstanding)).toEqual(['0']);
	await page.getByRole('searchbox').fill('Halo');
	await expect(page.getByText('1 recette')).toBeVisible();
	await page.setViewportSize({ width: 390, height: 844 });
	await manual.click();
	await expect(dialog.getByText(/\d{4}-\d{2}-\d{2} · Relevé/)).toBeVisible();
	await dialog.getByText(/Saisie initiale/).click();
	await expect(dialog.getByText('12,00 €')).toBeVisible();
});

test('shows and sorts by a later invoice without copying its reference into the receipt', async ({
	page,
	api
}) => {
	const entry = created(await api.POST('/api/receipts', { body: receipt }));
	created(await api.POST('/api/receipts', { body: { ...receipt, reference: 'A-1' } }));
	const invoice = created(
		await api.POST('/api/invoices', {
			body: {
				source: receipt.origin,
				reference: 'L-54',
				customer: receipt.customer,
				activity: receipt.activity,
				issue_date: '2026-04-01',
				due_date: '2026-04-30',
				net: receipt.net,
				vat: receipt.vat,
				gross: receipt.gross,
				lines: [{ description: 'Plan', net: receipt.net, vat: receipt.vat }]
			}
		})
	);
	created(
		await api.POST('/api/invoices/{invoice_id}/payments', {
			params: { path: { invoice_id: invoice.id } },
			body: { existing: { receipt_id: entry.id } }
		})
	);
	await page.goto('/accounting');
	await page.getByRole('button', { name: 'Facture', exact: true }).click();
	await expect(page.getByRole('row').last().getByText('L-54')).toBeVisible();
	await page.getByRole('searchbox').fill('l-54');
	await expect(page.getByText('1 recette')).toBeVisible();
	await expect(page.getByText('HT 10,00 € · TVA 2,00 € · TTC 12,00 €')).toBeVisible();
	await page.getByText('L-54').click();
	const dialog = page.getByRole('dialog');
	await expect(dialog.getByRole('heading', { name: /L-54/ })).toBeVisible();
	await dialog.getByRole('button', { name: 'Corriger la recette' }).click();
	await expect(dialog.getByRole('textbox', { name: 'Facture' })).toHaveValue('');
});
