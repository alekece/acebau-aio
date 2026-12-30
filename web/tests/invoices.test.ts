import {
	openManualInvoice,
	openPayment,
	originalButton,
	paymentOption,
	chooseInvoiceTerm
} from './invoice-form.js';
import { created } from './seed.js';
import { expect, test } from './services.js';

for (const viewport of [
	{ width: 1440, height: 900 },
	{ width: 390, height: 844 }
]) {
	test(`sorts collection dates and returns to the invoice list after payment at ${viewport.width}px`, async ({
		api,
		page
	}, testInfo) => {
		const issued = {
			source: 'Orbit',
			activity: 'Design',
			issue_date: '2020-03-05',
			due_date: '2020-04-04',
			net: '100',
			vat: '20',
			gross: '120',
			lines: [{ description: 'Cadre', net: '100', vat: '20' }]
		};
		const receipt = {
			activity: issued.activity,
			origin: 'Boutique',
			nature: 'Vente',
			payment_method: 'Virement',
			net: issued.net,
			vat: issued.vat,
			gross: issued.gross
		};
		for (const [reference, customer, collection_date] of [
			['F-MARS', 'Atelier Nord', '2020-03-27'],
			['F-AVRIL', 'Atelier Sud', '2020-04-02']
		]) {
			const entry = created(
				await api.POST('/api/receipts', {
					body: { ...receipt, customer, collection_date }
				})
			);
			const invoice = created(
				await api.POST('/api/invoices', {
					body: { ...issued, reference, customer }
				})
			);
			created(
				await api.POST('/api/invoices/{invoice_id}/payments', {
					params: { path: { invoice_id: invoice.id } },
					body: { existing: { receipt_id: entry.id } }
				})
			);
		}
		const unpaid = created(
			await api.POST('/api/invoices', {
				body: { ...issued, reference: 'F-RETARD', customer: 'Atelier Est' }
			})
		);
		await page.setContent(
			'<article style="width:390px;height:500px;padding:24px"><h1>Facture F-RETARD</h1><p>Document fictif · Atelier Est</p><p>Émise le 05/03/2020</p><p>Total TTC 120,00 €</p></article>'
		);
		const original = new File(
			[new Uint8Array(await page.locator('article').screenshot())],
			'facture.png'
		);
		const form = new FormData();
		form.append('file', original);
		created(
			await api.POST('/api/invoices/{invoice_id}/originals', {
				params: { path: { invoice_id: unpaid.id } },
				body: { file: original as unknown as string },
				bodySerializer: () => form
			})
		);

		async function capture(name: string) {
			if (testInfo.project.use.screenshot === 'on') {
				await page.screenshot({ path: testInfo.outputPath(name + '.png'), animations: 'disabled' });
			}
		}

		const collection = 'Encaissement';
		const heading = page.getByRole('columnheader', { name: collection });
		const march = page.getByRole('row', { name: /Atelier Nord/ });
		const overdue = page.getByRole('row', { name: /Atelier Est/ });
		const due = page.getByRole('columnheader', { name: 'Échéance' });
		await page.setViewportSize(viewport);
		await page.goto('/invoices');
		await expect(heading).toBeInViewport();
		await expect(page.locator('html')).toHaveJSProperty('scrollWidth', viewport.width);
		await expect(due).toHaveCount(0);
		await expect(page).toHaveTitle('Factures · Comptabilité · Acebau');
		if (viewport.width === 390) {
			await expect(march.getByText('F-MARS')).toBeInViewport();
			await expect(march.getByText('Encaissée')).toHaveCount(0);
		} else await expect(march.getByText('Encaissée')).toBeInViewport();
		await expect(march.getByRole('cell', { name: '27/03/2020', exact: true })).toBeInViewport();
		await expect(overdue.getByText('À relancer')).toBeInViewport();
		await expect(overdue.getByRole('cell', { name: '—', exact: true })).toHaveCount(
			viewport.width === 390 ? 1 : 2
		);
		await expect(overdue).not.toContainText('Orbit');
		await capture('01-list');

		const columns = page.getByRole('button', { name: 'Colonnes' });
		const choice = page.getByRole('menuitemcheckbox', { name: collection });
		await columns.click();
		await choice.click();
		await page.keyboard.press('Escape');
		await expect(heading).toHaveCount(0);
		await expect(overdue.getByText('À relancer')).toBeVisible();
		await page.reload();
		await expect(overdue.getByText('À relancer')).toBeVisible();
		await expect(heading).toHaveCount(0);
		await columns.click();
		await choice.click();
		await page.keyboard.press('Escape');
		await expect(heading).toBeVisible();

		const search = page.getByRole('searchbox');
		await search.fill('Atelier');
		const sort = heading.getByRole('button');
		await sort.click();
		await expect(heading).toHaveAttribute('aria-sort', 'ascending');
		const dated = page.getByRole('row').filter({ hasText: /27\/03\/2020|02\/04\/2020/ });
		await expect(dated).toHaveText([/Atelier Nord/, /Atelier Sud/]);
		await sort.press('Enter');
		await expect(dated).toHaveText([/Atelier Sud/, /Atelier Nord/]);
		await capture('02-sorted-list');
		const rowLink = overdue.getByRole('link');
		await rowLink.focus();
		await expect(rowLink).toBeFocused();
		await expect(rowLink).toHaveCSS('box-shadow', /^(?!none$).+/);
		await capture('03-row-focus');
		await page.keyboard.press('Enter');

		await expect(page.getByRole('heading', { name: 'F-RETARD', exact: true })).toBeVisible();
		await originalButton(page, 'F-RETARD').click();
		const preview = page.getByRole('img', { name: 'F-RETARD' });
		await preview.scrollIntoViewIfNeeded();
		await expect(preview).toBeInViewport();
		const width = await preview.evaluate((img) => img.clientWidth);
		await page.getByRole('button', { name: 'Agrandir' }).click();
		await expect.poll(() => preview.evaluate((img) => img.clientWidth)).toBeGreaterThan(width);
		await page.getByRole('button', { name: 'Ajuster' }).click();
		await expect(preview).toHaveJSProperty('clientWidth', width);
		await page.evaluate(() => (window.print = () => (document.title = 'printed')));
		await page.getByRole('button', { name: 'Imprimer' }).click();
		await expect(page).toHaveTitle('printed');
		await capture('04-original');

		await page.keyboard.press('Escape');
		await page.getByRole('button', { name: 'Encaisser', exact: true }).click();
		const dialog = page.getByRole('dialog');
		await dialog.getByLabel('Date d’encaissement').fill('2020-04-15');
		const submit = dialog.getByRole('button', { name: 'Encaisser', exact: true });
		await submit.scrollIntoViewIfNeeded();
		await expect(submit).toBeInViewport();
		const partial = dialog.getByRole('checkbox', { name: 'Encaissement partiel' });
		const gross = dialog.getByRole('textbox', { name: 'TTC', exact: true });
		await expect(dialog.getByRole('button', { name: 'Autres actions' })).toHaveCount(0);
		await expect(partial).not.toBeChecked();
		await expect(gross).toBeHidden();
		await capture('05-payment-action');
		await partial.press('Space');
		await expect(partial).toBeChecked();
		await expect(gross).toBeDisabled();
		await dialog.getByRole('textbox', { name: 'HT', exact: true }).fill('33,33');
		await dialog.getByRole('textbox', { name: 'TVA', exact: true }).fill('6,67');
		await expect(gross).toHaveValue('40,00');
		await expect(gross).toBeInViewport();
		await capture('05-partial');
		await partial.uncheck();
		await expect(gross).toBeHidden();
		await expect(dialog.getByLabel('Date d’encaissement')).toHaveValue('2020-04-15');
		await submit.click();
		await expect(page.getByRole('row', { name: /15\/04\/2020.*Virement/ })).toBeVisible();

		await page.goBack();
		await expect(search).toHaveValue('Atelier');
		await expect(heading).toHaveAttribute('aria-sort', 'descending');
		await expect(overdue.getByRole('cell', { name: '15/04/2020', exact: true })).toBeInViewport();
		await expect(page).toHaveTitle('Factures · Comptabilité · Acebau');
		if (viewport.width === 390) await expect(overdue.getByText('F-RETARD')).toBeInViewport();
		else await expect(overdue.getByText('Encaissée')).toBeInViewport();
		await capture('06-paid-after-back');
		const book = created(await api.GET('/api/receipts'));
		expect(book.page.records).toEqual(
			expect.arrayContaining([
				expect.objectContaining({ customer: 'Atelier Nord', collection_date: '2020-03-27' }),
				expect.objectContaining({
					customer: 'Atelier Est',
					collection_date: '2020-04-15',
					gross: '120'
				})
			])
		);
		await march.getByRole('link').click();
		await expect(page.getByRole('row', { name: /27\/03\/2020.*Virement/ })).toBeVisible();
	});
}

test('shows issued amounts and payment cues at both widths and preserves the filtered page after payment', async ({
	api,
	page
}, testInfo) => {
	const examples = [
		{
			customer: 'Galerie Orme',
			date: '2026-12-19',
			net: '480',
			vat: '96',
			gross: '576',
			state: 'À encaisser'
		},
		{
			customer: 'Camille Martin',
			date: '2026-12-18',
			net: '152',
			vat: '30.40',
			gross: '182.40',
			state: 'Encaissée'
		},
		{
			customer: 'Studio Noro',
			date: '2026-12-15',
			net: '1800',
			vat: '360',
			gross: '2160',
			state: 'À encaisser'
		},
		{
			customer: 'Studio Brume',
			date: '2026-12-09',
			net: '320',
			vat: '0',
			gross: '320',
			state: 'Encaissée'
		},
		{
			customer: 'Atelier Lune',
			date: '2026-12-06',
			net: '200',
			vat: '40',
			gross: '240',
			state: 'Partiellement encaissée'
		},
		{
			customer: 'Maison Alba',
			date: '2026-12-01',
			net: '400',
			vat: '80',
			gross: '480',
			state: 'Soldée avec avoir'
		},
		{
			customer: 'Maison Céleste',
			date: '2020-11-28',
			net: '360',
			vat: '72',
			gross: '432',
			state: 'À relancer'
		},
		{
			customer: 'Atelier Azur',
			date: '2026-11-18',
			net: '200',
			vat: '80',
			gross: '280',
			state: 'Soldée avec avoir'
		}
	];
	const source = 'Orbit';
	let originalInvoiceId = 0;
	for (const [index, example] of examples.entries()) {
		const { customer, date, net, vat, gross, state } = example;
		const invoice = created(
			await api.POST('/api/invoices', {
				body: {
					reference: 'F-V19-' + (index + 1),
					sales_channel: 'Shopify',
					source,
					customer,
					activity: index === 2 ? 'Services informatiques' : 'Vente de produits',
					issue_date: date,
					due_date: index === 6 ? '2020-12-12' : '2099-01-18',
					net,
					vat,
					gross,
					lines: [{ description: 'Vase Irisé', net, vat }]
				}
			})
		);
		if (index === 0) originalInvoiceId = invoice.id;
		const params = { path: { invoice_id: invoice.id } };
		const mixed = customer === 'Atelier Azur';
		if (state === 'Encaissée' || state === 'Partiellement encaissée' || mixed) {
			const partial = state !== 'Encaissée';
			created(
				await api.POST('/api/invoices/{invoice_id}/payments', {
					params,
					body: {
						new: {
							key: 'v19-payment-' + index,
							receipt: {
								customer,
								activity: invoice.issued.activity,
								collection_date: '2026-12-21',
								origin: 'Boutique',
								nature: 'Vente',
								payment_method: 'Virement',
								net: partial ? '100' : net,
								vat: partial ? '20' : vat,
								gross: partial ? '120' : gross
							}
						}
					}
				})
			);
		}
		if (state === 'Soldée avec avoir') {
			created(
				await api.POST('/api/invoices/{invoice_id}/credits', {
					params,
					body: {
						reference: 'AV-V19-' + (index + 1),
						issue_date: '2026-12-21',
						net: mixed ? '100' : net,
						vat: mixed ? '60' : vat,
						gross: mixed ? '160' : gross
					}
				})
			);
		}
	}

	await page.setContent(`<article style="box-sizing:border-box;width:460px;height:560px;padding:32px;font:16px sans-serif">
		<h1>Acebau</h1><p>Document fictif</p><hr>
		<h2>Facture F-V19-1</h2><p>Émise le 19/12/2026</p><p>Galerie Orme</p><hr>
		<p>Vase Irisé</p><p>HT 480,00 €</p><p>TVA 96,00 €</p><strong>Total TTC 576,00 €</strong>
	</article>`);
	const original = new File(
		[new Uint8Array(await page.locator('article').screenshot())],
		'facture.png'
	);
	const form = new FormData();
	form.append('file', original);
	created(
		await api.POST('/api/invoices/{invoice_id}/originals', {
			params: { path: { invoice_id: originalInvoiceId } },
			body: { file: original as unknown as string },
			bodySerializer: () => form
		})
	);

	async function capture(name: string) {
		if (testInfo.project.use.screenshot === 'on') {
			await page.screenshot({ path: testInfo.outputPath(name + '.png'), animations: 'disabled' });
		}
	}

	const headings = page.getByRole('columnheader');
	const pending = page.getByRole('row', { name: /Galerie Orme/ });
	await page.setViewportSize({ width: 1440, height: 900 });
	await page.goto('/invoices');
	await expect(headings).toHaveText([
		'Émission',
		'Facture',
		'Client',
		'Canal',
		'TTC',
		'Encaissement',
		'Statut',
		'Actions'
	]);
	await expect(headings.first()).toHaveAttribute('aria-sort', 'descending');
	for (const { customer, state } of examples) {
		await expect(
			page.getByRole('row', { name: new RegExp(customer) }).getByText(state, { exact: true })
		).toBeInViewport({ ratio: 1 });
	}
	await expect(pending.getByRole('cell')).toHaveText([
		'19/12/2026',
		'F-V19-1',
		'Galerie Orme',
		'Shopify',
		'576,00 €',
		'—',
		'À encaisser',
		''
	]);
	await expect(
		page.getByRole('row', { name: /Maison Alba/ }).getByRole('cell', { name: '—', exact: true })
	).toBeVisible();
	await capture('01-list-desktop');
	await page.getByRole('button', { name: 'Colonnes' }).click();
	await expect(page.getByRole('menuitemcheckbox', { name: 'HT', exact: true })).toBeVisible();
	await expect(
		page.getByRole('menuitemcheckbox', { name: /Source|Reste à encaisser TTC/ })
	).toHaveCount(0);
	await page.keyboard.press('Escape');
	await pending.getByRole('cell', { name: 'Galerie Orme' }).click();
	await expect(originalButton(page, 'F-V19-1')).toBeVisible();
	await expect(page.getByText('Reste à encaisser')).toBeVisible();
	await expect(page.getByRole('combobox', { name: 'Canal de vente' })).toHaveText('Shopify');
	await capture('02-awaiting-payment-desktop');
	await page.getByRole('link', { name: 'Factures' }).last().click();

	await page.setViewportSize({ width: 390, height: 844 });
	await expect(headings).toHaveText(['Émission', 'TTC', 'Encaissement']);
	await expect(page.locator('html')).toHaveJSProperty('scrollWidth', 390);
	await expect(pending.getByText('19/12/2026')).toBeInViewport();
	await expect(pending.getByText('576,00 €')).toBeInViewport();
	for (const { customer, state } of examples) {
		const badge = page
			.getByRole('row', { name: new RegExp(customer) })
			.getByText(state, { exact: true });
		if (state === 'Encaissée') {
			await expect(badge).toHaveCount(0);
			await expect(page.getByRole('row', { name: new RegExp(customer) })).toContainText(
				'21/12/2026'
			);
			continue;
		}
		await badge.scrollIntoViewIfNeeded();
		await expect(badge).toBeInViewport();
	}
	await pending.scrollIntoViewIfNeeded();
	await capture('03-list-narrow');
	const search = page.getByRole('searchbox');
	await search.fill('f-v19');
	const filters = page.getByRole('button', { name: 'Filtres' });
	await filters.click();
	await page.getByRole('combobox', { name: 'Canal de vente' }).click();
	await page.getByRole('option', { name: 'Shopify' }).click();
	await page.keyboard.press('Escape');
	const grossHeading = page.getByRole('columnheader', { name: 'TTC' });
	await grossHeading.getByRole('button').click();
	await expect(grossHeading).toHaveAttribute('aria-sort', 'ascending');
	await page.getByRole('combobox', { name: 'Lignes par page' }).click();
	await page.getByRole('option', { name: '5 par page', exact: true }).click();
	await page.getByTitle('Page suivante').click();
	await expect(page.getByTitle('Page suivante')).toBeDisabled();
	const reference = pending.getByRole('link', { name: /Galerie Orme.*F-V19-1/ });
	await reference.focus();
	await page.keyboard.press('Tab');
	await page.keyboard.press('Shift+Tab');
	await expect(reference).toBeFocused();
	await expect(reference).toHaveCSS('box-shadow', /^(?!none$).+/);
	await capture('04-keyboard-focus-narrow');
	await page.keyboard.press('Enter');
	await originalButton(page, 'F-V19-1').click();
	const preview = page.getByRole('img', { name: 'F-V19-1' });
	await expect(preview).toBeVisible();
	await capture('05-awaiting-payment-narrow');
	await preview.scrollIntoViewIfNeeded();
	await expect(preview).toBeInViewport();
	await capture('05-original-narrow');
	await page.keyboard.press('Escape');
	await page.getByRole('button', { name: 'Encaisser', exact: true }).click();
	await page.getByLabel('Date d’encaissement').fill('2026-12-21');
	await page.getByRole('dialog').getByRole('button', { name: 'Encaisser', exact: true }).click();
	await expect(page.getByText('Encaissée', { exact: true })).toBeVisible();
	await expect(page.getByRole('row', { name: /21\/12\/2026.*Virement/ })).toBeVisible();
	await page.goBack();
	await expect(search).toHaveValue('f-v19');
	await expect(grossHeading).toHaveAttribute('aria-sort', 'ascending');
	await expect(page.getByTitle('Page suivante')).toBeDisabled();
	await expect(page.getByTitle('Page précédente')).toBeEnabled();
	await expect(pending.getByText('21/12/2026', { exact: true })).toBeVisible();
	await expect(pending.getByText('576,00 €')).toBeVisible();
	await expect(filters.getByText('1', { exact: true })).toBeVisible();
	await capture('06-paid-after-back-narrow');
	await page.getByRole('button', { name: 'Colonnes' }).click();
	await page.getByRole('menuitemcheckbox', { name: 'Statut' }).click();
	await page.reload();
	await expect(pending.getByRole('link')).toBeVisible();
	await expect(pending.getByText('Encaissée', { exact: true })).toHaveCount(0);
	await expect(pending.getByText('576,00 €')).toBeInViewport();
});

test('records an overdue invoice and collects it in two payments despite a lost response', async ({
	page,
	api
}) => {
	// One recorded journey covers both document previews, two payments and a lost response.
	test.setTimeout(60_000);
	await page.setContent('<h1>Facture F-120</h1>');
	const proof = { name: 'facture.pdf', mimeType: 'application/pdf', buffer: await page.pdf() };
	await page.goto('/accounting');
	await page.getByRole('tab', { name: 'Factures' }).click();
	const dialog = await openManualInvoice(page);
	await chooseInvoiceTerm(page, 'Client', 'Atelier');
	await dialog.getByLabel('N° de facture').fill('F-120');
	await chooseInvoiceTerm(page, 'Activité', 'Design');
	await dialog.getByLabel('Date d’émission').fill('2020-03-03');
	await dialog.getByRole('textbox', { name: 'HT', exact: true }).first().fill('100,00');
	await dialog.getByRole('textbox', { name: 'TVA', exact: true }).first().fill('20');
	await expect(dialog.getByLabel('TTC')).toHaveValue('120,00');
	await expect(dialog.getByLabel('TTC')).toBeDisabled();
	await expect(dialog.getByLabel('Désignation')).toHaveCount(0);
	for (const [name, net, vat] of [
		['Cadre', '70', '14'],
		['Socle', '30', '6']
	]) {
		await dialog.getByRole('button', { name: 'Ajouter une ligne' }).click();
		await dialog.getByLabel('Désignation').first().fill(name);
		await dialog.getByRole('textbox', { name: 'HT', exact: true }).nth(1).fill(net);
		await dialog.getByRole('textbox', { name: 'TVA', exact: true }).nth(1).fill(vat);
	}
	const save = dialog.getByRole('button', { name: 'Ajouter la facture' });
	await save.click();
	await page.getByRole('link', { name: 'F-120' }).click();
	await page.getByLabel('Échéance').fill('2020-03-31');
	await expect(page.getByText('À relancer')).toBeVisible();
	await expect(page.getByText('Aucun encaissement enregistré')).toBeVisible();
	const upload = page.locator('input[type=file]');
	await upload.setInputFiles({ ...proof, buffer: Buffer.from('bad') });
	await expect(page.getByRole('alert')).toBeVisible();
	await upload.setInputFiles(proof);
	await originalButton(page, 'F-120').click();
	const frame = page.locator('iframe');
	await expect(frame).toHaveAttribute('src', /^blob:.*#view=Fit/);
	const width = await frame.evaluate((el) => el.clientWidth);
	await page.getByRole('button', { name: 'Agrandir' }).click();
	expect(await frame.evaluate((el) => el.clientWidth)).toBeGreaterThan(width);
	await page.getByRole('button', { name: 'Ajuster' }).click();
	await expect(frame).toHaveJSProperty('clientWidth', width);
	const print = page.getByRole('button', { name: 'Imprimer' });
	await frame.evaluate((el: HTMLIFrameElement) => {
		el.contentWindow!.print = () => (el.dataset.printed = 'yes');
	});
	await print.click();
	await expect(frame).toHaveAttribute('data-printed', 'yes');
	const [invoice] = created(await api.GET('/api/invoices'));
	expect(invoice.outstanding).toBe('120');
	expect(created(await api.GET('/api/receipts')).page.total).toBe(0);
	await page.keyboard.press('Escape');
	const submit = page.getByRole('dialog').getByRole('button', { name: 'Encaisser', exact: true });
	async function payment(date: string, net: string, vat: string) {
		const collect = await openPayment(page);
		await paymentOption(page, 'partial');
		await collect.getByLabel('Date d’encaissement').fill(date);
		await chooseInvoiceTerm(page, 'Mode de paiement', 'Carte bancaire');
		await collect.getByRole('textbox', { name: 'HT', exact: true }).fill(net);
		await collect.getByRole('textbox', { name: 'TVA', exact: true }).fill(vat);
		await submit.click();
	}
	await page.route(
		'**/payments',
		async (route) => {
			const result = await route.fetch();
			expect(result.ok()).toBe(true);
			await route.abort();
		},
		{ times: 1 }
	);
	await payment('2020-04-04', '33,33', '6,67');
	await expect(page.getByRole('alert')).toBeVisible();
	await expect(page.getByText(/Vérifiez les encaissements/)).toBeVisible();
	await page.reload();
	const first = page.getByRole('row', { name: /04\/04\/2020.*Carte bancaire/ });
	await expect(first).toBeVisible();
	await payment('2020-04-04', '33,33', '6,67');
	await expect(submit).toHaveCount(0);
	await expect(page.getByText('80,00 €')).toBeVisible();
	await expect(first).toHaveCount(1);
	await page.reload();
	await payment('2020-04-12', '67,67', '13,33');
	await expect(page.getByRole('alert')).toContainText('invalide');
	await expect(page.getByText(/Vérifiez les encaissements/)).toHaveCount(0);
	await page.getByRole('dialog').getByRole('textbox', { name: 'HT', exact: true }).fill('66,67');
	await submit.click();
	await expect(page.getByText('Encaissée', { exact: true })).toBeVisible();
	await expect(page.getByText('0,00 €', { exact: true })).toBeVisible();
	await expect(submit).toHaveCount(0);
	await page.getByRole('link', { name: 'Factures' }).last().click();
	await expect(
		page
			.getByRole('row', { name: /F-120/ })
			.getByRole('cell', { name: '04/04/2020, 12/04/2020', exact: true })
	).toBeVisible();
	await openManualInvoice(page);
	await dialog.getByLabel('N° de facture').fill('F-120');
	await expect(dialog.getByRole('alert')).toContainText('existe déjà');
	await expect(save).toBeDisabled();
	await page.keyboard.press('Escape');
	await page.getByRole('link', { name: /F-120/ }).click();
	await expect(page.getByRole('row', { name: /12\/04\/2020.*Carte bancaire/ })).toBeVisible();
	await originalButton(page, 'F-120').click();
	await expect(frame).toHaveAttribute('src', /^blob:.*#view=Fit/);
	expect(created(await api.GET('/api/invoices'))).toMatchObject([
		{ issued: invoice.issued, original_ids: invoice.original_ids, outstanding: '0' }
	]);
	const book = created(await api.GET('/api/receipts'));
	expect(book.page.records).toMatchObject([
		{ reference: 'F-120', collection_date: '2020-04-12', gross: '80', vat_date: null },
		{ reference: 'F-120', collection_date: '2020-04-04', gross: '40', vat_date: null }
	]);
	expect(book.totals.gross).toBe('120');
	const image = await page.evaluate(() => {
		const canvas = document.createElement('canvas');
		canvas.getContext('2d')!.fillText('F-120', 20, 30);
		return canvas.toDataURL().split(',')[1];
	});
	await page.keyboard.press('Escape');
	await page.locator('input[type=file]').setInputFiles({
		name: 'original.png',
		mimeType: 'image/png',
		buffer: Buffer.from(image, 'base64')
	});
	await expect(page.getByText('original.png')).toBeVisible();
	await originalButton(page, 'F-120').click();
	await expect(page.getByRole('img', { name: 'F-120' })).toBeVisible();
	await page.evaluate(() => (window.print = () => (document.title = 'printed')));
	await print.click();
	await expect(page).toHaveTitle('printed');
	const [replaced] = created(await api.GET('/api/invoices'));
	expect(replaced.original_ids).toHaveLength(2);
	expect(replaced.original_ids[1]).toBe(invoice.original_ids[0]);
	const original = await page.request.get('/api/files/' + invoice.original_ids[0] + '/content');
	expect(await original.body()).toEqual(proof.buffer);
	await page.emulateMedia({ media: 'print' });
	await expect(page.getByText('Encaissée', { exact: true })).toBeHidden();
	await expect(page.getByRole('img', { name: 'F-120' })).toBeVisible();
});

test('filters overdue invoices, pages through them and returns to the same selection', async ({
	api,
	page
}) => {
	for (let i = 0; i < 7; i++) {
		created(
			await api.POST('/api/invoices', {
				body: {
					source: 'Orbit',
					reference: 'F-' + i,
					customer: 'Atelier ' + i,
					activity: 'Design',
					issue_date: '2020-03-03',
					due_date: i === 6 ? '2099-03-31' : '2020-03-31',
					lines: [{ description: 'Cadre', net: '100', vat: '20' }],
					net: '100',
					vat: '20',
					gross: '120'
				}
			})
		);
	}
	await page.goto('/invoices');
	await page.getByRole('searchbox').fill('atelier');
	await page.getByRole('button', { name: 'Filtres' }).click();
	await page.getByRole('combobox', { name: 'Statut' }).click();
	await page.getByRole('option', { name: 'À relancer' }).click();
	await page.keyboard.press('Escape');
	await expect(page.getByText('6 factures')).toBeVisible();
	await page.getByRole('combobox', { name: 'Lignes par page' }).click();
	await page.getByRole('option', { name: '5 par page', exact: true }).click();
	await page.getByTitle('Page suivante').click();
	await page.setViewportSize({ width: 390, height: 844 });
	const reference = page.getByRole('link', { name: 'Atelier 5 F-5', exact: true });
	await reference.press('Enter');
	await expect(page).toHaveURL(/\/invoices\/\d+$/);
	await expect(page.getByText('Atelier 5')).toBeVisible();
	await expect(page.locator('html')).toHaveJSProperty('scrollWidth', 390);
	await page.getByRole('link', { name: 'Factures' }).click();
	await expect(reference).toBeVisible();
	await expect(page.getByRole('searchbox')).toHaveValue('atelier');
	await expect(page.locator('html')).toHaveJSProperty('scrollWidth', 390);
});

test('restores valid column preferences without reviving an old invoice selection', async ({
	page,
	context,
	api
}) => {
	created(
		await api.POST('/api/invoices', {
			body: {
				source: 'Orbit',
				reference: 'F-25',
				customer: 'Juniper',
				activity: 'Design',
				issue_date: '2026-03-03',
				due_date: '2026-03-31',
				lines: [{ description: 'Cadre', net: '10', vat: '2' }],
				net: '10',
				vat: '2',
				gross: '12'
			}
		})
	);
	await page.goto('/invoices');
	await page.evaluate(() => {
		localStorage.setItem(
			'acebau.columns.invoices',
			'["due_date","reference","source","outstanding","retired",null]'
		);
	});
	await page.reload();

	const reference = page.getByRole('link', { name: /F-25/ });
	const dueDate = page.getByRole('columnheader', { name: 'Échéance' });
	await expect(reference).toBeVisible();
	await expect(page.getByRole('columnheader', { name: 'Activité' })).toBeVisible();
	await expect(dueDate).toHaveCount(0);
	const search = page.getByRole('searchbox');
	await search.fill('no matching customer');
	await expect(page.getByRole('cell')).toHaveAttribute(
		'colspan',
		String(await page.getByRole('columnheader').count())
	);
	await search.fill('juniper');
	await reference.click();
	await expect(page).toHaveURL(/\/invoices\/\d+$/);

	const anotherTab = await context.newPage();
	await anotherTab.goto('/invoices');
	await anotherTab.getByRole('button', { name: 'Colonnes' }).click();
	await anotherTab.getByRole('menuitemcheckbox', { name: 'Échéance' }).click();
	await anotherTab.keyboard.press('Escape');
	await expect(anotherTab.getByRole('columnheader', { name: 'Échéance' })).toBeVisible();
	await anotherTab.close();

	await page.goBack();
	await expect(reference).toBeVisible();
	await expect(page.getByRole('searchbox')).toHaveValue('juniper');
	await expect(dueDate).toBeVisible();
	await page.reload();
	await expect(dueDate).toBeVisible();
});

test('allows column choices with unreadable browser storage', async ({ page }) => {
	await page.addInitScript(() => {
		const methods = Object.getOwnPropertyDescriptors(Storage.prototype);
		Storage.prototype.getItem = function (key) {
			if (key === 'acebau.columns.invoices') throw new DOMException('Denied', 'SecurityError');
			return methods.getItem.value!.call(this, key);
		};
		Storage.prototype.setItem = function (key, value) {
			if (key === 'acebau.columns.invoices') throw new DOMException('Denied', 'SecurityError');
			methods.setItem.value!.call(this, key, value);
		};
	});
	await page.goto('/invoices');
	const dueDate = page.getByRole('columnheader', { name: 'Échéance' });
	await expect(dueDate).toHaveCount(0);
	await page.getByRole('button', { name: 'Colonnes' }).click();
	await page.getByRole('menuitemcheckbox', { name: 'Échéance' }).click();
	await page.keyboard.press('Escape');
	await expect(dueDate).toBeVisible();
	await page.reload();
	await expect(dueDate).toHaveCount(0);
});

test('links two earlier receipts without changing the book or reusing allocated payments', async ({
	page,
	api
}) => {
	const receipt = {
		customer: 'Atelier Nord',
		activity: 'Design',
		collection_date: '2020-04-04',
		origin: 'Boutique',
		nature: 'Vente',
		payment_method: 'Carte',
		net: '10',
		vat: '2',
		gross: '12'
	};
	const first = created(await api.POST('/api/receipts', { body: receipt }));
	const second = created(
		await api.POST('/api/receipts', { body: { ...receipt, payment_method: 'Virement' } })
	);
	for (const extra of [{ activity: 'Studio' }, { customer: 'Atelier bis' }, { reference: 'F-1' }]) {
		created(await api.POST('/api/receipts', { body: { ...receipt, ...extra } }));
	}
	const oversized = created(
		await api.POST('/api/receipts', {
			body: { ...receipt, reference: 'F-2', net: '20', vat: '4', gross: '24' }
		})
	);
	const book = created(await api.GET('/api/receipts'));
	const issued = {
		source: 'Orbit',
		reference: 'F-2',
		customer: 'Atelier Nord',
		activity: 'Design',
		issue_date: '2020-03-03',
		due_date: '2099-03-31',
		net: '20',
		vat: '4',
		gross: '24',
		lines: [{ description: 'Cadre', net: '20', vat: '4' }]
	};
	const invoice = created(await api.POST('/api/invoices', { body: issued }));
	await page.goto('/invoices');
	await page.getByRole('link', { name: /F-2/ }).click();
	const existing = async () => {
		await openPayment(page);
		await paymentOption(page, 'link');
	};
	const links = page.getByRole('button', { name: /^Associer .*#/ });
	await openPayment(page);
	await page.getByLabel('Date d’encaissement').fill('2020-04-04');
	await paymentOption(page, 'link');
	await expect(links).toHaveCount(3);
	await expect(links.first()).toBeDisabled();
	await page.getByRole('dialog').getByRole('button', { name: 'Annuler' }).click();
	await expect(page.getByLabel('Date d’encaissement')).toHaveValue('2020-04-04');
	await paymentOption(page, 'link');
	await page.getByRole('checkbox', { name: /Abandonner/ }).check();
	await expect(page.getByText('04/04/2020 · 12,00 €')).toHaveCount(2);
	await page.getByRole('button', { name: 'Associer Carte #' + first.id }).click();
	await expect(page.getByText('Partiellement encaissée')).toBeVisible();
	await expect(page.getByRole('row', { name: /04\/04\/2020.*Carte/ })).toBeVisible();
	await expect(page.getByText('Reste à encaisser').locator('..')).toContainText('12,00 €');
	await page.setViewportSize({ width: 390, height: 844 });
	await existing();
	await expect(links).toHaveCount(1);
	await expect(page.getByRole('button', { name: 'Associer Carte #' + oversized.id })).toHaveCount(
		0
	);
	await expect(page.locator('html')).toHaveJSProperty('scrollWidth', 390);
	await links.click();
	await expect(page.getByText('Encaissée', { exact: true })).toBeVisible();
	await expect(page.getByRole('button', { name: 'Encaisser', exact: true })).toHaveCount(0);
	await page.reload();
	await expect(page.getByRole('row', { name: /04\/04\/2020.*Virement/ })).toBeVisible();
	expect(created(await api.GET('/api/invoices'))).toMatchObject([
		{ id: invoice.id, receipt_ids: [first.id, second.id], outstanding: '0' }
	]);
	created(await api.POST('/api/invoices', { body: { ...issued, reference: 'F-3' } }));
	await page.goto('/invoices');
	await page.getByRole('link', { name: /F-3/ }).click();
	const eligible = page.waitForResponse((response) =>
		response.url().endsWith('/receipts/eligible')
	);
	const dialog = await openPayment(page);
	expect(await (await eligible).json()).toEqual([]);
	await expect(
		dialog.getByRole('button', { name: 'Associer un encaissement existant' })
	).toHaveCount(0);
	await expect(dialog.getByRole('checkbox', { name: 'Encaissement partiel' })).toBeVisible();
	expect(created(await api.GET('/api/receipts'))).toEqual(book);
});

test('keeps a draft when a correction makes an open choice exceed the invoice balance', async ({
	api,
	page
}) => {
	const receipt = {
		customer: 'Atelier',
		activity: 'Design',
		collection_date: '2020-04-04',
		origin: 'Boutique',
		nature: 'Vente',
		payment_method: 'Carte',
		net: '100',
		vat: '20',
		gross: '120'
	};
	const oversized = created(await api.POST('/api/receipts', { body: receipt }));
	const valid = created(
		await api.POST('/api/receipts', {
			body: { ...receipt, payment_method: 'Virement' }
		})
	);
	const invoice = created(
		await api.POST('/api/invoices', {
			body: {
				source: 'Orbit',
				reference: 'F-4',
				customer: 'Atelier',
				activity: 'Design',
				issue_date: '2020-03-03',
				due_date: '2020-03-31',
				net: '100',
				vat: '20',
				gross: '120',
				lines: [{ description: 'Cadre', net: '100', vat: '20' }]
			}
		})
	);
	await page.goto('/invoices');
	await page.getByRole('link', { name: /F-4/ }).click();
	await openPayment(page);
	await page.getByLabel('Date d’encaissement').fill('2020-04-04');
	await paymentOption(page, 'link');
	await page.getByRole('checkbox', { name: /Abandonner/ }).check();
	created(
		await api.POST('/api/receipts/{receipt_id}/corrections', {
			params: { path: { receipt_id: oversized.id } },
			body: {
				reason: 'Montant corrigé',
				receipt: { ...receipt, net: '125', vat: '25', gross: '150' }
			}
		})
	);
	const book = created(await api.GET('/api/receipts'));
	await page.getByRole('button', { name: 'Associer Carte #' + oversized.id }).click();
	await expect(page.getByRole('alert')).toContainText('invalide');
	await page.getByRole('dialog').getByRole('button', { name: 'Annuler' }).click();
	await expect(page.getByLabel('Date d’encaissement')).toHaveValue('2020-04-04');
	await paymentOption(page, 'link');
	await page.getByRole('checkbox', { name: /Abandonner/ }).check();
	expect(created(await api.GET('/api/invoices'))).toMatchObject([
		{ id: invoice.id, outstanding: '120', receipt_ids: [] }
	]);
	await page.getByRole('button', { name: 'Associer Virement #' + valid.id }).click();
	await expect(page.getByText('Encaissée', { exact: true })).toBeVisible();
	expect(created(await api.GET('/api/invoices'))).toMatchObject([
		{ id: invoice.id, outstanding: '0', receipt_ids: [valid.id] }
	]);
	expect(created(await api.GET('/api/receipts'))).toEqual(book);
});

test('collects March invoices only once in the chosen months and exports the book from accounting', async ({
	page,
	api
}, info) => {
	await page.setViewportSize({ width: 1440, height: 900 });
	await page.goto('/accounting?tab=invoices');
	async function capture(name: string) {
		if (info.project.use.screenshot === 'on')
			await page.screenshot({ path: info.outputPath(name + '.png'), animations: 'disabled' });
	}
	async function enter(reference: string, paid?: string) {
		const entry = await openManualInvoice(page);
		await chooseInvoiceTerm(page, 'Client', 'Maison Orme');
		await entry.getByLabel('N° de facture').fill(reference);
		await chooseInvoiceTerm(page, 'Activité', 'Création');
		await entry.getByLabel('Date d’émission').fill('2020-03-12');
		if (paid) await entry.getByLabel('Date d’encaissement').fill(paid);
		await entry.getByRole('textbox', { name: 'HT', exact: true }).fill('100');
		await entry.getByRole('textbox', { name: 'TVA', exact: true }).fill('20');
		await expect(entry.getByLabel('TTC')).toHaveValue('120,00');
		await capture(reference + '-entry');
		await entry.getByRole('button', { name: 'Ajouter la facture' }).click();
		await expect(entry).toHaveCount(0);
	}
	await enter('MO-100');
	expect(created(await api.GET('/api/receipts')).page.total).toBe(0);
	await page.getByRole('button', { name: 'Encaisser MO-100' }).click();
	const dialog = page.getByRole('dialog', { name: 'Encaisser la facture' });
	await dialog.getByLabel('Date d’encaissement').fill('2020-04-04');
	await capture('payment');
	await dialog.getByRole('button', { name: 'Encaisser', exact: true }).click();
	await expect(page.getByRole('row', { name: /MO-100/ })).toContainText('Encaissée');
	await enter('MO-101', '2020-03-19');
	expect(
		created(await api.GET('/api/receipts', { params: { query: { months: '3' } } })).page.records
	).toMatchObject([{ reference: 'MO-101', gross: '120' }]);
	const april = created(await api.GET('/api/receipts', { params: { query: { months: '4' } } }));
	expect(april.page.records).toMatchObject([{ reference: 'MO-100', gross: '120', vat_date: null }]);
	// A confirmed VAT date can initially coincide with the collection date.
	const [{ id, ...receipt }] = april.page.records;
	created(
		await api.POST('/api/receipts/{receipt_id}/corrections', {
			params: { path: { receipt_id: id } },
			body: { reason: 'Date confirmée', receipt: { ...receipt, vat_date: receipt.collection_date } }
		})
	);
	await capture('invoices');
	await page.getByRole('link', { name: 'MO-100' }).click();
	await expect(page.getByRole('row', { name: /04\/04\/2020.*Virement/ })).toBeVisible();
	await page.getByLabel('N° de facture').fill('MO-102');
	await expect(page.getByRole('heading', { name: 'MO-102' })).toBeVisible();
	await capture('corrected');
	await page.getByRole('button', { name: /Modifier l’encaissement/ }).click();
	const edit = page.getByRole('dialog', { name: 'Modifier l’encaissement' });
	await expect(edit.getByRole('button', { name: 'Fermer' })).toBeVisible();
	await expect(edit.getByRole('button', { name: /Annuler/ })).toHaveCount(0);
	await edit.getByRole('button', { name: 'Autres actions' }).click();
	await page.getByRole('menuitem', { name: 'Annuler l’encaissement' }).click();
	await page
		.getByRole('dialog', { name: 'Annuler l’encaissement' })
		.getByRole('button', { name: 'Annuler', exact: true })
		.click();
	await edit.getByLabel('Date d’encaissement').fill('2020-04-06');
	await edit.getByRole('button', { name: 'Enregistrer' }).click();
	await expect(page.getByRole('row', { name: /06\/04\/2020.*Virement/ })).toBeVisible();
	await page.getByRole('link', { name: 'Factures', exact: true }).click();
	await expect(page.getByRole('tab', { name: 'Factures' })).toHaveAttribute(
		'aria-selected',
		'true'
	);
	await page.getByRole('button', { name: 'Autres actions' }).click();
	await page.getByRole('menuitem', { name: 'Exporter le livre des recettes' }).click();
	const book = page.getByRole('dialog', { name: 'Exporter le livre des recettes' });
	await book.getByRole('combobox', { name: 'Année' }).click();
	await page.getByRole('option', { name: '2020' }).click();
	await book.getByRole('button', { name: 'Mois' }).click();
	await page.getByRole('menuitemcheckbox', { name: /avril/i }).click();
	await page.getByRole('menuitemcheckbox', { name: /juin/i }).click();
	await capture('months');
	await page.keyboard.press('Escape');
	await expect(book.getByRole('status')).toContainText('1 encaissement');
	const [download, response] = await Promise.all([
		page.waitForEvent('download'),
		page.waitForResponse((r) => r.url().includes('/api/receipts/export')),
		book.getByRole('button', { name: 'Exporter en Excel' }).click()
	]);
	expect(download.suggestedFilename()).toBe('livre-des-recettes.xlsx');
	expect(response.headers()['content-type']).toContain('spreadsheetml');
	const query = new URL(response.url()).searchParams;
	expect(query.get('months')).toBe('4,6');
	expect(query.get('from')).toBe('2020-01-01');
	expect(query.get('to')).toBe('2020-12-31');
	const result = created(await api.GET('/api/receipts'));
	expect(result.page.records).toMatchObject([
		{ reference: 'MO-102', collection_date: '2020-04-06', vat_date: '2020-04-04' },
		{ reference: 'MO-101' }
	]);
	await page.getByRole('button', { name: 'Supprimer la facture MO-101' }).click();
	await page.getByRole('dialog').getByRole('button', { name: 'Supprimer', exact: true }).click();
	await expect(page.getByRole('row', { name: /MO-101/ })).toHaveCount(0);
	expect(created(await api.GET('/api/receipts')).page.records).toMatchObject([
		{ reference: 'MO-102' }
	]);
});

test('exports all customers within the collection period from an old invoice link', async ({
	page,
	api
}) => {
	for (const [customer, collection_date] of [
		['Atelier Lune', '2026-11-02'],
		['Atelier Rubis', '2026-10-25']
	]) {
		created(
			await api.POST('/api/invoices', {
				body: {
					reference: customer,
					source: 'Orbit',
					customer,
					activity: 'Design',
					issue_date: '2026-10-01',
					net: '100',
					vat: '20',
					gross: '120',
					lines: [],
					collection: { collection_date, payment_method: 'Virement' }
				}
			})
		);
	}
	await page.goto('/invoices?period=2026-10&collected=2026-11');
	await expect(page.getByRole('tab', { name: 'Factures' })).toHaveAttribute(
		'aria-selected',
		'true'
	);
	await expect(page.locator('tbody tr')).toHaveCount(1);
	await expect(page.locator('tbody tr')).toContainText('Atelier Lune');
	await page.getByRole('button', { name: 'Autres actions' }).click();
	await page.getByRole('menuitem', { name: 'Exporter le livre des recettes' }).click();
	const book = page.getByRole('dialog');
	await expect(book.getByRole('combobox', { name: 'Année' })).toHaveText('2026');
	await expect(book.getByRole('button', { name: 'Mois' })).toHaveText(/novembre/i);
	await expect(book.getByRole('status')).toContainText('1 encaissement');
	const [request] = await Promise.all([
		page.waitForRequest((r) => r.url().includes('/api/receipts/export')),
		book.getByRole('button', { name: 'Exporter en Excel' }).click()
	]);
	const query = new URL(request.url()).searchParams;
	expect(query.get('months')).toBe('11');
	expect(query.get('from')).toBe('2026-01-01');
});
