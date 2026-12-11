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

test('keeps the theme and language in the browser and the page sizes and units in the API', async ({
	page
}) => {
	const suppliers = Array.from({ length: 30 }, (_, index) => ({
		name: `Fournisseur ${String(index + 1).padStart(2, '0')}`
	}));
	const model = {
		brand: 'Bambu Lab',
		name: 'P1S',
		power_consumption: '1100',
		average_lifetime: '78840000',
		maintenance_cost: '55'
	};
	const api = new FakeApi([], [model], [], suppliers);

	await api.install(page);
	await page.goto('/settings?tab=display');

	await page.locator('#theme').click();
	await page.getByRole('option', { name: 'Sombre' }).click();
	await expect(page.locator('html')).toHaveClass(/dark/);

	await page.locator('#language').click();
	await page.getByRole('option', { name: 'English' }).click();
	await expect(page.getByRole('tab', { name: 'Display' })).toBeVisible();

	await page.locator('#page-size').fill('25');
	await page.locator('#page-size').blur();
	await page.locator('#unit-power_unit').click();
	await page.getByRole('option', { name: 'kW' }).click();
	await expect.poll(() => api.settings).toMatchObject({ list_rows_per_page: 25, power_unit: 'kW' });

	await page.reload();
	await expect(page.locator('html')).toHaveClass(/dark/);
	await expect(page.getByRole('tab', { name: 'Display' })).toBeVisible();
	await expect(page.locator('#page-size')).toHaveValue('25');

	await page.goto('/components?tab=suppliers');
	await expect(
		page
			.getByRole('tabpanel')
			.getByRole('row')
			.filter({ hasNot: page.getByRole('columnheader') })
	).toHaveCount(25);

	await page.goto('/machines/models/1');
	await expect(page.locator('#model-power')).toHaveValue('1.1');
});

test('refuses a page size that is not a whole number above 0', async ({ page }) => {
	const api = new FakeApi();

	await api.install(page);
	await page.goto('/settings?tab=display');

	await page.locator('#page-size').fill('0');
	await page.locator('#page-size').blur();

	await expect(page.getByRole('img', { name: "Échec de l'enregistrement" })).toBeVisible();
	expect(api.settings.list_rows_per_page).toBe(15);
});

test('shows a table inside a page by the nested page size, and a recipe whole', async ({
	page
}) => {
	const environment = {
		name: 'Local Lorient',
		electricity_price: '0.21',
		usage: '0.35',
		fixed_costs: '5400',
		labour_rate: '20'
	};
	const model = {
		brand: 'Bambu Lab',
		name: 'P1S',
		power_consumption: '110',
		average_lifetime: '78840000',
		maintenance_cost: '55'
	};
	const machines = ['Atlas', 'Borée', 'Céphée'].map((nickname) => ({
		nickname,
		machine_model_id: 1,
		environment_id: 1,
		purchase_price: '549',
		additional_parts: '45',
		nozzle_diameter: '400',
		purchase_date: null,
		printed_time: '0'
	}));
	const api = new FakeApi([environment], [model], machines);

	api.settings.table_rows_per_page = 2;
	await api.install(page);

	await page.goto('/machines/models/1');
	await expect(page.getByRole('cell', { name: 'Borée' })).toBeVisible();
	await expect(page.getByRole('cell', { name: 'Céphée' })).toBeHidden();

	await page.goto('/products/lampe-ondra/OND-LAM-M-CA');
	// Every line of the recipe, three pieces, three materials and a packaging, on one page.
	await expect(page.locator('[id^="line-"][id$="-element"]')).toHaveCount(7);
});
