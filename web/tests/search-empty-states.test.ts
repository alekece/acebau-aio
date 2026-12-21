import { seed } from './seed.js';
import { expect, test } from './services.js';

const lists = [
	{
		name: 'machines',
		path: '/machines?tab=machines',
		empty: "Aucune machine pour l'instant",
		firstAction: 'Nouvelle machine',
		row: 'Gauche'
	},
	{
		name: 'suppliers',
		path: '/components?tab=suppliers',
		empty: "Aucun fournisseur pour l'instant",
		firstAction: 'Nouveau fournisseur',
		row: 'Plastiques Martin'
	},
	{
		name: 'products',
		path: '/products',
		empty: "Aucun produit pour l'instant",
		firstAction: 'Nouveau produit',
		row: 'Lampe Littoral Lampe Galet'
	}
];

for (const list of lists) {
	test(`recovers from a search with no matching ${list.name}`, async ({ page, services }) => {
		await page.goto(list.path);

		const search = page.getByRole('searchbox');
		const table = page.getByRole('table');
		const empty = table.getByText(list.empty, { exact: true });
		const noResults = table.getByText('Aucun résultat', { exact: true });
		const clear = table.getByRole('button', { name: 'Effacer la recherche' });

		await search.fill('introuvable');
		await expect(empty).toBeVisible();
		await expect(noResults).toHaveCount(0);
		await expect(clear).toHaveCount(0);
		await expect(page.getByRole('button', { name: list.firstAction })).toBeVisible();

		await seed(services.apiUrl);
		await page.reload();

		const item = table.getByRole('link', { name: list.row, exact: true });
		await expect(item).toBeVisible();
		await search.fill('introuvable');

		await expect(noResults).toBeVisible();
		await expect(empty).toHaveCount(0);
		await clear.press('Enter');

		await expect(search).toHaveValue('');
		await expect(search).toBeFocused();
		await expect(item).toBeVisible();
		await expect(noResults).toHaveCount(0);
	});
}
