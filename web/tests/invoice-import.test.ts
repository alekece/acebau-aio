import { openPayment, originalButton, paymentOption, chooseInvoiceTerm } from './invoice-form.js';
import { indy, shopify, ankorstore } from './invoice-pdf.js';
import { created } from './seed.js';
import { test, expect } from './services.js';

for (const viewport of [
	{ width: 1440, height: 900 },
	{ width: 390, height: 844 }
]) {
	test(
		'reviews a batch before importing and collecting an invoice at ' + viewport.width + 'px',
		async ({ page, api }, info) => {
			async function capture(name: string) {
				if (info.project.use.screenshot === 'on')
					await page.screenshot({ path: info.outputPath(name + '.png'), animations: 'disabled' });
			}
			const product = created(
				await api.POST('/api/products', {
					body: { category: { name: 'Lampe' }, collection: { name: 'Galet' } }
				})
			);
			await page.setViewportSize(viewport);
			await page.setContent('<article><h1>Facture S-42</h1><p>Atelier Lune · 24 €</p></article>');
			const scan = {
				name: 'scan.png',
				mimeType: 'image/png',
				buffer: await page.locator('article').screenshot()
			};
			await page.goto('/invoices');
			const trigger = page.getByRole('button', { name: 'Importer une facture' });
			const dialog = page.getByRole('dialog', { name: 'Vérifier la facture' });
			const input = page.getByLabel('Glisser des fichiers ou parcourir');
			const [picker] = await Promise.all([
				page.waitForEvent('filechooser'),
				trigger.press('Enter')
			]);
			await picker.setFiles([indy, scan]);
			await expect(dialog.getByText(/^Indy ·/)).toBeVisible();
			await capture('01-picker');
			await dialog.getByRole('button', { name: 'Annuler' }).click();
			await expect(dialog).toHaveCount(0);
			expect(created(await api.GET('/api/files'))).toHaveLength(0);
			expect(created(await api.GET('/api/invoices'))).toHaveLength(0);
			await expect(trigger).toBeFocused();
			await input.setInputFiles([indy, shopify, ankorstore, scan, { ...indy, name: 'copie.pdf' }]);
			await expect(dialog.getByText(/^Indy ·/)).toBeVisible();
			await expect(dialog.getByRole('link', { name: /Produit suggéré/ })).toHaveAttribute(
				'href',
				'/products/' + product.id
			);
			const reference = dialog.getByLabel('N° de facture');
			const lines = dialog.getByRole('region', { name: 'Lignes de facture' });
			const net = lines.getByRole('textbox', { name: 'HT', exact: true });
			const vat = lines.getByRole('textbox', { name: 'TVA', exact: true });
			const confirm = dialog.getByRole('button', { name: 'Confirmer l’import' });
			const skip = dialog.getByRole('button', { name: 'Passer' });
			await expect(reference).toHaveValue('F-202005-42');
			await expect(dialog.getByLabel('Échéance')).toHaveValue('2020-05-31');
			await expect(net).toHaveValue('37.04');
			await expect(vat).toHaveValue('');
			await expect(confirm).toBeInViewport();
			await capture('02-indy');
			await expect(dialog.getByText('Remise sur la facture · -2.04 € HT')).toBeVisible();
			await dialog.getByRole('button', { name: '1 ligne à vérifier' }).click();
			await expect(vat).toBeFocused();
			await expect(vat).toBeInViewport();
			async function complete() {
				await chooseInvoiceTerm(page, 'Activité', 'Vente de produits');
				await net.fill('35');
				await vat.fill('7');
				await confirm.click();
			}
			await complete();
			await expect(dialog.getByRole('combobox', { name: 'Canal de vente' })).toHaveText('Shopify');
			await expect(dialog.getByRole('alert')).toContainText('ne concordent pas');
			await expect(dialog.getByLabel('Échéance')).toHaveCount(0);
			await expect(dialog.getByText('Shopify · 27.61 €')).toBeVisible();
			await expect(net.last()).toHaveValue('3.00');
			await capture('03-shopify');
			await skip.click();
			await expect(dialog.getByRole('combobox', { name: 'Canal de vente' })).toHaveText(
				'Ankorstore'
			);
			await expect(reference).toHaveValue('FR2032XY-901');
			await expect(vat.last()).toHaveValue('0.60');
			await capture('04-ankorstore');
			await skip.click();
			await expect(dialog.getByText(/Document non reconnu/)).toBeVisible();
			await capture('05-scan');
			await reference.fill('S-42');
			await chooseInvoiceTerm(page, 'Client', 'Atelier Lune');
			await chooseInvoiceTerm(page, 'Activité', 'Vente de produits');
			await dialog.getByLabel('Date d’émission').fill('2020-05-08');
			await dialog.getByRole('textbox', { name: 'HT', exact: true }).fill('20');
			await dialog.getByRole('textbox', { name: 'TVA', exact: true }).fill('4');
			await expect(dialog.getByLabel('TTC')).toHaveValue('24,00');
			await confirm.click();
			await expect(dialog.getByRole('alert')).toContainText('existe déjà');
			await expect(confirm).toBeDisabled();
			await expect(dialog.getByRole('alert')).toBeInViewport();
			await capture('06-duplicate');
			await reference.fill('F-202005-99');
			await complete();
			await expect(dialog.getByRole('alert')).toContainText('déjà été importé');
			await capture('07-renamed');
			await page.keyboard.press('Escape');
			await expect(dialog).toHaveCount(0);
			const invoices = created(await api.GET('/api/invoices'));
			expect(invoices).toHaveLength(2);
			expect(created(await api.GET('/api/files'))).toHaveLength(2);
			expect(created(await api.GET('/api/receipts')).page.total).toBe(0);
			const original = invoices.find((row) => row.issued.source === 'Indy')!;
			expect(original.outstanding).toMatch(/^42(?:\.0+)?$/);
			expect(original.original_ids).toHaveLength(1);
			const search = page.getByRole('searchbox');
			await search.fill('Étoile');
			const row = page.getByRole('row', { name: /Boutique Étoile/ });
			await expect(row.getByText('À relancer')).toBeInViewport();
			await expect(row.getByRole('button', { name: 'Voir la facture F-202005-42' })).toBeVisible();
			const viewOriginal = originalButton(page, 'F-202005-42');
			await expect(viewOriginal).toHaveCount(0);
			await row.getByRole('link').focus();
			await capture('08-list');
			await page.keyboard.press('Enter');
			await viewOriginal.click();
			const frame = page.locator('iframe');
			await expect(frame).toHaveAttribute('src', /^blob:.*#view=Fit/);
			await capture('09-original');
			await page.keyboard.press('Escape');
			for (const [date, net, vat] of [
				['2020-06-02', '10', '2'],
				['2020-06-12', '25', '5']
			]) {
				const collect = await openPayment(page);
				await paymentOption(page, 'partial');
				await collect.getByLabel('Date d’encaissement').fill(date);
				await collect.getByRole('textbox', { name: 'HT', exact: true }).fill(net);
				await collect.getByRole('textbox', { name: 'TVA', exact: true }).fill(vat);
				await collect.getByRole('button', { name: 'Encaisser', exact: true }).click();
				const payment = page.getByRole('row', {
					name: new RegExp(date.split('-').reverse().join('/') + '.*Virement')
				});
				await expect(payment).toBeVisible();
				await payment.scrollIntoViewIfNeeded();
				await capture('payment-' + date);
			}
			await expect(page.getByText('Encaissée', { exact: true })).toBeVisible();
			await page.goBack();
			await expect(search).toHaveValue('Étoile');
			if (viewport.width === 390) {
				await expect(row.getByText('F-202005-42')).toBeInViewport();
				await expect(row.getByText(/12\/06\/2020/)).toBeInViewport();
			} else await expect(row.getByText('Encaissée')).toBeInViewport();
			await capture('10-back');
			expect(created(await api.GET('/api/receipts')).page.records).toMatchObject([
				{ collection_date: '2020-06-12', gross: '30' },
				{ collection_date: '2020-06-02', gross: '12' }
			]);
			await row.getByRole('link').click();
			await viewOriginal.click();
			await expect(frame).toHaveAttribute('src', /^blob:.*#view=Fit/);
			const proof = await page.request.get('/api/files/' + original.original_ids[0] + '/content');
			expect(await proof.body()).toEqual(indy.buffer);
		}
	);
}

test('can skip a failed preview and review an original above the PDF preview limit', async ({
	page,
	api
}) => {
	const release = Promise.withResolvers<void>();
	await page.route('**/api/invoices/preview', async (route) => {
		await release.promise;
		await route.fulfill({ status: 503, json: { code: 'unavailable' } });
	});
	await page.goto('/invoices');

	const dialog = page.getByRole('dialog');
	await page.getByLabel('Glisser des fichiers ou parcourir').evaluate((input: HTMLInputElement) => {
		const transfer = new DataTransfer();
		transfer.items.add(new File(['%PDF-1.7'], 'busy.pdf'));
		transfer.items.add(new File(['%PDF-1.7', new Uint8Array(16 * 1024 * 1024)], 'grand.pdf'));
		input.files = transfer.files;
		input.dispatchEvent(new Event('change', { bubbles: true }));
	});
	await expect(dialog.getByRole('status')).toBeVisible();
	release.resolve();
	await expect(dialog.getByRole('alert')).toBeVisible();
	await dialog.getByRole('button', { name: 'Passer' }).click();
	await expect(dialog.getByText(/Document non reconnu/)).toBeVisible();
	await expect(dialog.getByText(/grand.pdf/)).toBeVisible();
	await page.keyboard.press('Escape');
	expect(created(await api.GET('/api/files'))).toHaveLength(0);
});
