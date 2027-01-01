import type { Page, TestInfo } from '@playwright/test';

import { created, upload, type Client } from './seed.js';
import { expect, test } from './services.js';

const figures = ['Disponible', 'Prix HT', 'Marge directe', 'Marge revendeur'];
const productColumns = ['Version', 'Collection', 'Catégorie', 'Variantes', ...figures];
const fileName = 'notice.pdf';

async function seedProduct(api: Client) {
	const environment = created(
		await api.POST('/api/environments', {
			body: { name: 'Atelier', electricity_price: '0.2', usage: '0.5', labour_rate: '20' }
		})
	);
	const product = created(
		await api.POST('/api/products', {
			body: { category: { name: 'Lampe' }, collection: { name: 'Galet' } }
		})
	);
	const version = created(
		await api.POST('/api/products/{product_id}/versions', {
			params: { path: { product_id: product.id } },
			body: { labour_time: '1800', environment_id: environment.id }
		})
	);
	const path = { product_id: product.id, product_version_id: version.id };
	const size = created(
		await api.POST('/api/referentials', { body: { name: 'Taille', shape: 'code' } })
	);
	const value = created(
		await api.POST('/api/referentials/{referential_id}/entries', {
			params: { path: { referential_id: size.id } },
			body: { name: 'M' }
		})
	);
	const option = created(
		await api.POST('/api/products/{product_id}/versions/{product_version_id}/options', {
			params: { path },
			body: { referential_id: size.id, value_ids: [value.id] }
		})
	);
	const variant = created(
		await api.POST('/api/products/{product_id}/versions/{product_version_id}/variants', {
			params: { path },
			body: { price: '120', values: [{ option_id: option.id, value_id: value.id }] }
		})
	);
	return { product, version, variant };
}

const headers = (page: Page) => page.getByRole('columnheader');
const column = (page: Page, name: string) => page.getByRole('columnheader', { name, exact: true });

async function capture(page: Page, info: TestInfo, name: string) {
	if (info.project.use.screenshot === 'on') {
		await page.screenshot({ path: info.outputPath(name + '.png'), animations: 'disabled' });
	}
}

for (const viewport of [
	{ width: 1440, height: 900 },
	{ width: 390, height: 844 }
]) {
	const narrow = viewport.width === 390;
	test.describe(`product and file columns at ${viewport.width} × ${viewport.height}`, () => {
		test.use({ viewport, hasTouch: narrow });

		test('keeps expansion, row actions and independent column choices', async ({
			api,
			baseURL,
			browser,
			context,
			page
		}, info) => {
			// This journey checks both lists across reloads, a second tab and a fresh browser context.
			test.setTimeout(60_000);
			const { product, version, variant } = await seedProduct(api);
			const file = await upload(api, fileName, 'synthetic PDF');
			const productUrl = `/products/${product.id}`;
			const variantUrl = `${productUrl}/versions/${version.id}/variants/${variant.id}`;
			const picker = page.getByRole('button', { name: 'Colonnes', exact: true });
			const option = (name: string) => page.getByRole('menuitemcheckbox', { name, exact: true });
			const search = page.getByRole('searchbox', { name: 'Rechercher…' });

			async function openPicker() {
				await expect(picker).toBeInViewport();
				if (narrow) await picker.tap();
				else await picker.press('Enter');
				await expect(option('Nom')).toHaveCount(0);
			}

			async function closePicker() {
				await page.keyboard.press('Escape');
				if (!narrow) await expect(picker).toBeFocused();
			}

			async function toggle(name: string, initiallyChecked: boolean) {
				await expect(option(name)).toHaveAttribute('aria-checked', String(initiallyChecked));
				if (narrow) await option(name).tap();
				else await option(name).press('Space');
				await expect(option(name)).toHaveAttribute('aria-checked', String(!initiallyChecked));
			}

			await page.goto('/files');
			const fileButton = page.getByRole('button', { name: `Voir ${fileName}`, exact: true });
			const fileRow = page.getByRole('row').filter({ has: fileButton });
			const preview = column(page, 'Aperçu');
			await expect(fileButton).toBeVisible();
			await expect(preview).toBeVisible();
			await expect(column(page, 'Taille')).toBeVisible();
			await capture(page, info, 'files-preview-default');
			await openPicker();
			await capture(page, info, 'files-default-picker');
			await closePicker();

			await page.goto('/products');
			const productLink = page.getByRole('link', { name: 'Lampe Galet', exact: true });
			const productRow = page.getByRole('row').filter({ has: productLink });
			const expand = productRow.getByRole('button', {
				name: 'Afficher les variantes de Lampe Galet'
			});
			const variantLink = page.getByRole('link', { name: variant.sku, exact: true });
			const variantRow = page.getByRole('row').filter({ has: variantLink });
			await expand.press('Enter');
			await expect(variantLink).toBeVisible();
			await expect(variantRow.getByRole('cell').nth(1)).toContainText('M');
			await expect(variantRow.getByRole('cell').nth(2)).toHaveText('—');
			await expect(variantRow.getByRole('cell').nth(3)).toHaveText('120,00 €');
			await expect(variantRow.getByRole('cell').nth(4)).toHaveText(/%/);
			await expect(variantRow.getByRole('cell').nth(5)).toHaveText(/%/);
			const originalFigures = (await variantRow.getByRole('cell').allTextContents())
				.slice(2, 6)
				.map((text) => text.trim());
			await capture(page, info, 'products-default-expanded');
			if (narrow) {
				await variantRow.getByRole('cell').nth(5).scrollIntoViewIfNeeded();
				await capture(page, info, 'products-default-figures');
			}
			await openPicker();
			await capture(page, info, 'products-picker');
			await closePicker();

			// These are choices made before the six new columns became configurable.
			await page.evaluate(() => {
				localStorage.setItem('acebau.columns.products', '["collection"]');
				localStorage.setItem('acebau.columns.files', '["size"]');
			});
			await page.reload();
			await expand.press('Enter');
			const hidden = new Set(['Collection']);
			async function assertProductColumns() {
				const visible = productColumns.filter((name) => !hidden.has(name));
				const shownFigures = figures.filter((name) => !hidden.has(name));
				await expect(headers(page)).toHaveText(['Variantes', 'Nom', ...visible, 'Actions']);
				await expect(productRow.getByRole('cell')).toHaveCount(visible.length + 3);
				await expect(variantRow.getByRole('cell').nth(1)).toHaveAttribute(
					'colspan',
					String(visible.length - shownFigures.length + 1)
				);
				await expect(variantRow.getByRole('cell')).toHaveCount(shownFigures.length + 3);
				for (const [index, name] of shownFigures.entries()) {
					const cell = variantRow.getByRole('cell').nth(index + 2);
					await expect(cell).toHaveText(originalFigures[figures.indexOf(name)]);
					const figureHeader = headers(page).filter({
						has: page.getByRole('button', { name, exact: true })
					});
					await expect
						.poll(async () =>
							Math.abs((await cell.boundingBox())!.x - (await figureHeader.boundingBox())!.x)
						)
						.toBeLessThan(1);
				}
				await expect(expand).toHaveAttribute('aria-expanded', 'true');
			}
			await assertProductColumns();
			for (const name of [
				'Version',
				'Variantes',
				'Disponible',
				'Marge directe',
				'Prix HT',
				'Marge revendeur'
			]) {
				await openPicker();
				await toggle(name, true);
				await closePicker();
				hidden.add(name);
				await assertProductColumns();
				if (name === 'Marge directe') {
					if (narrow) await variantRow.getByRole('cell').nth(3).scrollIntoViewIfNeeded();
					await capture(page, info, 'products-mixed-figures');
				}
			}
			await capture(page, info, 'products-all-new-columns-hidden');
			await expand.press('Enter');
			await expect(variantLink).toBeHidden();
			await expand.press('Space');
			await assertProductColumns();
			if (narrow) {
				await productRow.getByRole('button', { name: 'Actions' }).press('Enter');
				await expect(page.getByRole('menuitem', { name: 'Dupliquer' })).toBeVisible();
				await expect(page.getByRole('menuitem', { name: 'Supprimer' })).toBeVisible();
				await page.keyboard.press('Escape');
			} else {
				await expect(productRow.getByRole('button', { name: 'Dupliquer' })).toBeVisible();
				await expect(productRow.getByRole('button', { name: 'Supprimer' })).toBeVisible();
			}
			await variantLink.press('Enter');
			await expect(page).toHaveURL(new URL(variantUrl, baseURL).href);
			await page.goBack();
			await expand.press('Enter');
			await assertProductColumns();
			await search.fill('aucun-produit');
			const emptyProduct = page.getByRole('cell').filter({ hasText: 'Aucun résultat' });
			await expect(emptyProduct).toHaveAttribute('colspan', '4');
			await openPicker();
			await toggle('Version', false);
			await closePicker();
			hidden.delete('Version');
			await expect(emptyProduct).toHaveAttribute('colspan', '5');
			await capture(page, info, 'products-empty');
			await search.clear();
			await assertProductColumns();
			await productLink.press('Enter');
			await expect(page).toHaveURL(new URL(productUrl, baseURL).href);

			await page.goto('/files');
			await expect(preview).toBeVisible();
			await expect(column(page, 'Taille')).toHaveCount(0);
			const fileHeaders = (await headers(page).allTextContents()).map((text) => text.trim());
			await capture(page, info, 'files-with-saved-size-choice');
			await openPicker();
			await toggle('Aperçu', true);
			await capture(page, info, 'files-picker');
			await closePicker();
			const noPreview = fileHeaders.filter((name) => name !== 'Aperçu');
			await expect(headers(page)).toHaveText(noPreview);
			await expect(fileRow.getByRole('cell')).toHaveCount(noPreview.length);
			await expect(fileRow.getByRole('cell').first()).toHaveText(fileName);
			await capture(page, info, 'files-preview-hidden');
			if (narrow) await fileRow.getByRole('button', { name: 'Actions' }).press('Enter');
			const download = page.waitForEvent('download');
			await page.getByRole(narrow ? 'menuitem' : 'link', { name: 'Télécharger' }).press('Enter');
			expect((await download).suggestedFilename()).toBe(fileName);
			await fileButton.press('Enter');
			await expect(page).toHaveURL(new URL(`/files/${file}`, baseURL).href);
			await page.goBack();
			await expect(headers(page)).toHaveText(noPreview);
			await page.reload();
			await expect(headers(page)).toHaveText(noPreview);

			await search.fill('aucun-fichier');
			await expect(page.getByText('Aucun fichier trouvé')).toBeVisible();
			await openPicker();
			await toggle('Aperçu', false);
			await expect(page.getByText('Aucun fichier trouvé')).toBeVisible();
			await capture(page, info, 'files-empty');
			await toggle('Aperçu', true);
			await closePicker();
			await search.clear();
			await expect(headers(page)).toHaveText(noPreview);

			await page.goto(productUrl);
			await page.getByRole('button', { name: 'Ajouter un fichier' }).click();
			const attachment = page.getByRole('dialog', { name: 'Choisir un fichier' });
			await expect(attachment.getByRole('columnheader', { name: 'Aperçu' })).toBeVisible();
			await expect(attachment.getByRole('columnheader', { name: 'Taille' })).toBeVisible();
			await expect(
				attachment.getByRole('checkbox', { name: `Sélectionner ${fileName}` })
			).toBeVisible();
			await capture(page, info, 'attachment-picker');
			await page.keyboard.press('Escape');

			const reopened = await context.newPage();
			const fresh = await browser.newContext({ baseURL, viewport, hasTouch: narrow });
			try {
				await reopened.goto('/files');
				await expect(headers(reopened)).toHaveText(noPreview);
				await reopened.goto('/products');
				await expect(headers(reopened)).toHaveText([
					'Variantes',
					'Nom',
					'Version',
					'Catégorie',
					'Actions'
				]);
				const firstVisit = await fresh.newPage();
				await firstVisit.goto('/products');
				await expect(headers(firstVisit)).toHaveText([
					'Variantes',
					'Nom',
					...productColumns,
					'Actions'
				]);
				await firstVisit.goto('/files');
				await expect(column(firstVisit, 'Taille')).toBeVisible();
				await expect(column(firstVisit, 'Aperçu')).toBeVisible();
			} finally {
				await fresh.close();
				await reopened.close();
			}
			await page.goto('/products');
			await expand.press('Enter');
			await openPicker();
			for (const name of productColumns.filter(
				(name) => hidden.has(name) && name !== 'Collection'
			)) {
				await toggle(name, false);
				hidden.delete(name);
			}
			await closePicker();
			await assertProductColumns();
			await capture(page, info, 'products-restored');
			await page.goto('/files');
			await expect(headers(page)).toHaveText(noPreview);
			await openPicker();
			await toggle('Aperçu', false);
			await closePicker();
			await page.reload();
			await expect(headers(page)).toHaveText(fileHeaders);
			await expect(page.locator('html')).toHaveJSProperty('scrollWidth', viewport.width);
			await capture(page, info, 'files-preview-restored');
		});
	});
}
