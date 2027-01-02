import { created, upload } from './seed.js';
import { expect, test } from './services.js';

const screens = {
	fr: {
		tabbed: [
			['/machines', 'Parc', ['Machines', 'Modèles', 'Environnements']],
			['/components', 'Composants', ['Pièces imprimées', 'Matériaux', 'Filaments', 'Fournisseurs']],
			[
				'/stock',
				'Stock',
				['Vue d’ensemble', 'Filaments', 'Composants', 'Pièces imprimées', 'Produits finis']
			],
			['/settings', 'Paramètres', ['Référentiels', 'Produits', 'Machines', 'Affichage']]
		],
		lists: [
			['/products', 'Produits'],
			['/files', 'Bibliothèque de fichiers']
		]
	},
	en: {
		tabbed: [
			['/machines', 'Fleet', ['Machines', 'Models', 'Environments']],
			['/components', 'Components', ['Printed pieces', 'Materials', 'Filaments', 'Suppliers']],
			[
				'/stock',
				'Stock',
				['Overview', 'Filaments', 'Components', 'Printed pieces', 'Finished products']
			],
			['/settings', 'Settings', ['Referentials', 'Products', 'Machines', 'Display']]
		],
		lists: [
			['/products', 'Products'],
			['/files', 'File library']
		]
	}
} as const;

for (const [locale, { tabbed, lists }] of Object.entries(screens)) {
	test(`exposes one main landmark and a page heading in ${locale}`, async ({ page, api }) => {
		await page.addInitScript((value) => localStorage.setItem('PARAGLIDE_LOCALE', value), locale);
		const main = page.getByRole('main');
		const headings = main.getByRole('heading', { level: 1 });

		for (const [path, title, tabs] of tabbed) {
			await page.goto(path);
			await expect(main).toHaveCount(1);
			for (const tab of tabs) {
				const trigger = main.getByRole('tab', { name: tab, exact: true });
				await trigger.click();
				await expect(trigger).toHaveAttribute('aria-selected', 'true');
				await expect(headings).toHaveCount(1);
				await expect(headings).toHaveAccessibleName(`${title} — ${tab}`);
			}
		}

		const product = created(
			await api.POST('/api/products', {
				body: { category: { name: 'Lamp' }, collection: { name: 'Orbit' } }
			})
		);
		const supplier = created(await api.POST('/api/suppliers', { body: { name: 'Bolt Lab' } }));
		const environment = created(
			await api.POST('/api/environments', {
				body: {
					name: 'Lodge',
					electricity_price: '0.25',
					labour_rate: '30',
					usage: '0.5',
					fixed_costs: '1200'
				}
			})
		);
		const version = created(
			await api.POST('/api/products/{product_id}/versions', {
				params: { path: { product_id: product.id } },
				body: { environment_id: environment.id, labour_time: '0' }
			})
		);
		const variant = created(
			await api.POST('/api/products/{product_id}/versions/{product_version_id}/variants', {
				params: { path: { product_id: product.id, product_version_id: version.id } },
				body: { values: [] }
			})
		);
		const file = await upload(api, 'orbit.pdf', 'workshop file');

		for (const [path, title] of [
			...lists,
			[`/products/${product.id}`, 'Lamp Orbit'],
			[`/products/${product.id}/versions/${version.id}/variants/${variant.id}`, variant.sku],
			[`/components/suppliers/${supplier.id}`, 'Bolt Lab'],
			[`/machines/environments/${environment.id}`, 'Lodge'],
			[`/files/${file}`, 'orbit.pdf']
		]) {
			await page.goto(path);
			await expect(main).toHaveCount(1);
			await expect(headings).toHaveCount(1);
			await expect(headings).toHaveAccessibleName(title);
		}
	});
}

test('keeps one main landmark when a product or variant cannot be loaded', async ({ page }) => {
	const main = page.getByRole('main');

	for (const path of ['/products/1', '/products/1/versions/1/variants/1']) {
		await page.goto(path);
		await expect(main.getByText("Cet élément n'existe plus.", { exact: true })).toBeVisible();
		await expect(main).toHaveCount(1);
	}
});
