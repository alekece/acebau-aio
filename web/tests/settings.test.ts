import type { Page } from '@playwright/test';

import { expect, test } from './coverage.js';
import { FakeApi } from './fake-api.js';

function lists(page: Page) {
	return page.getByRole('group', { name: 'Listes' });
}

function rows(page: Page) {
	return page.getByRole('table').first().getByRole('row');
}

/** The row of the value at `index` of the shown list, ordered by name. */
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
	await expect(lists(page)).toContainText('Collections 1 valeur');
	await expect(lists(page)).toContainText('Catégories de matériau 1 valeur');

	await page.getByRole('table').first().getByRole('button', { name: 'Nouvelle valeur' }).click();
	await page.locator('#entry-new-name').fill('Lumen');
	await page.getByRole('button', { name: 'Valider la ligne' }).click();

	await expect(row(page, 0).getByLabel('Code')).toHaveValue('LUM');
	await expect(lists(page)).toContainText('Collections 2 valeurs');

	await lists(page)
		.getByRole('button', { name: /Catégories de matériau/ })
		.click();
	await expect(row(page, 0).getByLabel('Nom')).toHaveValue('Électrique');
	await row(page, 0).getByLabel('Nom').fill('Électricité');
	await row(page, 0).getByLabel('Nom').press('Tab');

	await expect.poll(() => api.listValues('material_category')[0].name).toBe('Électricité');
	await expect(row(page, 0).getByRole('cell').nth(1)).toHaveText('2');

	await lists(page)
		.getByRole('button', { name: /Collections/ })
		.click();
	await expect(row(page, 1).getByLabel('Nom')).toHaveValue('Vela');
	await row(page, 1).getByRole('button', { name: 'Retirer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('Lampe Vela');
	await expect(confirmation).toContainText('Applique Vela');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(lists(page)).toContainText('Collections 1 valeur');
	expect(api.listValues('collection').map((value) => value.name)).toEqual(['Lumen']);
});

test('shows why a code is refused', async ({ page }) => {
	const api = new FakeApi([], [], [], [], {
		product_category: [
			{ name: 'Lampe', code: 'LAM' },
			{ name: 'Suspension', code: 'SUS' }
		]
	});

	await open(page, api);
	await lists(page)
		.getByRole('button', { name: /Catégories de produit/ })
		.click();

	const code = row(page, 1).getByLabel('Code');

	await code.fill('lam');
	await code.press('Tab');

	await expect(row(page, 1)).toContainText(
		'Ce code est déjà utilisé dans cette liste ; choisissez-en un autre.'
	);
	await expect(code).toHaveValue('LAM');
	expect(api.listValues('product_category')[1].code).toBe('SUS');

	await page.getByRole('table').first().getByRole('button', { name: 'Nouvelle valeur' }).click();
	await page.locator('#entry-new-name').fill('Lampe');
	await page.getByRole('button', { name: 'Valider la ligne' }).click();

	await expect(rows(page).last()).toContainText(
		'Ce nom est déjà utilisé ; choisissez-en un autre.'
	);
	expect(api.listValues('product_category')).toHaveLength(2);
});

function attributes(page: Page) {
	return page.getByRole('group', { name: 'Attributs' });
}

/** The row of the value at `index` of the shown attribute, in order. */
function attributeValue(page: Page, index: number) {
	return page
		.getByRole('table')
		.nth(1)
		.getByRole('row')
		.nth(index + 1);
}

async function addAttributeValue(page: Page, name: string) {
	await page.getByRole('table').nth(1).getByRole('button', { name: 'Nouvelle valeur' }).click();
	await page.locator('#attribute-value-new-name').fill(name);
	await page.getByRole('button', { name: 'Valider la ligne' }).click();
}

test('creates a colour attribute, shades a value and deletes another', async ({ page }) => {
	const api = new FakeApi();

	await open(page, api);
	await page.getByRole('button', { name: 'Nouvel attribut' }).click();

	const dialog = page.getByRole('dialog');

	await dialog.getByLabel('Nom').fill('Couleur');
	await dialog.getByLabel('Type').click();
	await page.getByRole('option', { name: 'Couleur' }).click();
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(attributes(page)).toContainText('Couleur');
	await expect(page.locator('#attribute-kind')).toHaveText('Couleur');
	await expect(page.locator('#attribute-kind')).not.toHaveRole('combobox');

	await addAttributeValue(page, 'Café');
	await expect(attributeValue(page, 0).getByLabel('Code')).toHaveValue('CA');
	await addAttributeValue(page, 'Lin');
	await expect(attributeValue(page, 1).getByLabel('Code')).toHaveValue('LI');

	await attributeValue(page, 0).getByLabel('Couleur de la valeur').fill('#8b5a2b');
	await expect.poll(() => api.attributes[0].values[0].shade).toBe('#8b5a2b');

	await attributeValue(page, 1).getByRole('button', { name: 'Retirer' }).click();
	await page.getByRole('alertdialog').getByRole('button', { name: 'Supprimer' }).click();

	await expect(attributeValue(page, 1)).not.toContainText('Lin');
	expect(api.attributes[0].values.map((value) => value.name)).toEqual(['Café']);
	await expect(attributeValue(page, 0).getByLabel('Couleur de la valeur')).toHaveValue('#8b5a2b');
});

test('shows why an attribute change is refused', async ({ page }) => {
	const api = new FakeApi([], [], [], [], {}, [
		{ name: 'Finition', kind: 'text', values: [{ name: 'Mat' }] },
		{
			name: 'Taille',
			kind: 'text',
			values: [
				{ name: 'Petit', code: 'S' },
				{ name: 'Moyen', code: 'M' }
			]
		}
	]);

	await open(page, api);
	await attributes(page)
		.getByRole('button', { name: /Taille/ })
		.click();

	const code = attributeValue(page, 1).getByLabel('Code');

	await code.fill('s');
	await code.press('Tab');

	await expect(attributeValue(page, 1)).toContainText('Ce code est déjà utilisé');
	await expect(code).toHaveValue('S');
	expect(api.attributes[1].values[1].code).toBe('M');

	const name = page.locator('#attribute-name');

	await name.fill('Finition');
	await name.press('Tab');

	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	await expect(name).toHaveValue('Finition');
	expect(api.attributes[1].name).toBe('Taille');
});

test('keeps showing an attribute renamed past another', async ({ page }) => {
	const api = new FakeApi([], [], [], [], {}, [
		{ name: 'Finition', kind: 'text', values: [{ name: 'Mat' }] },
		{ name: 'Taille', kind: 'text', values: [{ name: 'Petit' }] }
	]);

	await open(page, api);

	const name = page.locator('#attribute-name');

	await name.fill('Volume');
	await name.press('Tab');

	await expect.poll(() => api.attributes.map((attribute) => attribute.name)).toContain('Volume');
	await expect(name).toHaveValue('Volume');
	await expect(attributeValue(page, 0).getByLabel('Valeur', { exact: true })).toHaveValue('Mat');
});
