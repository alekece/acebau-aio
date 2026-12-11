import type { Page } from '@playwright/test';

import { expect, test } from './coverage.js';
import { FakeApi } from './fake-api.js';

function vocabularies(page: Page) {
	return page.getByRole('group', { name: 'Vocabulaires' });
}

function rows(page: Page) {
	return page.getByRole('table').first().getByRole('row');
}

/** The row of the term at `index` of the shown vocabulary, ordered by name. */
function row(page: Page, index: number) {
	return rows(page).nth(index + 1);
}

async function open(page: Page, api: FakeApi) {
	await api.install(page);
	await page.goto('/settings');
}

test('adds a collection, renames a material category and deletes a collection', async ({
	page
}) => {
	const api = new FakeApi([], [], [], [], {
		collection: [{ name: 'Vela', code: 'VEL', uses: ['Lampe Vela', 'Applique Vela'] }],
		material_category: [{ name: 'Électrique', uses: ['Câble textile', 'Douille E27'] }]
	});

	await open(page, api);
	await expect(vocabularies(page)).toContainText('Collections 1 valeur');
	await expect(vocabularies(page)).toContainText('Catégories de matériau 1 valeur');

	await page.getByRole('table').first().getByRole('button', { name: 'Nouvelle valeur' }).click();
	await page.locator('#entry-new-name').fill('Lumen');
	await page.getByRole('button', { name: 'Valider la ligne' }).click();

	await expect(row(page, 0).getByLabel('Code')).toHaveValue('LUM');
	await expect(vocabularies(page)).toContainText('Collections 2 valeurs');

	await vocabularies(page)
		.getByRole('button', { name: /Catégories de matériau/ })
		.click();
	await expect(row(page, 0).getByLabel('Nom')).toHaveValue('Électrique');
	await row(page, 0).getByLabel('Nom').fill('Électricité');
	await row(page, 0).getByLabel('Nom').press('Tab');

	await expect.poll(() => api.listTerms('material_category')[0].name).toBe('Électricité');
	await expect(row(page, 0).getByRole('cell').nth(1)).toHaveText('2');

	await vocabularies(page)
		.getByRole('button', { name: /Collections/ })
		.click();
	await expect(row(page, 1).getByLabel('Nom')).toHaveValue('Vela');
	await row(page, 1).getByRole('button', { name: 'Retirer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('Lampe Vela');
	await expect(confirmation).toContainText('Applique Vela');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(vocabularies(page)).toContainText('Collections 1 valeur');
	expect(api.listTerms('collection').map((value) => value.name)).toEqual(['Lumen']);
});

test('shows why a code is refused', async ({ page }) => {
	const api = new FakeApi([], [], [], [], {
		product_category: [
			{ name: 'Lampe', code: 'LAM' },
			{ name: 'Suspension', code: 'SUS' }
		]
	});

	await open(page, api);
	await vocabularies(page)
		.getByRole('button', { name: /Catégories de produit/ })
		.click();

	const code = row(page, 1).getByLabel('Code');

	await code.fill('lam');
	await code.press('Tab');

	await expect(row(page, 1)).toContainText(
		'Ce code est déjà utilisé dans cette liste ; choisissez-en un autre.'
	);
	await expect(code).toHaveValue('LAM');
	expect(api.listTerms('product_category')[1].code).toBe('SUS');

	await page.getByRole('table').first().getByRole('button', { name: 'Nouvelle valeur' }).click();
	await page.locator('#entry-new-name').fill('Lampe');
	await page.getByRole('button', { name: 'Valider la ligne' }).click();

	await expect(rows(page).last()).toContainText(
		'Ce nom est déjà utilisé ; choisissez-en un autre.'
	);
	expect(api.listTerms('product_category')).toHaveLength(2);
});
