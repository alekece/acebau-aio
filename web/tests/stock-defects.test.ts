import type { Page } from '@playwright/test';

import { created, type Client } from './seed.js';
import { expect, test } from './services.js';
import { capture, choose, recipe, workshop } from './stock.js';

async function stock(api: Client) {
	const { id: environment_id } = await workshop(api, 'Atelier principal');
	const { product, variants } = await recipe(api, environment_id);
	const [cafe, wheat] = variants;
	const query = { environment_id };
	const path = { kind: 'product_variant', id: cafe.id } as const;

	async function price(value: string) {
		created(
			await api.PATCH(
				'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}',
				{
					params: {
						path: {
							product_id: product.id,
							product_version_id: cafe.product_version_id,
							product_variant_id: cafe.id
						}
					},
					body: { price: value }
				}
			)
		);
	}
	async function count(id: number, quantity: string) {
		created(
			await api.POST('/api/stock/{kind}/{id}/counts', {
				params: { path: { ...path, id }, query },
				body: { quantity, unit: 'piece' }
			})
		);
	}
	async function detail() {
		return created(await api.GET('/api/stock/{kind}/{id}', { params: { path, query } }));
	}
	await count(cafe.id, '4');
	return { price, count, detail, cafe, wheat, query };
}

async function add(page: Page, description: string) {
	await page.getByRole('button', { name: 'Ajouter un défaut' }).press('Enter');
	const pending = page.locator('[data-pending]');
	const field = pending.getByRole('textbox');
	await expect(field).toBeFocused();
	await field.fill('  ');
	const confirm = pending.getByRole('button', { name: 'Valider la ligne' });
	await expect(confirm).toBeDisabled();
	await field.fill(description);
	await pending.getByRole('combobox').click();
	await page.getByRole('option', { name: 'Moyen' }).click();
	await confirm.click();
	await expect(pending).toHaveCount(0);
}

for (const viewport of [
	{ width: 1440, height: 900 },
	{ width: 390, height: 844 }
]) {
	test.describe('Defects at ' + viewport.width, () => {
		test.use({ viewport, hasTouch: viewport.width === 390 });

		test('reprices two units and distinguishes a sale from removing a defect', async ({
			api,
			page
		}, info) => {
			test.setTimeout(60_000);
			const { price, detail, cafe, query } = await stock(api);
			await price('60');
			created(
				await api.POST('/api/stock/movements', {
					params: { query },
					body: {
						operation: 'reserve',
						lines: [
							{
								reference: { kind: 'product_variant', id: cafe.id, filament_id: null },
								quantity: '1',
								unit: 'piece'
							}
						]
					}
				})
			);
			await page.goto('/stock?tab=products');
			await page.getByRole('searchbox').fill('Alba');
			await page.getByRole('button', { name: 'Afficher les variantes de Lampe Alba' }).click();
			await page.getByRole('link', { name: /Café/ }).click();
			await add(page, 'Rayure sur le socle');
			await add(page, 'Éclat sur le côté');
			const table = page.getByRole('region', { name: 'Défauts' });
			await expect(table.getByRole('cell', { name: /48,00\s*€\s*HT/ })).toHaveCount(2);
			expect((await detail()).item).toMatchObject({
				physical: '4',
				reserved: '1',
				defects: 2,
				available: '1'
			});
			await capture(page, info, 'defect-detail');

			await table.getByRole('link', { name: 'Remises pour défaut' }).click();
			const rate = page.getByRole('spinbutton', { name: 'Moyen' });
			await expect(rate).toHaveValue('20');
			await capture(page, info, 'defect-settings');
			await rate.fill('12.5');
			await rate.press('Tab');
			await expect(rate).toHaveValue('20');
			await rate.fill('25');
			await rate.press('Tab');
			await page.getByRole('button', { name: 'Retour', exact: true }).click();
			await expect(page.getByRole('heading', { level: 1 })).toHaveText(/Lampe Alba · Café/);
			await expect(table.getByRole('cell', { name: /45,00\s*€\s*HT/ })).toHaveCount(2);
			await price('80');
			await page.reload();
			await expect(table.getByRole('cell', { name: /60,00\s*€\s*HT/ })).toHaveCount(2);
			await page.getByRole('link', { name: 'Produits finis', exact: true }).click();

			const row = page.getByRole('row').filter({ hasText: 'Café' });
			await expect(page.getByRole('searchbox')).toHaveValue('Alba');
			await row.getByRole('button', { name: 'Mettre à zéro' }).click();
			const blocked = page.getByRole('dialog');
			await expect(blocked.getByRole('alert')).toContainText('défaut');
			await expect(blocked.getByRole('button', { name: 'Mettre à zéro' })).toHaveCount(0);
			await capture(page, info, 'defect-protected');
			await blocked.getByRole('button', { name: 'Fermer' }).first().click();
			await expect(blocked).toHaveCount(0);
			await expect(row.getByRole('button', { name: 'Mettre à zéro' })).toBeFocused();

			const group = page.getByRole('row').filter({ hasText: 'Lampe Alba' }).first();
			await group.getByRole('link', { name: /Afficher les défauts de/ }).press('Enter');
			await expect(page.getByRole('heading', { name: 'Lampe Alba' })).toBeVisible();
			await capture(page, info, 'defect-product');
			await page.getByRole('button', { name: 'Fermer', exact: true }).click();
			await expect(page.getByRole('searchbox')).toHaveValue('Alba');
			await expect(row.getByRole('button', { name: 'Mettre à zéro' })).toBeVisible();
			await group.getByRole('link', { name: /Afficher les défauts de/ }).click();
			await page.getByRole('link', { name: 'Tous les défauts' }).click();
			await expect(page.getByRole('heading', { name: 'Produits avec défaut' })).toBeVisible();
			await capture(page, info, 'defects');
			await page.getByRole('button', { name: 'Fermer', exact: true }).click();
			await expect(page.getByRole('searchbox')).toHaveValue('Alba');
			await expect(row.getByRole('button', { name: 'Mettre à zéro' })).toBeVisible();
			await group.getByRole('link', { name: /Afficher les défauts de/ }).press('Enter');
			await page.getByRole('link', { name: 'Tous les défauts' }).click();
			const alert = page.getByRole('alertdialog');
			const remove = page
				.getByRole('region', { name: 'Produits avec défaut' })
				.getByRole('button', { name: 'Retirer', exact: true })
				.first();
			await remove.press('Enter');
			await expect(alert).toContainText('prix normal');
			await alert.getByRole('button', { name: 'Annuler' }).press('Enter');
			await expect(remove).toBeFocused();
			await expect(page.getByRole('cell', { name: /60,00\s*€\s*HT/ })).toHaveCount(2);
			await remove.click();
			await expect(alert).toContainText('prix normal');
			await capture(page, info, 'defect-removal');
			await alert.getByRole('button', { name: 'Supprimer' }).click();
			await expect(alert).toHaveCount(0);
			expect((await detail()).item).toMatchObject({ physical: '4', defects: 1, available: '2' });

			await page.getByRole('link', { name: /Lampe Alba · Café/ }).click();
			const sell = table.getByRole('button', { name: 'Marquer comme vendu' });
			await sell.press('Enter');
			await expect(alert).toContainText('sortira du stock');
			await capture(page, info, 'defect-sale');
			await alert.getByRole('button', { name: 'Annuler' }).press('Enter');
			await expect(sell).toBeFocused();
			await expect(page.getByRole('spinbutton', { name: 'En stock' })).toHaveValue('4');
			await table.getByRole('button', { name: 'Marquer comme vendu' }).click();
			await alert.getByRole('button', { name: 'Marquer comme vendu' }).click();
			await expect(page.getByRole('spinbutton', { name: 'En stock' })).toHaveValue('3');
			const history = page.getByRole('region', { name: 'Historique des mouvements' });
			await expect(history).toContainText('Vente');
			await expect(history).toContainText('Défaut supprimé');
			expect((await detail()).item).toMatchObject({
				physical: '3',
				reserved: '1',
				defects: 0,
				available: '2'
			});
			await capture(page, info, 'defect-outcome');
		});
	});
}

test('edits one unit inline, keeps workshop scope and distinguishes no price from zero', async ({
	api,
	page
}) => {
	const { price, count, detail, wheat, query } = await stock(api);
	await price('0');
	await count(wheat.id, '1');
	await workshop(api, 'Annexe');
	created(
		await api.POST('/api/stock/defects', {
			params: { query },
			body: { variant_id: wheat.id, description: 'Tache', severity: 'major' }
		})
	);
	await page.goto('/stock?tab=products&defects=all');
	await choose(page, 'Environnement', 'Atelier principal');
	await expect(page.getByRole('cell', { name: /30 %.*—/ })).toBeVisible();
	await page.getByRole('button', { name: 'Ajouter un défaut' }).click();
	const pending = page.locator('[data-pending]');
	await pending.getByRole('combobox', { name: 'Produit' }).click();
	await expect(page.getByRole('option', { name: /Blé/ })).toHaveCount(0);
	await page.getByRole('option', { name: /Café/ }).click();
	await pending.getByRole('textbox').fill('Marque');
	await pending.getByRole('button', { name: 'Valider la ligne' }).click();
	const row = page.getByRole('row').filter({ hasText: 'Café' });
	await expect(row).toContainText(/0,00\s*€\s*HT/);
	const input = row.getByRole('textbox');
	await input.fill('Marque sur le bord');
	await input.press('Tab');
	await row.getByRole('combobox').click();
	await page.getByRole('option', { name: 'Important' }).click();
	await expect(row).toContainText('−30 %');
	await choose(page, 'Environnement', 'Annexe');
	await expect(page.getByRole('textbox', { name: 'Défaut' })).toHaveCount(0);
	await choose(page, 'Environnement', 'Atelier principal');
	await expect(input).toHaveValue('Marque sur le bord');
	expect((await detail()).defects.records).toMatchObject([
		{ description: 'Marque sur le bord', severity: 'major', discounted_price: '0' }
	]);
	await page.getByRole('button', { name: 'Fermer', exact: true }).click();
	await expect(page.getByRole('tab', { name: 'Produits finis' })).toHaveAttribute(
		'aria-selected',
		'true'
	);
	await expect(page.getByRole('link', { name: /Afficher les défauts de/ })).toContainText('2');
});

test('sorts all defective units, edits beyond the first response and refreshes the last page', async ({
	api,
	page
}, info) => {
	test.setTimeout(60_000);
	const { cafe, query, count, detail } = await stock(api);
	created(await api.PATCH('/api/settings', { body: { table_rows_per_page: 25 } }));
	await count(cafe.id, '22');
	for (let i = 1; i <= 21; i++) {
		created(
			await api.POST('/api/stock/defects', {
				params: { query },
				body: {
					variant_id: cafe.id,
					description: 'Trace ' + String(i).padStart(2, '0'),
					severity: 'minor'
				}
			})
		);
	}
	const { defects } = await detail();
	expect(defects.records).toHaveLength(20);
	expect(defects.total).toBe(21);
	await page.goto('/stock/products/' + cafe.id);
	const section = page.getByRole('region', { name: 'Défauts' });
	const inputs = section.getByRole('textbox');
	await expect(inputs).toHaveCount(21);
	await expect(inputs.last()).toHaveValue('Trace 21');
	await section.getByRole('combobox', { name: 'Lignes par page' }).click();
	await page.getByRole('option', { name: '20 par page' }).click();
	await expect(inputs).toHaveCount(20);
	await section.getByTitle('Page suivante').click();
	await expect(inputs).toHaveCount(1);
	await expect(inputs).toHaveValue('Trace 21');
	await inputs.fill('Bord marqué');
	await inputs.press('Tab');
	await expect(page.getByRole('region', { name: 'Historique des mouvements' })).toContainText(
		'Bord marqué'
	);
	await section.getByTitle('Page précédente').click();
	await section.getByRole('button', { name: 'Défaut', exact: true }).click();
	await expect(inputs.first()).toHaveValue('Bord marqué');
	await page.goto('/stock?tab=products&defects=all');
	const list = page.getByRole('region', { name: 'Produits avec défaut' });
	await expect(list.getByRole('textbox')).toHaveCount(20);
	await list.getByTitle('Page suivante').click();
	await expect(list.getByRole('textbox')).toHaveCount(1);
	await expect(list.getByRole('textbox')).toHaveValue('Bord marqué');
	await capture(page, info, 'defect-next-page');
	await list.getByRole('button', { name: 'Retirer', exact: true }).click();
	await page.getByRole('alertdialog').getByRole('button', { name: 'Supprimer' }).click();
	await expect(list.getByRole('textbox')).toHaveCount(20);
	expect((await detail()).defects.total).toBe(20);
});
