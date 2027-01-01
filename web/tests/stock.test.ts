import type { Page, TestInfo } from '@playwright/test';

import { created, proof, upload, type Client } from './seed.js';
import { expect, test } from './services.js';

async function workshop(api: Client, name: string) {
	return created(
		await api.POST('/api/environments', {
			body: { name, electricity_price: '0.2', usage: '0.5', labour_rate: '20' }
		})
	);
}

async function filament(api: Client, brand: string, colour: string, shade: string) {
	return created(
		await api.POST('/api/filaments', {
			body: { brand, kind: { name: 'PLA Meta' }, colour, shade }
		})
	);
}

async function choose(page: Page, name: string, value: string) {
	await page.getByRole('combobox', { name, exact: true }).click();
	await page.getByRole('option', { name: value, exact: true }).click();
}

async function capture(page: Page, info: TestInfo, state: string) {
	await expect(page.locator('html')).toHaveJSProperty('scrollWidth', page.viewportSize()!.width);
	if (info.project.use.screenshot === 'on')
		await page.screenshot({
			path: info.outputPath(state + '.png'),
			fullPage: true,
			animations: 'disabled'
		});
}

async function count(page: Page, value: string) {
	const input = page.getByRole('spinbutton', { name: 'En stock' });
	await input.fill(value);
	await input.press('Tab');
}

async function recipe(api: Client, environment_id: number) {
	const colour = await filament(api, 'Solène', 'Lilas', '#afa7cc');
	const piece = created(
		await api.POST('/api/printed-pieces', { body: { reference: 'Socle Alba' } })
	);
	const product = created(
		await api.POST('/api/products', {
			body: { category: { name: 'Lampe' }, collection: { name: 'Alba' } }
		})
	);
	const version = created(
		await api.POST('/api/products/{product_id}/versions', {
			params: { path: { product_id: product.id } },
			body: { environment_id, labour_time: '1200' }
		})
	);
	const path = { product_id: product.id, product_version_id: version.id };
	const material = created(
		await api.POST('/api/referentials', { body: { name: 'Finition', shape: 'code' } })
	);
	const values = [];
	for (const name of ['Café', 'Blé']) {
		const value = created(
			await api.POST('/api/referentials/{referential_id}/entries', {
				params: { path: { referential_id: material.id } },
				body: { name }
			})
		);
		values.push(value.id);
	}
	const option = created(
		await api.POST('/api/products/{product_id}/versions/{product_version_id}/options', {
			params: { path },
			body: { referential_id: material.id, value_ids: values }
		})
	);
	const photo_file_id = await upload(api, 'Alba.png', proof);
	for (const value_id of values) {
		const variant = created(
			await api.POST('/api/products/{product_id}/versions/{product_version_id}/variants', {
				params: { path },
				body: { values: [{ option_id: option.id, value_id }], photo_file_id }
			})
		);
		created(
			await api.POST(
				'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/recipe-lines',
				{
					params: { path: { ...path, product_variant_id: variant.id } },
					body: {
						kind: 'printed_piece',
						printed_piece_id: piece.id,
						printed_piece_version_id: piece.current_version.id,
						filament_id: colour.id,
						count: 1
					}
				}
			)
		);
	}
}

for (const viewport of [
	{ width: 1440, height: 900 },
	{ width: 390, height: 844 }
]) {
	test.describe('Stock at ' + viewport.width, () => {
		test.use({ viewport, hasTouch: viewport.width === 390 });

		test('counts one colour, restores the expanded list and keeps workshops separate', async ({
			api,
			page
		}, info) => {
			test.setTimeout(60_000);
			const main = await workshop(api, 'Atelier principal');
			const annex = await workshop(api, 'Annexe');
			const black = await filament(api, 'Solène', 'Noir', '#343336');
			await filament(api, 'Solène', 'Lilas', '#afa7cc');
			for (let i = 1; i <= 5; i++) await filament(api, 'Arc ' + i, 'Sauge', '#789075');
			const balance = async (environment_id: number) =>
				created(
					await api.GET('/api/stock/{kind}/{id}', {
						params: { path: { kind: 'filament', id: black.id }, query: { environment_id } }
					})
				);
			await page.goto('/stock');
			await expect(page.getByRole('combobox', { name: 'Environnement' })).toHaveText(
				'Choisir un environnement'
			);
			await expect(page.getByRole('table')).toHaveCount(0);
			await choose(page, 'Environnement', 'Atelier principal');
			const headers = page.getByRole('columnheader');
			await expect(headers).toHaveText(['', 'Référence', 'En stock', 'Réservé', 'Disponible']);
			const search = page.getByRole('searchbox');
			await search.fill('PLA Meta');
			await page.getByRole('button', { name: 'Filtres' }).click();
			await page.getByRole('combobox', { name: 'Gamme', exact: true }).click();
			await expect(
				page.getByRole('option', { name: 'Arc 1 · PLA Meta', exact: true })
			).toBeVisible();
			await page.keyboard.press('Escape');
			await choose(page, 'Comptage', 'À compter');
			await page.keyboard.press('Escape');
			await page.getByRole('button', { name: 'Référence' }).click();
			await choose(page, 'Lignes par page', '5 par page');
			await page.getByTitle('Page suivante').click();
			const range = page.getByRole('link', { name: 'Solène · PLA Meta', exact: true });
			const row = page.getByRole('row').filter({ has: range });
			await expect(row).toContainText('2 à compter');
			const expand = row.getByRole('button', { name: /Afficher les couleurs/ });
			await expand.press('Enter');
			const noir = page.getByRole('link', { name: 'Noir', exact: true });
			await noir.press('Enter');
			await expect(page.getByRole('heading', { level: 1 })).toHaveText('Solène · PLA Meta · Noir');
			await expect(page.getByLabel('Environnement')).toHaveText('Atelier principal');
			await expect(page.getByText('Aucun mouvement pour le moment')).toBeVisible();
			await count(page, '600');
			const bin = page.getByRole('textbox', { name: 'Emplacement' });
			await bin.fill('Bac C2');
			await bin.press('Tab');
			await expect
				.poll(() => balance(main.id))
				.toMatchObject({
					item: { physical: '600', available: '600', bin: 'Bac C2', reorder: true },
					history: { total: 1, records: [{ operation: 'count', change: null, balance: '600' }] }
				});
			await expect(page.locator('time')).toHaveAttribute('datetime', /^\d{4}-\d\d-\d\dT/);
			await expect(page.getByRole('row').filter({ hasText: 'Comptage' })).toContainText(/600\s*g/);
			await capture(page, info, 'filament');
			await page.goBack();
			await expect(search).toHaveValue('PLA Meta');
			await expect(page.getByRole('button', { name: /Filtres/ })).toContainText('1');
			await expect(headers.nth(1)).toHaveAttribute('aria-sort', 'ascending');
			await expect(page.getByTitle('Page suivante')).toBeDisabled();
			await expect(expand).toHaveAttribute('aria-expanded', 'true');
			await expect(row).toContainText('1 à compter');
			await expect(row.getByRole('cell').nth(2)).toHaveText(/≥\s*600\s*g/);
			await expect(row.getByRole('cell').last()).toHaveText(/≥\s*600\s*g/);
			await expect(
				page.getByRole('row').filter({ hasText: 'Lilas' }).getByRole('cell').last()
			).toHaveText('—');
			await capture(page, info, 'filaments');
			await page.getByRole('button', { name: 'Colonnes' }).click();
			await page.getByRole('menuitemcheckbox', { name: 'Emplacement' }).click();
			await page.keyboard.press('Escape');
			await page.reload();
			await expect(page.getByRole('row').filter({ has: noir })).toContainText('Bac C2');
			await range.click();
			await expect(page.getByRole('heading', { level: 1 })).toHaveText('Solène · PLA Meta');
			await search.fill('Noir');
			await page.getByRole('row').filter({ has: noir }).getByRole('cell').last().click();
			await expect(bin).toHaveValue('Bac C2');
			const trail = page.getByRole('navigation').getByRole('link', { name: 'Filaments' });
			await trail.click();
			await expect(search).toHaveValue('Noir');
			await page.goBack();
			await expect(expand).toHaveAttribute('aria-expanded', 'true');
			await choose(page, 'Environnement', 'Annexe');
			await expect(search).toHaveValue('');
			await search.fill('Solène');
			await expect(expand).toHaveAttribute('aria-expanded', 'false');
			await expand.click();
			await noir.click();
			await expect(bin).toHaveValue('');
			await expect(page.getByRole('spinbutton', { name: 'En stock' })).toHaveValue('');
			expect((await balance(annex.id)).item).toMatchObject({
				physical: null,
				bin: null,
				reorder: false
			});
		});

		test('counts packaging, a piece with its filament and one finished variant', async ({
			api,
			page
		}, info) => {
			const main = await workshop(api, 'Atelier principal');
			const box = created(
				await api.POST('/api/materials', {
					body: { name: 'Carton pour lampe', kind: 'packaging', unit: 'piece' }
				})
			);
			await recipe(api, main.id);
			await page.goto('/stock?tab=materials');
			await expect(page.getByRole('combobox', { name: 'Environnement' })).toHaveCount(0);
			const headers = page.getByRole('columnheader');
			await expect(headers).toHaveText(['Composant', 'En stock', 'Réservé', 'Disponible']);
			const carton = page.getByRole('row').filter({ hasText: 'Carton pour lampe' });
			await carton.getByRole('cell').nth(1).click();
			await count(page, '1.5');
			await expect(page.getByRole('alert')).toContainText('Saisissez une quantité');
			await expect(page.getByText('Aucun mouvement pour le moment')).toBeVisible();
			await count(page, '0');
			await expect(page.getByRole('cell', { name: 'Comptage' })).toBeVisible();
			await page.goBack();
			await expect(page.getByRole('tab', { name: 'Composants' })).toHaveAttribute(
				'aria-selected',
				'true'
			);
			await expect(carton.getByRole('cell').nth(1)).toHaveText('0');
			await expect(carton.getByRole('cell').last()).toContainText('À racheter');
			await capture(page, info, 'materials');

			await page.getByRole('tab', { name: 'Pièces imprimées' }).click();
			await expect(headers).toHaveText(['Pièce imprimée', 'Disponible']);
			const piece = page
				.getByRole('row')
				.filter({ hasText: 'Socle Alba · V1 · Solène · PLA Meta · Lilas' });
			await piece.getByRole('link').press('Enter');
			await count(page, '2');
			await expect(page.getByRole('cell', { name: 'Comptage' })).toBeVisible();
			await page.getByRole('navigation').getByRole('link', { name: 'Pièces imprimées' }).click();
			await expect(piece.getByRole('cell').last()).toHaveText('2');
			await capture(page, info, 'pieces');

			await page.getByRole('tab', { name: 'Produits finis' }).click();
			await expect(headers).toHaveText(['', 'Produit', 'En stock', 'Défauts', 'Disponible']);
			const search = page.getByRole('searchbox');
			await search.fill('absent');
			await page.getByRole('button', { name: 'Effacer la recherche', exact: true }).last().click();
			const expand = page.getByRole('button', { name: 'Afficher les variantes de Lampe Alba' });
			await expand.click();
			await page.getByRole('link', { name: /Café/ }).press('Enter');
			await expect(page.getByRole('heading', { level: 1 }).locator('img')).toHaveJSProperty(
				'naturalWidth',
				1
			);
			await count(page, '4');
			await expect(page.getByRole('cell', { name: 'Comptage' })).toBeVisible();
			await capture(page, info, 'product');
			await page.goBack();
			await expect(expand).toHaveAttribute('aria-expanded', 'true');
			await expect(
				page.getByRole('row').filter({ has: expand }).getByRole('cell').last()
			).toHaveText('≥ 4');
			await capture(page, info, 'products');
			await page.goto('/stock/materials/' + box.id);
			await expect(page.getByRole('spinbutton', { name: 'En stock' })).toHaveValue('0');
			await page.goto('/stock/materials/' + box.id + '?environment=987');
			await expect(page.getByRole('alert')).toHaveText("Cet élément n'existe plus.");
		});

		test('pages and orders a reference history beyond the first twenty movements', async ({
			api,
			page
		}, info) => {
			await workshop(api, 'Atelier principal');
			created(await api.PATCH('/api/settings', { body: { table_rows_per_page: 25 } }));
			const { id } = await filament(api, 'Solène', 'Noir', '#343336');
			for (let quantity = 1; quantity <= 27; quantity++) {
				created(
					await api.POST('/api/stock/{kind}/{id}/counts', {
						params: { path: { kind: 'filament', id } },
						body: { unit: 'gram', quantity: String(quantity), note: 'Lot ' + quantity }
					})
				);
			}
			await page.goto('/stock/filaments/' + id);
			const movements = page.getByRole('row').filter({ hasText: 'Comptage' });
			await expect(movements).toHaveCount(25);
			await expect(movements.first()).toContainText('Lot 27');
			await expect(movements.last()).toContainText(/Lot 3\D/);
			await capture(page, info, 'configured-movements');
			await choose(page, 'Lignes par page', '20 par page');
			await expect(movements).toHaveCount(20);
			await page.getByTitle('Page suivante').click();
			await expect(movements).toHaveCount(7);
			await expect(movements.last()).toContainText(/Lot 1\D/);
			await capture(page, info, 'older-movements');
			await page.getByRole('button', { name: 'Après', exact: true }).click();
			await expect(movements.first()).toContainText('Lot 21');
			await page.getByTitle('Page précédente').click();
			await expect(movements.first()).toContainText(/Lot 1\D/);
			await expect(movements.last()).toContainText('Lot 20');
			await choose(page, 'Lignes par page', '25 par page');
			await expect(movements).toHaveCount(25);
			await expect(movements.last()).toContainText('Lot 25');
			await page.getByTitle('Page suivante').click();
			await expect(movements).toHaveCount(2);
			await expect(movements.last()).toContainText('Lot 27');
		});
	});
}
