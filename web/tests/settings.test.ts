import type { Page } from '@playwright/test';

import type { components } from '../src/lib/api/schema.js';
import { created, type Client } from './seed.js';
import { expect, test } from './services.js';

type BuiltinReferential = components['schemas']['BuiltinReferential'];

const workshop = {
	name: 'Atelier',
	electricity_price: '0.2',
	usage: '0.5',
	fixed_costs: '0',
	labour_rate: '20'
};

async function builtinId(api: Client, builtin: BuiltinReferential) {
	const list = created(await api.GET('/api/referentials'));

	return list.find((item) => 'builtin' in item && item.builtin === builtin)!.id;
}

async function builtinEntries(api: Client, builtin: BuiltinReferential) {
	const id = await builtinId(api, builtin);

	return created(
		await api.GET('/api/referentials/{referential_id}/entries', {
			params: { path: { referential_id: id } }
		})
	);
}

async function addBuiltinEntry(
	api: Client,
	builtin: BuiltinReferential,
	body: { name: string; code?: string }
) {
	const id = await builtinId(api, builtin);

	return created(
		await api.POST('/api/referentials/{referential_id}/entries', {
			params: { path: { referential_id: id } },
			body
		})
	);
}

async function customReferentials(api: Client) {
	const list = created(await api.GET('/api/referentials'));

	return list.filter((item) => 'name' in item);
}

async function entriesOf(api: Client, referentialId: number) {
	return created(
		await api.GET('/api/referentials/{referential_id}/entries', {
			params: { path: { referential_id: referentialId } }
		})
	);
}

async function addAttribute(
	api: Client,
	name: string,
	shape: 'code' | 'colour',
	entries: { name: string; code?: string; shade?: string }[]
) {
	const ref = created(await api.POST('/api/referentials', { body: { name, shape } }));
	const createdEntries = [];

	for (const body of entries) {
		createdEntries.push(
			created(
				await api.POST('/api/referentials/{referential_id}/entries', {
					params: { path: { referential_id: ref.id } },
					body
				})
			)
		);
	}

	return { ...ref, entries: createdEntries };
}

async function readSettings(api: Client) {
	return created(await api.GET('/api/settings'));
}

function vocabularies(page: Page) {
	return page.getByRole('group', { name: 'Vocabulaires' });
}

function rows(page: Page) {
	return page.getByRole('table').first().getByRole('row');
}

/** The row of the value at `index` of the shown vocabulary, in order. */
function row(page: Page, index: number) {
	return rows(page).nth(index + 2);
}

test('edits the sales channels and payment methods in the common vocabulary table', async ({
	page,
	api
}) => {
	const invoice = created(
		await api.POST('/api/invoices', {
			body: {
				source: 'Shopify',
				sales_channel: 'Shopify',
				reference: 'FA-31',
				customer: 'Atelier Vert',
				activity: 'Design',
				issue_date: '2026-03-05',
				due_date: '2026-03-31',
				net: '100',
				vat: '20',
				gross: '120',
				lines: [{ description: 'Lampe', net: '100', vat: '20' }]
			}
		})
	);
	const issued = async () =>
		created(
			await api.GET('/api/invoices/{invoice_id}', { params: { path: { invoice_id: invoice.id } } })
		).issued;
	await page.goto('/settings');
	for (const [builtin, label, initial, changed] of [
		['sales_channel', /Canaux de vente/, 'Shopify', 'Boutique'],
		['payment_method', /Modes de paiement/, 'Carte bancaire', 'Carte professionnelle']
	] as const) {
		await vocabularies(page).getByRole('button', { name: label }).click();
		const field = row(page, 1).getByLabel('Nom');
		await expect(field).toHaveValue(initial);
		await field.fill(changed);
		await field.press('Tab');
		await expect.poll(async () => (await builtinEntries(api, builtin))[1].name).toBe(changed);
	}
	await page.reload();
	await vocabularies(page)
		.getByRole('button', { name: /Canaux de vente/ })
		.click();
	await expect(row(page, 1).getByLabel('Nom')).toHaveValue('Boutique');
	await expect(row(page, 1).getByRole('cell').nth(1)).toHaveText('1');
	expect(await issued()).toMatchObject({ source: 'Shopify', sales_channel: 'Boutique' });
	await row(page, 1).getByRole('button', { name: 'Retirer' }).click();
	const confirmation = page.getByRole('alertdialog');
	await expect(confirmation.getByRole('row', { name: /Facture FA-31/ })).toBeVisible();
	const remove = confirmation.getByRole('button', { name: 'Supprimer' });
	await expect(remove).toBeDisabled();
	await confirmation.getByLabel('Remplacer par').click();
	await page.getByRole('option', { name: 'Vente directe' }).click();
	await remove.click();
	await expect(confirmation).toBeHidden();
	expect(await issued()).toMatchObject({ source: 'Shopify', sales_channel: 'Vente directe' });
	await vocabularies(page)
		.getByRole('button', { name: /Modes de paiement/ })
		.click();
	await expect(row(page, 1).getByLabel('Nom')).toHaveValue('Carte professionnelle');
});

test('remembers the opening period independently of the company settings', async ({
	page,
	api
}) => {
	const business = created(await api.GET('/api/settings/business'));
	await page.goto('/settings?tab=display');
	const period = page.getByRole('combobox', { name: 'Période à l’ouverture de la comptabilité' });
	await expect(period).toHaveText('Mois en cours');
	await period.click();
	await page.getByRole('option', { name: 'Toutes les années' }).click();
	await page.reload();
	await expect(period).toHaveText('Toutes les années');
	expect(created(await api.GET('/api/settings/business'))).toEqual(business);
	await period.click();
	await page.getByRole('option', { name: 'Mois en cours' }).click();
	await page.reload();
	await expect(period).toHaveText('Mois en cours');
});

test('adds a collection, renames a material category and deletes an unused collection', async ({
	page,
	api
}) => {
	await addBuiltinEntry(api, 'collection', { name: 'Vela', code: 'VEL' });
	created(
		await api.POST('/api/materials', {
			body: { name: 'Câble textile', unit: 'metre', category: { name: 'Électrique' } }
		})
	);
	created(
		await api.POST('/api/materials', {
			body: { name: 'Douille E27', unit: 'piece', category: { name: 'Électrique' } }
		})
	);

	await page.goto('/settings');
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

	await expect
		.poll(async () => (await builtinEntries(api, 'material_category'))[0].name)
		.toBe('Électricité');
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
	expect((await builtinEntries(api, 'collection')).map((value) => value.name)).toEqual(['Lumen']);
});

test('moves the materials of a deleted category to a new one typed in its place', async ({
	page,
	api
}) => {
	created(
		await api.POST('/api/materials', {
			body: { name: 'Câble textile', unit: 'metre', category: { name: 'Électrique' } }
		})
	);
	const confirmation = page.getByRole('alertdialog');

	await page.goto('/settings');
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

	const [lighting] = await builtinEntries(api, 'material_category');

	expect(lighting.name).toBe('Éclairage');
	expect(
		created(await api.GET('/api/materials/{material_id}', { params: { path: { material_id: 1 } } }))
			.category_id
	).toBe(lighting.id);
});

test('deletes a used product category, moving its products to the replacement chosen', async ({
	page,
	api
}) => {
	for (const name of ['Lampe', 'Suspension', 'Applique']) {
		await addBuiltinEntry(api, 'product_category', { name });
	}
	await addBuiltinEntry(api, 'collection', { name: 'Borea' });
	for (const body of [
		{ category: { name: 'Lampe' }, collection: { name: 'Borea' }, name: 'Sol' },
		{ category: { name: 'Suspension' }, collection: { name: 'Borea' }, name: 'Sol' },
		{ category: { name: 'Suspension' }, collection: { name: 'Borea' }, name: 'Iris' }
	]) {
		created(await api.POST('/api/products', { body }));
	}

	await page.goto('/settings');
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
	expect(await builtinEntries(api, 'product_category')).toHaveLength(3);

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

test('shows why a code is refused', async ({ page, api }) => {
	await addBuiltinEntry(api, 'product_category', { name: 'Lampe', code: 'LAM' });
	await addBuiltinEntry(api, 'product_category', { name: 'Suspension', code: 'SUS' });

	await page.goto('/settings');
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
	expect((await builtinEntries(api, 'product_category'))[1].code).toBe('SUS');

	await page.getByRole('table').first().getByRole('button', { name: 'Nouvelle valeur' }).click();
	await page.locator('#entry-new-name').fill('Lampe');
	await page.getByRole('button', { name: 'Valider la ligne' }).click();

	await expect(rows(page).nth(1)).toContainText(
		'Ce nom est déjà utilisé ; choisissez-en un autre.'
	);
	expect(await builtinEntries(api, 'product_category')).toHaveLength(2);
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
		.nth(index + 2);
}

async function addAttributeValue(page: Page, name: string) {
	await page.getByRole('table').nth(1).getByRole('button', { name: 'Nouvelle valeur' }).click();
	await page.locator('#attribute-value-new-name').fill(name);
	await page.getByRole('button', { name: 'Valider la ligne' }).click();
}

test('creates a colour attribute, shades a value and deletes another', async ({ page, api }) => {
	await page.goto('/settings');
	await page.getByRole('button', { name: 'Nouvel attribut' }).click();

	const dialog = page.getByRole('dialog');
	const create = dialog.getByRole('button', { name: 'Créer' });
	const name = dialog.getByLabel('Nom');

	await expect(name).toHaveAttribute('required', '');
	await expect(create).toBeDisabled();
	await name.fill('Couleur');
	await expect(create).toBeEnabled();
	await name.clear();
	await expect(create).toBeDisabled();
	await name.fill('Couleur');
	await dialog.getByLabel('Type').click();
	await page.getByRole('option', { name: 'Couleur' }).click();
	await create.click();

	await expect(attributes(page)).toContainText('Couleur');
	await expect(attributes(page).getByRole('button', { name: /Couleur · 0 valeur/ })).toBeVisible();
	await expect(attributes(page).getByRole('combobox')).toHaveCount(0);

	const [colour] = await customReferentials(api);

	await addAttributeValue(page, 'Café');
	await expect(attributeValue(page, 0).getByLabel('Code')).toHaveValue('CA');
	await addAttributeValue(page, 'Bleu ciel');
	await expect(attributeValue(page, 1).getByLabel('Code')).toHaveValue('BLCI');
	await expect(attributes(page)).toContainText('Couleur · 2 valeurs');
	expect((await entriesOf(api, colour.id)).map((entry) => entry.shade)).toEqual([null, null]);

	const openShade = () =>
		attributeValue(page, 0).getByRole('button', { name: 'Couleur de la valeur', exact: true });
	const picker = page.getByRole('dialog', { name: 'Couleur de la valeur' });
	const addColour = picker.getByRole('button', { name: 'Ajouter une couleur' });

	await openShade().click();
	await picker.getByLabel('Couleur de la valeur 1', { exact: true }).fill('#8b5a2b');
	await page.keyboard.press('Escape');
	await expect.poll(async () => (await entriesOf(api, colour.id))[0].shade).toBe('#8b5a2b');

	await attributeValue(page, 1).getByRole('button', { name: 'Retirer' }).click();
	await page.getByRole('alertdialog').getByRole('button', { name: 'Supprimer' }).click();

	await expect(attributeValue(page, 1)).toHaveCount(0);
	await expect(attributeValue(page, 0).getByLabel('Valeur', { exact: true })).toHaveValue('Café');
	await expect
		.poll(async () => (await entriesOf(api, colour.id)).map((entry) => entry.name))
		.toEqual(['Café']);
	await openShade().click();
	await expect(picker.getByLabel('Couleur de la valeur 1', { exact: true })).toHaveValue('#8b5a2b');
	for (let index = 0; index < 3; index++) await addColour.click();
	await picker.getByLabel('Couleur de la valeur 4', { exact: true }).fill('#442266');
	await expect
		.poll(async () => (await entriesOf(api, colour.id))[0].shade)
		.toBe('linear-gradient(to right, #8b5a2b, #8b5a2b, #8b5a2b, #442266)');

	await page.reload();
	await page.setViewportSize({ width: 390, height: 844 });
	await openShade().click();
	await expect(picker.getByLabel('Couleur de la valeur 4', { exact: true })).toHaveValue('#442266');
	await expect(addColour).toBeInViewport();
	await page.keyboard.press('Escape');
	await page.setViewportSize({ width: 1280, height: 720 });

	await attributeValue(page, 0).getByRole('button', { name: 'Effacer la couleur' }).click();
	await expect.poll(async () => (await entriesOf(api, colour.id))[0].shade).toBeNull();
	await expect(
		attributeValue(page, 0).getByRole('button', { name: 'Effacer la couleur' })
	).toBeHidden();

	await page.getByRole('table').nth(1).getByRole('button', { name: 'Nouvelle valeur' }).click();
	await page.locator('#attribute-value-new-name').fill('Nacre');
	const pending = page.getByRole('row').filter({ has: page.locator('#attribute-value-new-name') });

	await pending.getByRole('button', { name: 'Couleur de la valeur', exact: true }).click();
	await addColour.click();
	await picker.getByLabel('Couleur de la valeur 2', { exact: true }).fill('#f5f1e7');
	await page.keyboard.press('Escape');
	await pending.getByRole('button', { name: 'Valider la ligne' }).click();
	await expect
		.poll(
			async () => (await entriesOf(api, colour.id)).find((entry) => entry.name === 'Nacre')?.shade
		)
		.toBe('linear-gradient(to right, #c8c8c8, #f5f1e7)');

	await attributes(page).getByRole('button', { name: 'Supprimer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation.getByRole('row', { name: /Café/ })).toBeVisible();
	await expect(confirmation.getByLabel('Remplacer par')).toHaveCount(0);
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(page.getByText("Aucun attribut pour l'instant")).toBeVisible();
	expect(await customReferentials(api)).toEqual([]);
});

test('deleting a value or an attribute lists the variants and options deleted with it', async ({
	page,
	api
}) => {
	const env = created(await api.POST('/api/environments', { body: workshop }));
	const size = await addAttribute(api, 'Taille', 'code', [{ name: 'M' }, { name: 'L' }]);
	const tint = await addAttribute(api, 'Teinte', 'code', [{ name: 'Sable' }, { name: 'Ardoise' }]);
	const product = created(
		await api.POST('/api/products', {
			body: { category: { name: 'Lampe' }, collection: { name: 'Borea' } }
		})
	);
	const version = created(
		await api.POST('/api/products/{product_id}/versions', {
			params: { path: { product_id: product.id } },
			body: {
				reseller_divider: '2.2',
				labour_time: '1800',
				environment_id: env.id
			}
		})
	);
	const sizeOption = created(
		await api.POST('/api/products/{product_id}/versions/{product_version_id}/options', {
			params: { path: { product_id: product.id, product_version_id: version.id } },
			body: { referential_id: size.id, value_ids: size.entries.map((entry) => entry.id) }
		})
	);
	const tintOption = created(
		await api.POST('/api/products/{product_id}/versions/{product_version_id}/options', {
			params: { path: { product_id: product.id, product_version_id: version.id } },
			body: { referential_id: tint.id, value_ids: tint.entries.map((entry) => entry.id) }
		})
	);
	for (const [sizeIndex, tintIndex] of [
		[0, 0],
		[1, 0],
		[0, 1]
	]) {
		created(
			await api.POST('/api/products/{product_id}/versions/{product_version_id}/variants', {
				params: { path: { product_id: product.id, product_version_id: version.id } },
				body: {
					values: [
						{ option_id: sizeOption.id, value_id: size.entries[sizeIndex].id },
						{ option_id: tintOption.id, value_id: tint.entries[tintIndex].id }
					]
				}
			})
		);
	}

	const confirmation = page.getByRole('alertdialog');

	await page.goto('/settings');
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
	expect(
		created(
			await api.GET('/api/products/{product_id}/versions/{product_version_id}/variants', {
				params: { path: { product_id: product.id, product_version_id: version.id } }
			})
		).map((variant) => variant.sku)
	).toEqual(['BOR-LAM-M-AR']);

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
	page,
	api
}) => {
	const env = created(await api.POST('/api/environments', { body: workshop }));

	await addBuiltinEntry(api, 'collection', { name: 'Borea' });
	await addBuiltinEntry(api, 'collection', { name: 'Vela' });
	const size = await addAttribute(api, 'Taille', 'code', [
		{ name: 'M' },
		{ name: 'L' },
		{ name: 'XL' }
	]);
	const product = created(
		await api.POST('/api/products', {
			body: { category: { name: 'Lampe' }, collection: { name: 'Borea' } }
		})
	);
	const version = created(
		await api.POST('/api/products/{product_id}/versions', {
			params: { path: { product_id: product.id } },
			body: {
				reseller_divider: '2.2',
				labour_time: '1800',
				environment_id: env.id
			}
		})
	);
	const option = created(
		await api.POST('/api/products/{product_id}/versions/{product_version_id}/options', {
			params: { path: { product_id: product.id, product_version_id: version.id } },
			body: { referential_id: size.id, value_ids: size.entries.map((entry) => entry.id) }
		})
	);
	for (const index of [0, 1]) {
		created(
			await api.POST('/api/products/{product_id}/versions/{product_version_id}/variants', {
				params: { path: { product_id: product.id, product_version_id: version.id } },
				body: { values: [{ option_id: option.id, value_id: size.entries[index].id }] }
			})
		);
	}

	const variants = async () =>
		created(
			await api.GET('/api/products/{product_id}/versions/{product_version_id}/variants', {
				params: { path: { product_id: product.id, product_version_id: version.id } }
			})
		);
	const confirmation = page.getByRole('alertdialog');
	const remove = confirmation.getByRole('button', { name: 'Supprimer' });

	await page.goto('/settings');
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
	expect(await variants()).toHaveLength(2);

	await confirmation.getByLabel('Remplacer par').click();
	await page.getByRole('option', { name: 'XL' }).click();
	await remove.click();
	await expect(confirmation).toBeHidden();
	const remainingEntries = await entriesOf(api, size.id);
	expect((await variants()).map((variant) => variant.values[0].value_id)).toEqual(
		['L', 'XL'].map((name) => remainingEntries.find((entry) => entry.name === name)!.id)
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
	expect(created(await api.GET('/api/products')).records).toHaveLength(1);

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
	const collections = await builtinEntries(api, 'collection');
	const nova = collections.find((entry) => entry.name === 'Nova')!;
	expect(collections.map((entry) => entry.name)).toEqual(['Nova']);
	expect(
		created(await api.GET('/api/products/{product_id}', { params: { path: { product_id: 1 } } }))
			.collection_id
	).toBe(nova.id);
});

test('shows why an attribute change is refused', async ({ page, api }) => {
	await addAttribute(api, 'Finition', 'code', [{ name: 'Mat' }]);
	const size = await addAttribute(api, 'Taille', 'code', [
		{ name: 'Petit', code: 'S' },
		{ name: 'Moyen', code: 'M' }
	]);

	await page.goto('/settings');
	await attributes(page)
		.getByRole('button', { name: /^Taille/ })
		.click();

	const code = attributeValue(page, 1).getByLabel('Code');

	await code.fill('s');
	await code.press('Tab');

	await expect(attributeValue(page, 1)).toContainText('Ce code est déjà utilisé');
	await expect(code).toHaveValue('S');
	expect((await entriesOf(api, size.id))[1].code).toBe('M');

	await attributes(page).getByRole('button', { name: 'Renommer Taille' }).click();
	const name = page.locator('#attribute-name');

	await name.fill('Finition');
	await name.press('Tab');

	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	await expect(name).toHaveValue('Finition');
	expect((await customReferentials(api)).find((ref) => ref.id === size.id)?.name).toBe('Taille');
});

test('keeps showing an attribute renamed past another', async ({ page, api }) => {
	await addAttribute(api, 'Finition', 'code', [{ name: 'Mat' }]);
	await addAttribute(api, 'Taille', 'code', [{ name: 'Petit' }]);

	await page.goto('/settings');

	await attributes(page).getByRole('button', { name: 'Renommer Finition' }).click();
	const name = page.locator('#attribute-name');

	await name.fill('Volume');
	await name.press('Tab');

	await expect
		.poll(async () => (await customReferentials(api)).map((referential) => referential.name))
		.toContain('Volume');
	await expect(attributes(page).getByRole('button', { name: /^Volume/ })).toHaveAttribute(
		'aria-current',
		'true'
	);
	await expect(attributeValue(page, 0).getByLabel('Valeur', { exact: true })).toHaveValue('Mat');
});

test('keeps the theme and language in the browser and the page sizes and units in the API', async ({
	page,
	api
}) => {
	for (let index = 0; index < 30; index++) {
		created(
			await api.POST('/api/suppliers', {
				body: { name: `Fournisseur ${String(index + 1).padStart(2, '0')}` }
			})
		);
	}
	created(
		await api.POST('/api/machine-models', {
			body: {
				brand: 'Bolt Lab',
				name: 'P200',
				power_consumption: '1100',
				average_lifetime: '78840000',
				maintenance_cost: '55'
			}
		})
	);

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
	await expect
		.poll(async () => readSettings(api))
		.toMatchObject({ list_rows_per_page: 25, power_unit: 'kW' });

	await page.reload();
	await expect(page.locator('html')).toHaveClass(/dark/);
	await expect(page.getByRole('tab', { name: 'Display' })).toBeVisible();
	await expect(page.locator('#page-size')).toHaveValue('25');

	await page.goto('/settings?tab=referentials');
	await expect(page.getByRole('tab', { name: 'Referentials', selected: true })).toBeVisible();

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

test('refuses a page size that is not a whole number above 0', async ({ page, api }) => {
	await page.goto('/settings?tab=display');

	await page.locator('#page-size').fill('0');
	await page.locator('#page-size').blur();

	await expect(page.getByRole('img', { name: "Échec de l'enregistrement" })).toBeVisible();
	expect((await readSettings(api)).list_rows_per_page).toBe(15);
});

test('uses the nested page size for the machines and recipe tables', async ({ page, api }) => {
	const environment = created(
		await api.POST('/api/environments', {
			body: {
				name: 'Local Lodge',
				electricity_price: '0.21',
				usage: '0.35',
				fixed_costs: '5400',
				labour_rate: '20'
			}
		})
	);
	const model = created(
		await api.POST('/api/machine-models', {
			body: {
				brand: 'Bolt Lab',
				name: 'P200',
				power_consumption: '110',
				average_lifetime: '78840000',
				maintenance_cost: '55'
			}
		})
	);
	for (const nickname of ['Atlas', 'Borée', 'Céphée']) {
		created(
			await api.POST('/api/machines', {
				body: {
					nickname,
					machine_model_id: model.id,
					environment_id: environment.id,
					purchase_price: '549',
					additional_parts: '45',
					nozzle_diameter: '400',
					purchase_date: null,
					printed_time: '0',
					state: 'available'
				}
			})
		);
	}
	for (const name of ['Douille E14', 'Domino 4 entrées', 'Carton 30×20×20']) {
		created(await api.POST('/api/materials', { body: { name, unit: 'piece' } }));
	}
	const product = created(
		await api.POST('/api/products', {
			body: { category: { name: 'Lampe' }, collection: { name: 'Nuvo' } }
		})
	);
	const version = created(
		await api.POST('/api/products/{product_id}/versions', {
			params: { path: { product_id: product.id } },
			body: {
				reseller_divider: '2.2',
				labour_time: '1800',
				environment_id: environment.id
			}
		})
	);
	created(
		await api.POST('/api/products/{product_id}/versions/{product_version_id}/variants', {
			params: { path: { product_id: product.id, product_version_id: version.id } },
			body: { values: [] }
		})
	);
	created(await api.PATCH('/api/settings', { body: { table_rows_per_page: 2 } }));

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
	const elements = page.locator('[id^="line-"][id$="-element"]');
	await expect(elements).toHaveText(['Douille E14', 'Domino 4 entrées']);
	await page.getByRole('button', { name: 'Page suivante' }).click();
	await expect(elements).toHaveText(['Carton 30×20×20']);

	await page.goto('/settings?tab=display');
	await page.locator('#nested-page-size').fill('3');
	await page.locator('#nested-page-size').blur();
	await expect.poll(async () => (await readSettings(api)).table_rows_per_page).toBe(3);

	await page.goto('/products/1/versions/1/variants/1');
	await expect(elements).toHaveText(['Douille E14', 'Domino 4 entrées', 'Carton 30×20×20']);
	await expect(page.getByRole('button', { name: 'Page suivante' })).toBeHidden();
});

test('keeps the products settings in the API and shows the SKU the pattern makes', async ({
	page,
	api
}) => {
	const env = created(await api.POST('/api/environments', { body: workshop }));
	const size = await addAttribute(api, 'Taille', 'code', [{ name: 'M' }]);
	const colour = await addAttribute(api, 'Couleur', 'colour', [{ name: 'Café', shade: '#6f4e37' }]);
	const product = created(
		await api.POST('/api/products', {
			body: { category: { name: 'Lampe' }, collection: { name: 'Nuvo' }, name: 'Lupa' }
		})
	);
	const version = created(
		await api.POST('/api/products/{product_id}/versions', {
			params: { path: { product_id: product.id } },
			body: {
				reseller_divider: '2.2',
				labour_time: '1800',
				environment_id: env.id
			}
		})
	);
	const sizeOption = created(
		await api.POST('/api/products/{product_id}/versions/{product_version_id}/options', {
			params: { path: { product_id: product.id, product_version_id: version.id } },
			body: { referential_id: size.id, value_ids: [size.entries[0].id] }
		})
	);
	const colourOption = created(
		await api.POST('/api/products/{product_id}/versions/{product_version_id}/options', {
			params: { path: { product_id: product.id, product_version_id: version.id } },
			body: { referential_id: colour.id, value_ids: [colour.entries[0].id] }
		})
	);
	created(
		await api.POST('/api/products/{product_id}/versions/{product_version_id}/variants', {
			params: { path: { product_id: product.id, product_version_id: version.id } },
			body: {
				values: [
					{ option_id: sizeOption.id, value_id: size.entries[0].id },
					{ option_id: colourOption.id, value_id: colour.entries[0].id }
				]
			}
		})
	);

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
		.poll(async () => readSettings(api))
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
		.poll(async () => (await readSettings(api)).sku_pattern)
		.toBe('{collection}-{category}-{name}-{options}');

	await page.reload();
	await expect(page.locator('#margin-direct')).toHaveValue('75');
	await expect(page.locator('#loss-rate')).toHaveValue('8');
});

test('saves the global VAT rate without changing HT prices or margins', async ({ page, api }) => {
	const environment = created(await api.POST('/api/environments', { body: workshop }));
	const product = created(
		await api.POST('/api/products', {
			body: { category: { name: 'Lampe' }, collection: { name: 'Orbita' }, name: 'Lupa' }
		})
	);
	const version = created(
		await api.POST('/api/products/{product_id}/versions', {
			params: { path: { product_id: product.id } },
			body: { reseller_divider: '2', labour_time: '1800', environment_id: environment.id }
		})
	);
	const path = { product_id: product.id, product_version_id: version.id };
	const variant = created(
		await api.POST('/api/products/{product_id}/versions/{product_version_id}/variants', {
			params: { path },
			body: { values: [], price: '100' }
		})
	);
	const figures = async () =>
		created(
			await api.GET(
				'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/figures',
				{ params: { path: { ...path, product_variant_id: variant.id } } }
			)
		);
	const before = await figures();
	expect(before).toMatchObject({ price: '100', reseller_price: '50' });

	await page.goto('/settings?tab=products');
	const vat = page.getByRole('spinbutton', { name: 'Taux', exact: true });
	await expect(vat).toHaveValue('20');

	await vat.fill('101');
	await vat.blur();
	await expect(
		page.getByText('Une valeur est manquante ou invalide', { exact: false })
	).toBeVisible();
	expect((await readSettings(api)).vat_rate).toBe('0.2');

	await vat.fill('10');
	await vat.blur();
	await expect.poll(async () => (await readSettings(api)).vat_rate).toBe('0.1');
	await page.reload();
	await expect(vat).toHaveValue('10');

	expect(await figures()).toMatchObject({
		price: before.price,
		reseller_price: before.reseller_price,
		direct_margin: before.direct_margin,
		reseller_margin: before.reseller_margin
	});
});

test('shows no SKU example without a variant in the catalogue', async ({ page }) => {
	await page.goto('/settings?tab=products');

	await expect(page.locator('#sku-pattern')).toBeVisible();
	await expect(page.locator('#sku-example')).toHaveText('');
});

test('saves nothing when a percent field is left empty', async ({ page, api }) => {
	await page.goto('/settings?tab=products');

	await page.locator('#loss-rate').fill('');
	await page.locator('#loss-rate').blur();
	await page.locator('#margin-direct').focus();

	await expect(page.getByText('Enregistré')).toHaveCount(0);
	expect((await readSettings(api)).loss_rate).not.toBeUndefined();
	await page.reload();
	await expect(page.locator('#loss-rate')).not.toHaveValue('');
});

test('keeps the lifetime warning threshold in the API', async ({ page, api }) => {
	await page.goto('/settings?tab=machines');

	await page.locator('#lifetime-warning').fill('90');
	await page.locator('#lifetime-warning').blur();
	await expect.poll(async () => (await readSettings(api)).lifetime_warning).toBe('0.9');

	await page.reload();
	await expect(page.locator('#lifetime-warning')).toHaveValue('90');
});
