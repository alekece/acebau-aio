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
			const trigger = page.getByRole('button', { name: 'Importer des factures' });
			await trigger.press('Enter');
			const dialog = page.getByRole('dialog');
			const input = dialog.getByLabel('Glisser des fichiers ou parcourir');
			await expect(input).toBeFocused();
			await capture('01-drop');
			await input.drop({ files: [indy, scan] });
			const source = dialog.getByLabel('Source');
			await expect(source).toHaveValue('Indy');
			await dialog.getByRole('button', { name: 'Annuler' }).click();
			await expect(dialog).toHaveCount(0);
			expect(created(await api.GET('/api/files'))).toHaveLength(0);
			expect(created(await api.GET('/api/invoices'))).toHaveLength(0);
			await expect(trigger).toBeFocused();
			await trigger.click();
			await input.setInputFiles([indy, shopify, ankorstore, scan, { ...indy, name: 'copie.pdf' }]);
			await expect(source).toHaveValue('Indy');
			await expect(dialog.getByRole('link', { name: /Produit suggéré/ })).toHaveAttribute(
				'href',
				'/products/' + product.id
			);
			const reference = dialog.getByLabel('Référence');
			const activity = dialog.getByLabel('Activité');
			const net = dialog.getByRole('textbox', { name: 'HT', exact: true });
			const vat = dialog.getByRole('textbox', { name: 'TVA', exact: true });
			const confirm = dialog.getByRole('button', { name: 'Confirmer l’import' });
			const skip = dialog.getByRole('button', { name: 'Passer' });
			await expect(reference).toHaveValue('F-202005-42');
			await expect(dialog.getByLabel('Échéance')).toHaveValue('2020-05-31');
			await expect(net).toHaveValue('37.04');
			await expect(vat).toHaveValue('');
			await expect(confirm).toBeInViewport();
			await capture('02-indy');
			async function complete() {
				await activity.fill('Vente de produits');
				await net.fill('35');
				await vat.fill('7');
				await confirm.click();
			}
			await complete();
			await expect(source).toHaveValue('Shopify');
			await expect(dialog.getByRole('alert')).toContainText('ne concordent pas');
			await expect(dialog.getByLabel('Échéance')).toHaveValue('');
			await expect(dialog.getByLabel('TTC (€)')).toHaveValue('27.61');
			await expect(net.last()).toHaveValue('3.00');
			await capture('03-shopify');
			await skip.click();
			await expect(source).toHaveValue('Ankorstore');
			await expect(reference).toHaveValue('FR2032XY-901');
			await expect(vat.last()).toHaveValue('0.60');
			await capture('04-ankorstore');
			await skip.click();
			await expect(dialog.getByText(/Document non reconnu/)).toBeVisible();
			await expect(source).toHaveValue('');
			await capture('05-scan');
			await source.fill('Papier');
			await reference.fill('S-42');
			await dialog.getByLabel('Client').fill('Atelier Lune');
			await activity.fill('Vente de produits');
			await dialog.getByLabel('Date d’émission').fill('2020-05-08');
			await dialog.getByLabel('Échéance').fill('2020-05-31');
			await dialog.getByLabel('Désignation').fill('Vase');
			await net.fill('20');
			await vat.fill('4');
			await dialog.getByLabel('HT (€)').fill('20');
			await dialog.getByLabel('TVA (€)').fill('4');
			await dialog.getByLabel('TTC (€)').fill('24');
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
			expect(original.outstanding).toBe('42.00');
			expect(original.original_ids).toHaveLength(1);
			const search = page.getByRole('searchbox');
			await search.fill('Étoile');
			const row = page.getByRole('row', { name: /Boutique Étoile/ });
			await expect(row.getByText('À relancer')).toBeInViewport();
			await row.getByRole('link').focus();
			await capture('08-list');
			await page.keyboard.press('Enter');
			const frame = page.locator('iframe');
			await expect(frame).toHaveAttribute('src', /^blob:.*#view=Fit/);
			await capture('09-original');
			for (const [date, net, vat, gross] of [
				['2020-06-02', '10', '2', '12'],
				['2020-06-12', '25', '5', '30']
			]) {
				await page.getByLabel('Date d’encaissement').fill(date);
				await page.getByLabel('Origine').fill('Boutique');
				await page.getByLabel('Nature').fill('Vente');
				await page.getByLabel('Mode de paiement').fill('Virement');
				await page.getByRole('textbox', { name: 'HT', exact: true }).fill(net);
				await page.getByRole('textbox', { name: 'TVA', exact: true }).fill(vat);
				await page.getByLabel('TTC').fill(gross);
				await page.getByRole('button', { name: 'Enregistrer l’encaissement' }).click();
				await expect(page.getByLabel('Enregistré', { exact: true })).toBeVisible();
				const payment = page.getByText(date.split('-').reverse().join('/') + ' · Virement');
				await expect(payment).toBeVisible();
				await payment.scrollIntoViewIfNeeded();
				await capture('payment-' + date);
			}
			await expect(page.getByText('Encaissée', { exact: true })).toBeVisible();
			await page.goBack();
			await expect(search).toHaveValue('Étoile');
			await expect(row.getByText('Encaissée')).toBeInViewport();
			await capture('10-back');
			expect(created(await api.GET('/api/receipts')).page.records).toMatchObject([
				{ collection_date: '2020-06-12', gross: '30' },
				{ collection_date: '2020-06-02', gross: '12' }
			]);
			await row.getByRole('link').click();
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
	await page.getByRole('button', { name: 'Importer des factures' }).click();
	const dialog = page.getByRole('dialog');
	await dialog
		.getByLabel('Glisser des fichiers ou parcourir')
		.evaluate((input: HTMLInputElement) => {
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
	await expect(dialog.getByLabel('Source')).toHaveValue('');
	await expect(dialog.getByText(/grand.pdf/)).toBeVisible();
	await page.keyboard.press('Escape');
	expect(created(await api.GET('/api/files'))).toHaveLength(0);
});
