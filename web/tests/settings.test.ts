import type { Page } from '@playwright/test';

import { expect, test } from './coverage.js';
import { FakeApi } from './fake-api.js';

function vocabularies(page: Page) {
	return page.getByRole('group', { name: 'Vocabulaires' });
}

function rows(page: Page) {
	return page.getByRole('table').first().getByRole('row');
}

/** The row of the value at `index` of the shown vocabulary, in order. */
function row(page: Page, index: number) {
	return rows(page).nth(index + 1);
}

async function open(page: Page, api: FakeApi) {
	await api.install(page);
	await page.goto('/settings');
}

test('adds a collection, renames a material category and deletes an unused collection', async ({
	page
}) => {
	const api = new FakeApi(
		[],
		[],
		[],
		[],
		{ collection: [{ name: 'Vela', code: 'VEL' }] },
		[],
		[],
		[
			{ name: 'Câble textile', unit: 'metre', category: { name: 'Électrique' } },
			{ name: 'Douille E27', unit: 'piece', category: { name: 'Électrique' } }
		]
	);

	await open(page, api);
	await expect(vocabularies(page)).toContainText('Collections 1 valeur');
	await expect(vocabularies(page)).toContainText('Catégories de matériau 1 valeur');

	await page.getByRole('table').first().getByRole('button', { name: 'Nouvelle valeur' }).click();
	await page.locator('#entry-new-name').fill('Lumen');
	await page.getByRole('button', { name: 'Valider la ligne' }).click();

	await expect(row(page, 1).getByLabel('Code')).toHaveValue('LUM');
	await expect(vocabularies(page)).toContainText('Collections 2 valeurs');

	await vocabularies(page)
		.getByRole('button', { name: /Catégories de matériau/ })
		.click();
	await expect(row(page, 0).getByLabel('Nom')).toHaveValue('Électrique');
	await row(page, 0).getByLabel('Nom').fill('Électricité');
	await row(page, 0).getByLabel('Nom').press('Tab');

	await expect.poll(() => api.entries('material_category')[0].name).toBe('Électricité');
	await expect(row(page, 0).getByRole('cell').nth(1)).toHaveText('2');

	await vocabularies(page)
		.getByRole('button', { name: /Collections/ })
		.click();
	await expect(row(page, 0).getByLabel('Nom')).toHaveValue('Vela');
	await row(page, 0).getByRole('button', { name: 'Retirer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('La suppression est définitive.');
	await expect(confirmation.getByRole('table')).toHaveCount(0);
	await expect(confirmation.getByLabel('Remplacer par')).toHaveCount(0);
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(vocabularies(page)).toContainText('Collections 1 valeur');
	expect(api.entries('collection').map((value) => value.name)).toEqual(['Lumen']);
});

test('moves the materials of a deleted category to a new one typed in its place', async ({
	page
}) => {
	const api = new FakeApi(
		[],
		[],
		[],
		[],
		{},
		[],
		[],
		[{ name: 'Câble textile', unit: 'metre', category: { name: 'Électrique' } }]
	);
	const confirmation = page.getByRole('alertdialog');

	await open(page, api);
	await vocabularies(page)
		.getByRole('button', { name: /Catégories de matériau/ })
		.click();
	await row(page, 0).getByRole('button', { name: 'Retirer' }).click();

	// The replacement is optional, so the deletion can go ahead without one.
	await expect(confirmation.getByLabel('Remplacer par')).toHaveText('Aucun remplacement');
	await expect(confirmation.getByRole('button', { name: 'Supprimer' })).toBeEnabled();
	await confirmation.getByLabel('Remplacer par').click();
	await page.getByPlaceholder('Rechercher').fill('Éclairage');
	await page.getByRole('option', { name: 'Créer « Éclairage »' }).click();
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(confirmation).toBeHidden();

	const [lighting] = api.entries('material_category');

	expect(lighting.name).toBe('Éclairage');
	expect(api.materials[0].category_id).toBe(lighting.id);
});

test('deletes a used product category, moving its products to the replacement chosen', async ({
	page
}) => {
	const api = new FakeApi(
		[],
		[],
		[],
		[],
		{
			product_category: [{ name: 'Lampe' }, { name: 'Suspension' }, { name: 'Applique' }],
			collection: [{ name: 'Borea' }]
		},
		[],
		[],
		[],
		[
			{ category: 'Lampe', collection: 'Borea', name: 'Sol' },
			{ category: 'Suspension', collection: 'Borea', name: 'Sol' },
			{ category: 'Suspension', collection: 'Borea', name: 'Iris' }
		]
	);

	await open(page, api);
	await vocabularies(page)
		.getByRole('button', { name: /Catégories de produit/ })
		.click();
	await expect(row(page, 1).getByRole('cell').nth(2)).toHaveText('2');
	await row(page, 1).getByRole('button', { name: 'Retirer' }).click();

	const confirmation = page.getByRole('alertdialog');
	const remove = confirmation.getByRole('button', { name: 'Supprimer' });
	const sol = confirmation.getByRole('row', { name: /Suspension Borea Sol/ });

	await expect(confirmation.getByRole('row', { name: /Suspension Borea Iris/ })).toBeVisible();
	await expect(sol.getByRole('link')).not.toHaveClass(/line-through/);
	await expect(confirmation.getByLabel('Remplacer par')).toHaveText('Choisir un remplaçant');
	await expect(confirmation.getByLabel('Remplacer par')).toHaveAttribute('aria-required', 'true');
	await expect(remove).toBeDisabled();

	// Lampe Borea Sol exists already: the API refuses, and the confirmation shows the product in red with why.
	await confirmation.getByLabel('Remplacer par').click();
	await expect(page.getByRole('option')).toHaveText(['Lampe', 'Applique']);
	await page.getByRole('option', { name: 'Lampe' }).click();
	await expect(confirmation.getByLabel('Remplacer par')).toHaveText('Lampe');
	await remove.click();
	await expect(confirmation.getByRole('alert')).toHaveText(
		"Les éléments en rouge existent déjà chez le remplaçant : supprimez-les d'un côté ou choisissez un autre remplaçant."
	);
	await expect(sol.getByRole('link')).toHaveClass(/text-destructive/);
	expect(api.entries('product_category')).toHaveLength(3);

	await confirmation.getByLabel('Remplacer par').click();
	await page.getByRole('option', { name: 'Applique' }).click();
	await expect(confirmation.getByRole('alert')).toHaveCount(0);
	await remove.click();
	await expect(confirmation).toBeHidden();
	await expect(vocabularies(page)).toContainText('Catégories de produit 2 valeurs');
	await expect(row(page, 1).getByRole('cell').nth(2)).toHaveText('2');

	await page.goto('/products');

	const products = page.getByRole('table');

	await expect(products).toContainText('Applique Borea Iris');
	await expect(products).toContainText('Applique Borea Sol');
	await expect(products).toContainText('Lampe Borea Sol');
	await expect(products).not.toContainText('Suspension');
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
	expect(api.entries('product_category')[1].code).toBe('SUS');

	await page.getByRole('table').first().getByRole('button', { name: 'Nouvelle valeur' }).click();
	await page.locator('#entry-new-name').fill('Lampe');
	await page.getByRole('button', { name: 'Valider la ligne' }).click();

	await expect(rows(page).last()).toContainText(
		'Ce nom est déjà utilisé ; choisissez-en un autre.'
	);
	expect(api.entries('product_category')).toHaveLength(2);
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
	await addAttributeValue(page, 'Bleu ciel');
	await expect(attributeValue(page, 1).getByLabel('Code')).toHaveValue('BLCI');
	await expect(attributes(page)).toContainText('Couleur · 2 valeurs');
	expect(api.referentials[0].entries.map((entry) => entry.shade)).toEqual([null, null]);

	await attributeValue(page, 0).getByLabel('Couleur de la valeur').fill('#8b5a2b');
	await expect.poll(() => api.referentials[0].entries[0].shade).toBe('#8b5a2b');

	await attributeValue(page, 1).getByRole('button', { name: 'Retirer' }).click();
	await page.getByRole('alertdialog').getByRole('button', { name: 'Supprimer' }).click();

	await expect(attributeValue(page, 1)).not.toContainText('Bleu ciel');
	expect(api.referentials[0].entries.map((entry) => entry.name)).toEqual(['Café']);
	await expect(attributeValue(page, 0).getByLabel('Couleur de la valeur')).toHaveValue('#8b5a2b');

	await attributeValue(page, 0).getByRole('button', { name: 'Effacer la couleur' }).click();
	await expect.poll(() => api.referentials[0].entries[0].shade).toBeNull();
	await expect(
		attributeValue(page, 0).getByRole('button', { name: 'Effacer la couleur' })
	).toBeHidden();

	await attributes(page).getByRole('button', { name: 'Supprimer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation.getByRole('row', { name: /Café/ })).toBeVisible();
	await expect(confirmation.getByLabel('Remplacer par')).toHaveCount(0);
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(page.getByText("Aucun attribut pour l'instant")).toBeVisible();
	expect(api.referentials).toEqual([]);
});

test('deleting a value or an attribute lists the variants and options deleted with it', async ({
	page
}) => {
	const api = new FakeApi(
		[],
		[],
		[],
		[],
		{},
		[
			{ name: 'Taille', shape: 'code', entries: [{ name: 'M' }, { name: 'L' }] },
			{ name: 'Teinte', shape: 'code', entries: [{ name: 'Sable' }, { name: 'Ardoise' }] }
		],
		[],
		[],
		[
			{
				category: 'Lampe',
				collection: 'Borea',
				prices: ['120'],
				options: [
					{ attribute: 'Taille', values: ['M', 'L'] },
					{ attribute: 'Teinte', values: ['Sable', 'Ardoise'] }
				],
				variants: [
					['M', 'Sable'],
					['L', 'Sable'],
					['M', 'Ardoise']
				]
			}
		]
	);
	const confirmation = page.getByRole('alertdialog');

	await open(page, api);
	await attributes(page)
		.getByRole('button', { name: /^Teinte/ })
		.click();
	await attributeValue(page, 0).getByRole('button', { name: 'Retirer' }).click();
	for (const label of ['BOR-LAM-M-SA', 'BOR-LAM-L-SA']) {
		await expect(
			confirmation.getByRole('row', { name: new RegExp(label) }).getByRole('link')
		).toHaveClass(/line-through/);
	}
	await expect(confirmation).not.toContainText('BOR-LAM-M-AR');
	await expect(
		confirmation.getByRole('row', { name: /Lampe Borea v1 · Teinte/ }).getByRole('link')
	).not.toHaveClass(/line-through/);
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(confirmation).toBeHidden();
	expect(api.variants.map((variant) => variant.sku)).toEqual(['BOR-LAM-M-AR']);

	await attributes(page).getByRole('button', { name: 'Supprimer' }).first().click();
	await expect(confirmation).toContainText('Supprimer Taille ?');
	for (const name of ['M', 'L', 'Lampe Borea v1 · Taille']) {
		await expect(confirmation.getByRole('link', { name, exact: true })).toBeVisible();
	}
	await expect(confirmation.getByLabel('Remplacer par')).toHaveCount(0);
	await confirmation
		.getByRole('button', { name: 'Voir ce que Lampe Borea v1 · Taille emporte' })
		.click();
	await expect(confirmation.getByRole('link', { name: 'BOR-LAM-M-AR' })).toBeVisible();
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(confirmation).toBeHidden();

	await page.goto('/products/1');
	await expect(page.locator('#option-0-name')).toHaveValue('Teinte');
	await expect(page.locator('#option-0-values')).toHaveText('Ardoise');
	await expect(page.locator('#option-1-name')).toHaveCount(0);
	await expect(page.getByText('Aucune variante')).toBeVisible();
});

test('refuses a value replacement making two variants alike, and a collection deletion without a replacement', async ({
	page
}) => {
	const api = new FakeApi(
		[],
		[],
		[],
		[],
		{ collection: [{ name: 'Borea' }, { name: 'Vela' }] },
		[{ name: 'Taille', shape: 'code', entries: [{ name: 'M' }, { name: 'L' }, { name: 'XL' }] }],
		[],
		[],
		[
			{
				category: 'Lampe',
				collection: 'Borea',
				prices: ['120'],
				options: [{ attribute: 'Taille', values: ['M', 'L', 'XL'] }],
				variants: [['M'], ['L']]
			}
		]
	);
	const confirmation = page.getByRole('alertdialog');
	const remove = confirmation.getByRole('button', { name: 'Supprimer' });

	await open(page, api);
	await attributeValue(page, 0).getByRole('button', { name: 'Retirer' }).click();
	await confirmation.getByLabel('Remplacer par').click();
	await expect(page.getByRole('option')).toHaveText(['Aucun remplacement', 'L', 'XL']);
	await page.getByRole('option', { name: 'L', exact: true }).click();
	await remove.click();
	await expect(confirmation.getByRole('alert')).toHaveText(
		"Les éléments en rouge existent déjà chez le remplaçant : supprimez-les d'un côté ou choisissez un autre remplaçant."
	);
	await expect(confirmation.getByRole('row', { name: /BOR-LAM-M/ }).getByRole('link')).toHaveClass(
		/text-destructive/
	);
	expect(api.variants).toHaveLength(2);

	await confirmation.getByLabel('Remplacer par').click();
	await page.getByRole('option', { name: 'XL' }).click();
	await remove.click();
	await expect(confirmation).toBeHidden();
	expect(api.variants.map((variant) => variant.values[0].value_id)).toEqual(
		['XL', 'L'].map((name) => api.referentials[0].entries.find((entry) => entry.name === name)!.id)
	);

	await row(page, 0).getByRole('button', { name: 'Retirer' }).click();
	await expect(
		confirmation.getByRole('row', { name: /Lampe Borea/ }).getByRole('link')
	).not.toHaveClass(/line-through/);
	await expect(remove).toBeDisabled();
	await confirmation.getByLabel('Remplacer par').click();
	await expect(page.getByRole('option')).toHaveText(['Vela']);
	await page.keyboard.press('Escape');
	await confirmation.getByRole('button', { name: 'Annuler' }).click();
	expect(api.products).toHaveLength(1);

	// With Vela gone, a new collection typed in the field takes Borea's place in the product.
	await row(page, 1).getByRole('button', { name: 'Retirer' }).click();
	await remove.click();
	await expect(confirmation).toBeHidden();
	await row(page, 0).getByRole('button', { name: 'Retirer' }).click();
	await expect(remove).toBeDisabled();
	await confirmation.getByLabel('Remplacer par').click();
	await page.getByPlaceholder('Rechercher').fill('Nova');
	await page.getByRole('option', { name: 'Créer « Nova »' }).click();
	await expect(confirmation.getByLabel('Remplacer par')).toHaveText('Nova');
	await remove.click();
	await expect(confirmation).toBeHidden();
	const nova = api.entries('collection').find((entry) => entry.name === 'Nova')!;
	expect(api.entries('collection').map((entry) => entry.name)).toEqual(['Nova']);
	expect(api.products[0].collection_id).toBe(nova.id);
});

test('shows why an attribute change is refused', async ({ page }) => {
	const api = new FakeApi([], [], [], [], {}, [
		{ name: 'Finition', shape: 'code', entries: [{ name: 'Mat' }] },
		{
			name: 'Taille',
			shape: 'code',
			entries: [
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
	expect(api.referentials[1].entries[1].code).toBe('M');

	const name = page.locator('#attribute-name');

	await name.fill('Finition');
	await name.press('Tab');

	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	await expect(name).toHaveValue('Finition');
	expect(api.referentials[1].name).toBe('Taille');
});

test('keeps showing an attribute renamed past another', async ({ page }) => {
	const api = new FakeApi([], [], [], [], {}, [
		{ name: 'Finition', shape: 'code', entries: [{ name: 'Mat' }] },
		{ name: 'Taille', shape: 'code', entries: [{ name: 'Petit' }] }
	]);

	await open(page, api);

	const name = page.locator('#attribute-name');

	await name.fill('Volume');
	await name.press('Tab');

	await expect
		.poll(() => api.referentials.map((referential) => referential.name))
		.toContain('Volume');
	await expect(name).toHaveValue('Volume');
	await expect(attributeValue(page, 0).getByLabel('Valeur', { exact: true })).toHaveValue('Mat');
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
	const api = new FakeApi(
		[environment],
		[model],
		machines,
		[],
		{},
		[],
		[],
		['Douille E14', 'Domino 4 entrées', 'Carton 30×20×20'].map((name) => ({
			name,
			unit: 'piece' as const
		})),
		[{ category: 'Lampe', collection: 'Nuvo', prices: ['80'], variants: [[]] }]
	);

	api.settings.table_rows_per_page = 2;
	await api.install(page);

	await page.goto('/machines/models/1');
	await expect(page.getByRole('cell', { name: 'Borée' })).toBeVisible();
	await expect(page.getByRole('cell', { name: 'Céphée' })).toBeHidden();

	await page.goto('/products/1/versions/1/variants/1');
	for (const material of ['Douille E14', 'Domino 4 entrées', 'Carton 30×20×20']) {
		await page.getByRole('button', { name: 'Nouvel élément' }).click();
		await page.locator('#line-new-element').click();
		await page.getByRole('option', { name: material }).click();
		await page.locator('#line-new-quantity').fill('1');
		await page.getByRole('button', { name: 'Valider la ligne' }).click();
	}
	// Every line of the recipe on one page.
	await expect(page.locator('[id^="line-"][id$="-element"]')).toHaveCount(3);
});

test('keeps the products settings in the API and shows the SKU the pattern makes', async ({
	page
}) => {
	const api = new FakeApi(
		[],
		[],
		[],
		[],
		{},
		[
			{ name: 'Taille', shape: 'code', entries: [{ name: 'M' }] },
			{ name: 'Couleur', shape: 'colour', entries: [{ name: 'Café', shade: '#6f4e37' }] }
		],
		[],
		[],
		[
			{
				category: 'Lampe',
				collection: 'Nuvo',
				name: 'Lupa',
				prices: ['80'],
				options: [
					{ attribute: 'Taille', values: ['M'] },
					{ attribute: 'Couleur', values: ['Café'] }
				],
				variants: [['M', 'Café']]
			}
		]
	);

	await api.install(page);
	await page.goto('/settings?tab=products');
	await expect(page.locator('#sku-example')).toHaveText('NUV-LAM-LUP-M-CA');

	await page.locator('#sku-pattern').fill('AC/{category}/{options}');
	await expect(page.locator('#sku-example')).toHaveText('AC/LAM/M-CA');
	await page.locator('#sku-pattern').blur();
	await page.locator('#margin-direct').fill('75');
	await page.locator('#margin-direct').blur();
	await page.locator('#loss-rate').fill('8');
	await page.locator('#loss-rate').blur();
	await page.locator('#shown-cost').click();
	await page.getByRole('option', { name: 'Meilleur prix' }).click();
	await expect
		.poll(() => api.settings)
		.toMatchObject({
			sku_pattern: 'AC/{category}/{options}',
			direct_target_margin: '0.75',
			loss_rate: '0.08',
			shown_cost: 'best_price'
		});

	await page.getByRole('button', { name: 'Nom', exact: true }).click();
	await expect(page.locator('#sku-pattern')).toHaveValue('AC/{category}/{options}{name}');

	await page.getByRole('button', { name: 'Rétablir le modèle par défaut' }).click();
	await expect
		.poll(() => api.settings.sku_pattern)
		.toBe('{collection}-{category}-{name}-{options}');

	await page.reload();
	await expect(page.locator('#margin-direct')).toHaveValue('75');
	await expect(page.locator('#loss-rate')).toHaveValue('8');
});

test('shows no SKU example without a variant in the catalogue', async ({ page }) => {
	const api = new FakeApi();

	await api.install(page);
	await page.goto('/settings?tab=products');

	await expect(page.locator('#sku-pattern')).toBeVisible();
	await expect(page.locator('#sku-example')).toHaveText('');
});

test('saves nothing when a percent field is left empty', async ({ page }) => {
	const api = new FakeApi();

	await api.install(page);
	await page.goto('/settings?tab=products');

	await page.locator('#loss-rate').fill('');
	await page.locator('#loss-rate').blur();
	await page.locator('#margin-direct').focus();

	await expect(page.getByText('Enregistré')).toHaveCount(0);
	expect(api.settings.loss_rate).not.toBeUndefined();
	await page.reload();
	await expect(page.locator('#loss-rate')).not.toHaveValue('');
});

test('keeps the lifetime warning threshold in the API', async ({ page }) => {
	const api = new FakeApi();

	await api.install(page);
	await page.goto('/settings?tab=machines');

	await page.locator('#lifetime-warning').fill('90');
	await page.locator('#lifetime-warning').blur();
	await expect.poll(() => api.settings.lifetime_warning).toBe('0.9');

	await page.reload();
	await expect(page.locator('#lifetime-warning')).toHaveValue('90');
});
