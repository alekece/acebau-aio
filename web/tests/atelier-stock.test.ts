import type { Locator, Page, TestInfo } from '@playwright/test';

import { created } from './seed.js';
import { expect, test } from './services.js';
import { capture, choose, filament, recipe, workshop } from './stock.js';

const available = (page: Page) => page.getByRole('columnheader', { name: 'Disponible' });
const shortcut = (row: Locator) => row.getByRole('button', { name: /^Compter / });

async function hideAvailability(page: Page) {
	await page.getByRole('button', { name: 'Colonnes' }).click();
	const column = page.getByRole('menuitemcheckbox', { name: 'Disponible' });
	await expect(column).toHaveAttribute('aria-checked', 'true');
	await column.click();
	await page.keyboard.press('Escape');
	await expect(available(page)).toHaveCount(0);
	await page.reload();
	await expect(page.getByRole('table').first()).toBeVisible();
	await expect(available(page)).toHaveCount(0);
}

async function countMissing(
	page: Page,
	info: TestInfo,
	group: Locator,
	name: string,
	state: string
) {
	const count = shortcut(group);
	const dialog = page.getByRole('dialog', { name: 'Saisir un mouvement' });
	const input = dialog.getByRole('spinbutton', { name: 'Compté · ' + name, exact: true });
	await count.press('Enter');
	await expect(input).toBeFocused();
	await expect(dialog.getByRole('spinbutton')).toHaveCount(1);
	await expect(dialog.getByRole('combobox', { name: 'Motif' })).toBeDisabled();
	await expect(dialog.getByRole('combobox', { name: 'Référence', exact: true })).toHaveCount(0);
	await expect(dialog.getByRole('button', { name: 'Ajouter une référence' })).toHaveCount(0);
	await input.fill('3');
	await expect(dialog.getByRole('button', { name: 'Valider' })).toBeEnabled();
	await capture(page, info, state + '-count');
	await dialog.getByRole('button', { name: 'Annuler' }).click();
	await expect(count).toBeFocused();
	await count.press('Enter');
	await expect(input).toBeFocused();
	await expect(input).toHaveValue('');
	await input.fill('0');
	await dialog.getByRole('button', { name: 'Valider' }).click();
	await expect(dialog).toHaveCount(0);
	await expect(count).toHaveCount(0);
}

for (const viewport of [
	{ width: 1440, height: 900 },
	{ width: 390, height: 844 }
]) {
	test.describe('Atelier availability at ' + viewport.width, () => {
		test.use({ viewport, hasTouch: viewport.width === 390 });

		test('counts just the missing variant and colour in place and keeps independent columns', async ({
			page,
			api
		}, info) => {
			test.setTimeout(60_000);
			const main = await workshop(api, 'Atelier principal');
			const { variants } = await recipe(api, main.id);
			const black = await filament(api, 'Solène', 'Noir', '#343336');
			for (let i = 1; i <= 5; i++) await filament(api, 'Arc ' + i, 'Sauge', '#789075');
			created(
				await api.POST('/api/stock/{kind}/{id}/counts', {
					params: { path: { kind: 'product_variant', id: variants[0].id } },
					body: { quantity: '5', unit: 'piece' }
				})
			);
			created(
				await api.POST('/api/stock/{kind}/{id}/counts', {
					params: { path: { kind: 'filament', id: black.id } },
					body: { quantity: '600', unit: 'gram' }
				})
			);

			created(
				await api.POST('/api/stock/movements', {
					body: {
						operation: 'reserve',
						lines: [
							{
								reference: { kind: 'product_variant', id: variants[0].id, filament_id: null },
								quantity: '1',
								unit: 'piece'
							}
						]
					}
				})
			);

			await page.goto('/products');
			const search = page.getByRole('searchbox');
			await search.fill('Alba');
			const expand = page.getByRole('button', { name: 'Afficher les variantes de Lampe Alba' });
			const product = page.getByRole('row').filter({ has: expand });
			const known = page.getByRole('row').filter({ hasText: variants[0].sku });
			const missing = page.getByRole('row').filter({ hasText: variants[1].sku });
			await expand.press('Enter');
			await expect(available(page)).toBeVisible();
			await expect(product.getByRole('cell').nth(6)).toHaveText('—');
			await expect(known.getByRole('cell').nth(2)).toHaveText('4');
			await expect(shortcut(known)).toHaveCount(0);
			await expect(missing.getByRole('cell').nth(2)).toHaveText('—');
			await expect(shortcut(missing)).toBeVisible();
			await missing.getByRole('cell').nth(2).scrollIntoViewIfNeeded();
			await capture(page, info, 'catalogue-products');
			await countMissing(page, info, product, 'Lampe Alba · Blé', 'products');
			await expect(search).toHaveValue('Alba');
			await expect(expand).toHaveAttribute('aria-expanded', 'true');
			await expect(product.getByRole('cell').nth(6)).toHaveText('4');
			await expect(missing.getByRole('cell').nth(2)).toHaveText('0');
			await expect(shortcut(missing)).toHaveCount(0);
			await missing.getByRole('cell').nth(2).scrollIntoViewIfNeeded();
			await capture(page, info, 'catalogue-products-counted');
			await hideAvailability(page);
			await page.getByRole('link', { name: 'Lampe Alba' }).click();
			await expect(available(page)).toBeVisible();
			await expect(missing.getByRole('cell').nth(3)).toHaveText('0');

			await page.goto('/components?tab=filaments');
			await expect(available(page)).toBeVisible();
			await search.fill('PLA Meta');
			await page.getByRole('button', { name: 'Filtres' }).click();
			await choose(page, 'Type', 'PLA Meta');
			await page.keyboard.press('Escape');
			const brand = page.getByRole('columnheader', { name: 'Marque' });
			await brand.getByRole('button').click();
			await choose(page, 'Lignes par page', '5 par page');
			await page.getByTitle('Page suivante').click();
			const colours = page.getByRole('button', {
				name: 'Afficher les couleurs de Solène · PLA Meta'
			});
			const range = page.getByRole('row').filter({ has: colours });
			const lilac = page.getByRole('row').filter({ hasText: 'Lilas' });
			await colours.press('Enter');
			await expect(range.getByRole('cell').nth(-2)).toHaveText('—');
			await expect(lilac.getByRole('cell').nth(-2)).toHaveText('—');
			await lilac.getByRole('cell').nth(-2).scrollIntoViewIfNeeded();
			await capture(page, info, 'catalogue-filaments');
			await countMissing(page, info, range, 'Solène · PLA Meta · Lilas', 'filaments');
			await expect(search).toHaveValue('PLA Meta');
			await expect(page.getByRole('button', { name: /Filtres/ })).toContainText('1');
			await expect(brand).toHaveAttribute('aria-sort', 'ascending');
			await expect(page.getByTitle('Page suivante')).toBeDisabled();
			await expect(colours).toHaveAttribute('aria-expanded', 'true');
			await expect(range.getByRole('cell').nth(-2)).toHaveText(/600\s*g/);
			await expect(lilac.getByRole('cell').nth(-2)).toHaveText(/0\s*g/);
			await expect(shortcut(lilac)).toHaveCount(0);
			const stock = created(
				await api.GET('/api/stock/{kind}', { params: { path: { kind: 'filament' } } })
			);
			expect(stock.groups.find((group) => group.name === 'Solène · PLA Meta')).toMatchObject({
				available: '600',
				uncounted: 0
			});
			await lilac.getByRole('cell').nth(-2).scrollIntoViewIfNeeded();
			await capture(page, info, 'catalogue-filaments-counted');
			await search.fill('Lilas');
			await expect(lilac.getByRole('link', { name: 'Solène' })).toBeVisible();
			await hideAvailability(page);
			await page.getByRole('tab', { name: 'Matériaux' }).click();
			await expect(available(page)).toBeVisible();
		});

		test('shares the chosen workshop with Stock for materials and printed pieces', async ({
			page,
			api
		}, info) => {
			const main = await workshop(api, 'Atelier principal');
			await workshop(api, 'Annexe');
			const { piece, colour } = await recipe(api, main.id);
			created(
				await api.POST('/api/materials', {
					body: { name: 'Carton pour lampe', kind: 'packaging', unit: 'piece' }
				})
			);
			const black = await filament(api, 'Solène', 'Noir', '#343336');
			created(
				await api.POST('/api/stock/movements', {
					params: { query: { environment_id: main.id } },
					body: {
						operation: 'count',
						lines: [colour, black].map(
							({ id }) =>
								({
									reference: {
										kind: 'printed_piece',
										id: piece.current_version.id,
										filament_id: id
									},
									quantity: '7',
									unit: 'piece'
								}) as const
						)
					}
				})
			);
			await page.goto('/components?tab=materials');
			const box = page.getByRole('row').filter({ hasText: 'Carton pour lampe' });
			await expect(box.getByRole('cell').nth(-2)).toHaveText('—');
			await expect(shortcut(box)).toHaveCount(0);
			await choose(page, 'Environnement du stock', 'Atelier principal');
			await expect(shortcut(box)).toBeVisible();
			await box.getByRole('cell').nth(-2).scrollIntoViewIfNeeded();
			await capture(page, info, 'catalogue-components');
			await countMissing(page, info, box, 'Carton pour lampe', 'materials');
			await expect(box.getByRole('cell').nth(-2)).toHaveText('0');
			await page.getByRole('tab', { name: 'Pièces imprimées' }).click();
			const base = page.getByRole('row').filter({ hasText: 'Socle Alba' });
			await expect(base.getByRole('cell').nth(-2)).toHaveText('14');
			await expect(shortcut(base)).toHaveCount(0);
			await choose(page, 'Environnement du stock', 'Annexe');
			await expect(shortcut(base)).toBeVisible();
			await expect(base.getByRole('cell').nth(-2)).toHaveText('—');
			await base.getByRole('cell').nth(-2).scrollIntoViewIfNeeded();
			await capture(page, info, 'catalogue-pieces');
			await shortcut(base).press('Enter');
			const dialog = page.getByRole('dialog', { name: 'Saisir un mouvement' });
			await expect(dialog.getByRole('spinbutton', { name: /Compté · Socle Alba/ })).toHaveCount(2);
			await dialog.getByRole('button', { name: 'Annuler' }).click();
			if (viewport.width === 390)
				await page.getByRole('button', { name: 'Afficher ou masquer le menu' }).click();
			await page.getByRole('link', { name: 'Stock', exact: true }).click();
			await expect(page.getByRole('combobox', { name: 'Environnement' })).toHaveText('Annexe');
		});
	});
}

test('Back keeps the workshop chosen in Atelier when returning to Stock', async ({ page, api }) => {
	await workshop(api, 'Atelier principal');
	await workshop(api, 'Annexe');
	await page.goto('/stock?tab=filaments');
	await choose(page, 'Environnement', 'Atelier principal');
	await page.getByRole('searchbox').fill('Solène');
	await page.getByRole('link', { name: 'Produits', exact: true }).click();
	await choose(page, 'Environnement du stock', 'Annexe');
	await page.goBack();
	await expect(page.getByRole('searchbox')).toHaveValue('');
	await expect(page.getByRole('combobox', { name: 'Environnement', exact: true })).toHaveText(
		'Annexe'
	);
});
