import type { Page } from '@playwright/test';

import type { components } from '../src/lib/api/schema.js';
import { created, type Client } from './seed.js';
import { expect, test } from './services.js';

type NewMaterial = components['schemas']['NewMaterial'];

const LIST = '/components?tab=materials';

const socket: NewMaterial = {
	name: 'Douille E14',
	unit: 'piece',
	note: 'Pour les ampoules LED E14'
};

async function seedMaterials(
	api: Client,
	list: NewMaterial[] = [],
	categories: string[] = [],
	supplierNames: string[] = []
) {
	const referentials = created(await api.GET('/api/referentials'));
	const categoryRef = referentials.find(
		(item) => 'builtin' in item && item.builtin === 'material_category'
	)!;

	for (const name of categories) {
		created(
			await api.POST('/api/referentials/{referential_id}/entries', {
				params: { path: { referential_id: categoryRef.id } },
				body: { name }
			})
		);
	}
	for (const name of supplierNames) created(await api.POST('/api/suppliers', { body: { name } }));
	for (const body of list) created(await api.POST('/api/materials', { body }));

	return categoryRef.id;
}

async function material(api: Client, id: number) {
	return created(
		await api.GET('/api/materials/{material_id}', { params: { path: { material_id: id } } })
	);
}

async function materials(api: Client) {
	return created(await api.GET('/api/materials')).records;
}

async function materialOffers(api: Client, id: number) {
	return created(
		await api.GET('/api/materials/{material_id}/offers', { params: { path: { material_id: id } } })
	);
}

async function categoryEntries(api: Client, referentialId: number) {
	return created(
		await api.GET('/api/referentials/{referential_id}/entries', {
			params: { path: { referential_id: referentialId } }
		})
	);
}

/** The bodies the page sends from now on to create or change a material, in order. */
function savedMaterials(page: Page) {
	const bodies: unknown[] = [];

	page.on('request', (request) => {
		if (
			['POST', 'PATCH'].includes(request.method()) &&
			/^\/api\/materials(\/\d+)?$/.test(new URL(request.url()).pathname)
		) {
			bodies.push(request.postDataJSON());
		}
	});

	return bodies;
}

/** The bodies the page sends from now on to create or change a material offer, in order. */
function savedOffers(page: Page) {
	const bodies: unknown[] = [];

	page.on('request', (request) => {
		if (
			['POST', 'PATCH'].includes(request.method()) &&
			/^\/api\/materials\/\d+\/offers(\/\d+)?$/.test(new URL(request.url()).pathname)
		) {
			bodies.push(request.postDataJSON());
		}
	});

	return bodies;
}

function rows(page: Page) {
	return page
		.getByRole('tabpanel')
		.getByRole('row')
		.filter({ hasNot: page.getByRole('columnheader') });
}

/** The saved offers of the material page, each with its unit price. */
function offerRows(page: Page) {
	return page.getByRole('row').filter({ hasText: '€/m' });
}

/** Picks `name` in the combobox `id`, creating it when it is not offered yet. */
async function choose(page: Page, id: string, name: string) {
	await page.locator(id).click();
	await page.getByPlaceholder('Rechercher…').last().fill(name);
	await page
		.getByRole('option', { name: new RegExp(`^(${name}|Créer « ${name} »)$`) })
		.first()
		.click();
}

/** Fills in a new offer of the material page, its lot in centimetres, then confirms it. */
async function addOffer(
	page: Page,
	offer: { supplier: string; price: string; lot: string; link: string }
) {
	await page.getByRole('button', { name: 'Nouvelle offre' }).click();
	await choose(page, '#offer-new-supplier', offer.supplier);
	await page.locator('#offer-new-price').fill(offer.price);
	await page.locator('#offer-new-lot').fill(offer.lot);
	await page.locator('#offer-new-link').fill(offer.link);
	await page.getByRole('button', { name: 'Valider la ligne' }).click();
}

test('lists materials with their best price, sorting, search and pages of 15 rows', async ({
	page,
	api
}) => {
	await seedMaterials(
		api,
		[
			socket,
			{ name: 'Câble textile', unit: 'metre' },
			...Array.from({ length: 15 }, (_, index) => ({
				name: `Vis ${String(index + 1).padStart(2, '0')}`,
				unit: 'piece' as const
			}))
		],
		[],
		['Filéo']
	);
	created(
		await api.POST('/api/materials/{material_id}/offers', {
			params: { path: { material_id: 1 } },
			body: { supplier_id: 1, lot_price: '19.9', quantity_per_lot: '10' }
		})
	);
	created(
		await api.POST('/api/materials/{material_id}/offers', {
			params: { path: { material_id: 1 } },
			body: { supplier_id: 1, lot_price: '25', quantity_per_lot: '10' }
		})
	);
	created(
		await api.POST('/api/materials/{material_id}/offers', {
			params: { path: { material_id: 2 } },
			body: { supplier_id: 1, lot_price: '12.5', quantity_per_lot: '10' }
		})
	);
	created(
		await api.POST('/api/materials/{material_id}/offers', {
			params: { path: { material_id: 2 } },
			body: { supplier_id: 1, lot_price: '15', quantity_per_lot: '10' }
		})
	);

	await page.goto(LIST);

	await expect(rows(page)).toHaveCount(15);
	await expect(rows(page).first()).toContainText('Câble textile');
	await expect(rows(page).first()).toContainText('1,25 €/m');
	await expect(rows(page).first().getByRole('cell').nth(3)).toHaveText('2');
	await expect(rows(page).nth(2)).toContainText('—');

	await page.getByRole('button', { name: 'Meilleur prix' }).click();
	await expect(rows(page).first()).toContainText('Câble textile');
	await expect(rows(page).nth(1)).toContainText('Douille E14');

	await page.getByPlaceholder('Rechercher…').fill('1,99');
	await expect(rows(page)).toHaveCount(1);
	await expect(rows(page).first()).toContainText('1,99 €/pièce');

	await rows(page).first().getByRole('cell').nth(1).click();
	await expect(page).toHaveURL(/\/components\/materials\/1$/);
	await expect(page.getByRole('heading', { name: 'Douille E14' })).toBeVisible();
	await expect(page.locator('#material-note')).toHaveValue('Pour les ampoules LED E14');
});

test('adds a material, saves its fields when left, duplicates and deletes it', async ({
	page,
	api
}) => {
	const saved = savedMaterials(page);

	await page.goto(LIST);
	await expect(rows(page)).toContainText(["Aucun matériau pour l'instant"]);

	await page.getByRole('button', { name: 'Nouveau matériau' }).click();

	const dialog = page.getByRole('dialog');
	const create = dialog.getByRole('button', { name: 'Créer' });

	await expect(create).toBeDisabled();

	await dialog.locator('#material-name').fill('Câble textile');
	await dialog.locator('#material-unit').click();
	await page.getByRole('option', { name: 'Mètres' }).click();
	await create.click();

	await expect(page).toHaveURL(/\/components\/materials\/1$/);
	await expect(page.getByRole('heading', { name: 'Câble textile' })).toBeVisible();
	expect(saved[0]).toEqual({
		name: 'Câble textile',
		unit: 'metre',
		kind: 'component',
		note: null,
		category: null
	});

	await page.locator('#material-kind').click();
	await page.getByRole('option', { name: 'Emballage' }).click();
	await expect.poll(async () => (await material(api, 1)).kind).toBe('packaging');
	expect(saved.at(-1)).toEqual({ kind: 'packaging' });

	await page.locator('#material-note').fill('Coloris lin');
	await page.locator('#material-note').press('Tab');
	await expect.poll(async () => (await material(api, 1)).note).toBe('Coloris lin');
	expect(saved.at(-1)).toEqual({ note: 'Coloris lin' });

	await page.locator('#material-name').fill('Câble textile 2×0,75 mm²');
	await page.locator('#material-name').press('Tab');
	await expect(page.getByRole('heading', { name: 'Câble textile 2×0,75 mm²' })).toBeVisible();

	await page.reload();
	await expect(page.locator('#material-kind')).toHaveText('Emballage');
	await expect(page.locator('#material-note')).toHaveValue('Coloris lin');

	await page.locator('#material-note').fill('');
	await page.locator('#material-note').press('Tab');
	await expect.poll(async () => (await material(api, 1)).note).toBeNull();

	await page.getByRole('link', { name: 'Matériaux' }).click();
	await expect(rows(page).first()).toContainText('Câble textile 2×0,75 mm²');
	await expect(rows(page).first().getByRole('cell').nth(3)).toHaveText('0');
	await rows(page).first().getByRole('button', { name: 'Dupliquer' }).click();
	await expect(dialog.locator('#material-name')).toHaveValue('Câble textile 2×0,75 mm² (copie)');
	await expect(dialog.locator('#material-unit')).toHaveText('Mètres');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/components\/materials\/2$/);
	expect(await material(api, 2)).toMatchObject({ unit: 'metre', kind: 'packaging' });

	await page.getByRole('link', { name: 'Matériaux' }).click();

	const copy = rows(page).filter({ hasText: '(copie)' });

	await copy.getByRole('button', { name: 'Supprimer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('La suppression est définitive.');
	await expect(confirmation.getByLabel('Remplacer par')).toHaveCount(0);
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(copy).toHaveCount(0);
	expect(await materials(api)).toHaveLength(1);
});

test('a duplicated material keeps its category', async ({ page, api }) => {
	const categoryRefId = await seedMaterials(api, [], ['Électrique']);
	const [category] = await categoryEntries(api, categoryRefId);
	created(await api.POST('/api/materials', { body: { ...socket, category: { id: category.id } } }));

	const saved = savedMaterials(page);

	await page.goto(LIST);
	await rows(page).first().getByRole('button', { name: 'Dupliquer' }).click();
	await page.getByRole('dialog').getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/components\/materials\/2$/);
	expect(saved[0]).toMatchObject({ name: 'Douille E14 (copie)', category: { id: category.id } });
	expect((await material(api, 2)).category_id).toBe(category.id);
});

test('duplicates a material after cancelling a supplier with an invalid email', async ({
	page,
	api
}) => {
	await seedMaterials(api, [socket]);
	await page.goto('/components?tab=suppliers');
	await page.getByRole('button', { name: 'Nouveau fournisseur' }).click();

	const dialog = page.getByRole('dialog');
	const create = dialog.getByRole('button', { name: 'Créer' });
	await dialog.locator('#supplier-name').fill('Loft Depot');
	await expect(create).toBeEnabled();
	await dialog.locator('#supplier-email').fill('contact.loftdepot.fr');
	await dialog.locator('#supplier-email').press('Tab');
	await expect(create).toBeDisabled();
	await dialog.getByRole('button', { name: 'Annuler' }).click();

	await page.getByRole('tab', { name: 'Matériaux' }).click();
	await rows(page).first().getByRole('button', { name: 'Dupliquer' }).click();
	await expect(create).toBeEnabled();
	await create.click();

	await expect(page).toHaveURL(/\/components\/materials\/2$/);
	expect((await material(api, 2)).name).toBe('Douille E14 (copie)');
});

test('picks a category or creates one, lists it and warns while there is none', async ({
	page,
	api
}) => {
	const categoryRefId = await seedMaterials(
		api,
		[socket, { name: 'Câble textile', unit: 'metre' }],
		['Électrique']
	);
	const saved = savedMaterials(page);

	await page.goto(LIST);
	await expect(rows(page).first().getByRole('button', { name: 'Aucune catégorie' })).toBeVisible();

	await rows(page).first().getByRole('button', { name: 'Aucune catégorie' }).click();
	await expect(page).toHaveURL(/\/components\/materials\/2$/);
	await expect(page.locator('#material-category')).toHaveText('Choisir une catégorie');

	await page.locator('#material-category').click();
	await page.getByRole('option', { name: 'Électrique' }).click();
	const [electric] = await categoryEntries(api, categoryRefId);
	await expect.poll(async () => (await material(api, 2)).category_id).toBe(electric.id);
	expect(saved.at(-1)).toEqual({ category: { name: 'Électrique' } });

	await page.goto('/components/materials/1');
	await page.locator('#material-category').click();
	await page.locator('[data-slot="command-input"]').fill('Luminaire');
	await page.getByRole('option', { name: 'Créer « Luminaire »' }).click();
	await expect(page.locator('#material-category')).toHaveText('Luminaire');
	await expect.poll(async () => (await material(api, 1)).category_id).not.toBeNull();
	expect((await categoryEntries(api, categoryRefId)).map((entry) => entry.name)).toEqual([
		'Électrique',
		'Luminaire'
	]);

	await page.reload();
	await expect(page.locator('#material-category')).toHaveText('Luminaire');

	await page.getByRole('link', { name: 'Matériaux' }).click();
	await expect(rows(page).first()).toContainText('Électrique');
	await expect(rows(page).nth(1)).toContainText('Luminaire');
	await expect(page.getByRole('button', { name: 'Aucune catégorie' })).toHaveCount(0);

	await page.getByPlaceholder('Rechercher…').fill('lumin');
	await expect(rows(page)).toHaveCount(1);
	await page.getByPlaceholder('Rechercher…').fill('');
	await page.getByRole('button', { name: 'Catégorie' }).click();
	await expect(rows(page).first()).toContainText('Électrique');
});

test('says why a material request failed from its error code', async ({ page, api }) => {
	await seedMaterials(api, [socket, { name: 'Câble textile', unit: 'metre' }]);

	await page.goto(LIST);
	await page.getByRole('button', { name: 'Nouveau matériau' }).click();
	await page.getByRole('dialog').locator('#material-name').fill('Câble textile');
	await page.getByRole('dialog').getByRole('button', { name: 'Créer' }).click();

	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	await expect(page.getByRole('dialog')).toBeVisible();
	expect(await materials(api)).toHaveLength(2);

	await page.goto('/components/materials/1');
	await page.locator('#material-name').fill('Câble textile');
	await page.locator('#material-name').press('Tab');

	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	await expect(page.getByRole('heading', { name: 'Douille E14' })).toBeVisible();

	await page.goto('/components/materials/9');
	await expect(page.getByText("Cet élément n'existe plus.")).toBeVisible();
});

test('adds a material with two offers, one from a supplier typed anew', async ({ page, api }) => {
	await seedMaterials(api, [], [], ['Allshop']);

	const saved = savedOffers(page);

	await page.goto(LIST);
	await page.getByRole('button', { name: 'Nouveau matériau' }).click();
	await page.getByRole('dialog').locator('#material-name').fill('Câble textile');
	await page.getByRole('dialog').locator('#material-unit').click();
	await page.getByRole('option', { name: 'Mètres' }).click();
	await page.getByRole('dialog').getByRole('button', { name: 'Créer' }).click();
	await expect(page).toHaveURL(/\/components\/materials\/1$/);
	await expect(page.getByText('Aucune offre')).toBeVisible();

	await addOffer(page, {
		supplier: 'Allshop',
		price: '12.90',
		lot: '1000',
		link: 'https://www.allshop.fr/cable'
	});
	await expect(offerRows(page)).toHaveCount(1);
	await addOffer(page, {
		supplier: 'Lumière & Co',
		price: '25',
		lot: '2000',
		link: 'https://lumiere.example/cable'
	});
	await expect(offerRows(page)).toHaveCount(2);

	const suppliers = created(await api.GET('/api/suppliers')).records;

	expect(suppliers.map((supplier) => supplier.name)).toEqual(['Allshop', 'Lumière & Co']);
	expect(saved).toEqual([
		{
			supplier_id: 1,
			brand: null,
			lot_price: '12.9',
			quantity_per_lot: '10',
			link: 'https://www.allshop.fr/cable'
		},
		{
			supplier_id: 2,
			brand: null,
			lot_price: '25',
			quantity_per_lot: '20',
			link: 'https://lumiere.example/cable'
		}
	]);

	await page.reload();
	await expect(offerRows(page).filter({ hasText: 'Allshop' })).toContainText('1,29 €/m');
	await expect(offerRows(page).filter({ hasText: 'Lumière & Co' })).toContainText('1,25 €/m');
	await expect(page.locator('#offer-1-lot')).toHaveValue('2000');
	for (const [supplier, link] of [
		['Allshop', 'https://www.allshop.fr/cable'],
		['Lumière & Co', 'https://lumiere.example/cable']
	]) {
		await expect(
			offerRows(page).filter({ hasText: supplier }).getByRole('link', { name: 'Ouvrir le lien' })
		).toHaveAttribute('href', link);
	}

	const offer = offerRows(page).filter({ hasText: 'Lumière & Co' });
	const address = offer.getByRole('textbox', { name: 'Lien' });
	const disabledLink = offer.getByRole('button', { name: 'Ouvrir le lien' });

	for (const value of ['', 'lumiere.example']) {
		await address.fill(value);
		await expect(disabledLink).toBeVisible();
		await expect(disabledLink).toBeDisabled();
	}

	const url = 'https://lumiere.example/cable';
	await page.context().route(url, (route) => route.fulfill({ body: 'Material offer' }));
	await address.fill(url);
	await address.press('Tab');
	await expect(offer.getByRole('link', { name: 'Ouvrir le lien' })).toBeFocused();

	const popupPromise = page.waitForEvent('popup');
	await page.keyboard.press('Enter');
	const popup = await popupPromise;
	await expect(popup).toHaveURL(url);
	await popup.close();

	await page.getByRole('link', { name: 'Matériaux' }).click();
	await expect(rows(page).first()).toContainText('1,25 €/m');
	await expect(rows(page).first().getByRole('cell').nth(3)).toHaveText('2');

	await page.goto('/components?tab=suppliers');
	await expect(rows(page).filter({ hasText: 'Lumière & Co' })).toHaveCount(1);
});

test('edits offers in place, sorts, searches and pages them, and asks before removing one', async ({
	page,
	api
}) => {
	await seedMaterials(api, [{ name: 'Câble textile', unit: 'metre' }], [], ['Allshop', 'Interio']);

	for (let price = 11; price <= 21; price++) {
		created(
			await api.POST('/api/materials/{material_id}/offers', {
				params: { path: { material_id: 1 } },
				body: { supplier_id: 1, lot_price: String(price), quantity_per_lot: '10' }
			})
		);
	}

	const saved = savedOffers(page);

	await page.goto('/components/materials/1');
	await expect(offerRows(page)).toHaveCount(10);
	await page.getByRole('button', { name: 'Page suivante' }).click();
	await expect(offerRows(page)).toHaveCount(1);
	await expect(offerRows(page)).toContainText('2,10 €/m');
	await page.getByRole('button', { name: 'Page précédente' }).click();

	await page.getByRole('button', { name: 'Prix unitaire' }).click();
	await page.getByRole('button', { name: 'Prix unitaire' }).click();
	await expect(offerRows(page).first()).toContainText('2,10 €/m');

	await page.getByPlaceholder('Rechercher…').fill('1,50');
	await expect(offerRows(page)).toHaveCount(1);
	await page.getByPlaceholder('Rechercher…').fill('');
	await page.getByRole('button', { name: 'Prix unitaire' }).click();

	await page.locator('#offer-0-price').fill('9');
	await page.locator('#offer-0-price').press('Tab');
	await expect(offerRows(page).first()).toContainText('0,90 €/m');
	expect(saved.at(-1)).toEqual({ lot_price: '9' });

	await page.locator('#offer-0-brand').fill('Lumi');
	await page.locator('#offer-0-brand').press('Tab');
	await expect.poll(async () => (await materialOffers(api, 1))[0].brand).toBe('Lumi');
	expect(saved.at(-1)).toEqual({ brand: 'Lumi' });

	await choose(page, '#offer-0-supplier', 'Interio');
	await expect.poll(async () => (await materialOffers(api, 1))[0].supplier_id).toBe(2);
	expect(saved.at(-1)).toEqual({ supplier_id: 2 });

	await page.getByRole('button', { name: 'Nouvelle offre' }).click();
	await expect(page.getByRole('button', { name: 'Valider la ligne' })).toBeDisabled();
	await page.getByRole('button', { name: 'Annuler' }).click();
	await expect(page.locator('#offer-new-price')).toHaveCount(0);

	await offerRows(page).first().getByRole('button', { name: 'Retirer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText("L'offre est supprimée définitivement.");
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(page.locator('#offer-0-brand')).not.toHaveValue('Lumi');
	expect(await materialOffers(api, 1)).toHaveLength(10);
	expect(await material(api, 1)).toMatchObject({ best_price: '1.2', offer_count: 10 });
	expect(saved).toHaveLength(3);
});

test('saves a new offer once when its confirmation is clicked twice', async ({ page, api }) => {
	await seedMaterials(api, [{ name: 'Câble textile', unit: 'metre' }], [], ['Allshop']);

	await page.goto('/components/materials/1');
	await page.getByRole('button', { name: 'Nouvelle offre' }).click();
	await choose(page, '#offer-new-supplier', 'Allshop');
	await page.locator('#offer-new-price').fill('12.90');
	await page.locator('#offer-new-lot').fill('1000');
	await page.getByRole('button', { name: 'Valider la ligne' }).dblclick();

	await expect(offerRows(page)).toHaveCount(1);
	expect(await materialOffers(api, 1)).toHaveLength(1);
});

test('keeps a new offer whose supplier no longer exists and says why', async ({ page, api }) => {
	await seedMaterials(api, [{ name: 'Câble textile', unit: 'metre' }], [], ['Allshop']);

	await page.goto('/components/materials/1');
	await expect(page.getByText('Aucune offre')).toBeVisible();
	await api.DELETE('/api/suppliers/{supplier_id}', { params: { path: { supplier_id: 1 } } });
	await addOffer(page, { supplier: 'Allshop', price: '12.90', lot: '1000', link: '' });

	await expect(page.getByText("Un élément choisi n'existe plus")).toBeVisible();
	await expect(page.locator('#offer-new-price')).toHaveValue('12.90');
	expect(await materialOffers(api, 1)).toHaveLength(0);
});

/**
 * Seeds three cables counted by the metre and a socket by the piece, the first cable with an offer, and one variant
 * whose recipe uses the first two cables.
 */
async function seedRecipe(api: Client) {
	const environment = created(
		await api.POST('/api/environments', {
			body: {
				name: 'Atelier',
				electricity_price: '0.2',
				usage: '0.3',
				fixed_costs: '0',
				labour_rate: '20'
			}
		})
	);
	await seedMaterials(
		api,
		[
			{ name: 'Câble textile', unit: 'metre' },
			{ name: 'Câble tressé', unit: 'metre' },
			{ name: 'Câble lin', unit: 'metre' },
			{ name: 'Douille E14', unit: 'piece' }
		],
		[],
		['Filéo']
	);
	created(
		await api.POST('/api/materials/{material_id}/offers', {
			params: { path: { material_id: 1 } },
			body: { supplier_id: 1, lot_price: '12.90', quantity_per_lot: '10' }
		})
	);
	const product = created(
		await api.POST('/api/products', {
			body: { category: { name: 'Lampe' }, collection: { name: 'Nuvo' }, name: 'Mono' }
		})
	);
	const version = created(
		await api.POST('/api/products/{product_id}/versions', {
			params: { path: { product_id: product.id } },
			body: {
				price: '120',
				reseller_divider: '2.2',
				labour_time: '1800',
				environment_id: environment.id
			}
		})
	);
	const variant = created(
		await api.POST('/api/products/{product_id}/versions/{product_version_id}/variants', {
			params: { path: { product_id: product.id, product_version_id: version.id } },
			body: { values: [] }
		})
	);
	const recipeParams = {
		params: {
			path: {
				product_id: product.id,
				product_version_id: version.id,
				product_variant_id: variant.id
			}
		}
	};

	created(
		await api.POST(
			'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/recipe-lines',
			{ ...recipeParams, body: { kind: 'material', material_id: 1, quantity: '1.5' } }
		)
	);
	created(
		await api.POST(
			'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/recipe-lines',
			{ ...recipeParams, body: { kind: 'material', material_id: 2, quantity: '0.5' } }
		)
	);

	return {
		sku: variant.sku,
		recipe: async () =>
			created(
				await api.GET(
					'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/recipe-lines',
					recipeParams
				)
			)
	};
}

test('a refused replacement shows its reason once and its rows in red, then another one takes the line', async ({
	page,
	api
}) => {
	const { sku, recipe } = await seedRecipe(api);

	await page.goto(LIST);
	await rows(page)
		.filter({ hasText: 'Câble textile' })
		.getByRole('button', { name: 'Supprimer' })
		.click();

	const confirmation = page.getByRole('alertdialog');
	const listed = confirmation.getByRole('row').filter({ hasNot: page.getByRole('columnheader') });
	const line = listed.filter({ hasText: 'Ligne de recette' });
	const replacement = confirmation.getByLabel('Remplacer par');

	await expect(listed).toHaveText([
		'Offre Câble textile · Filéo',
		`Ligne de recette Lampe Nuvo Mono v1 · ${sku} · Câble textile`
	]);

	// Every other material is offered, whatever its unit.
	await replacement.click();
	await expect(page.getByRole('option')).toHaveText([
		/Aucun remplacement$/,
		/Câble lin$/,
		/Câble tressé$/,
		/Douille E14$/
	]);

	// The variant already has a line of the replacement: nothing changes, the line turns red.
	await page.getByRole('option', { name: 'Câble tressé' }).click();
	await expect(line.getByRole('link')).not.toHaveCSS('text-decoration-line', 'line-through');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	const alert = confirmation.getByRole('alert');

	await expect(alert).toHaveText(
		"Les éléments en rouge existent déjà chez le remplaçant : supprimez-les d'un côté ou choisissez un autre remplaçant."
	);
	await expect(line.getByRole('link')).not.toHaveCSS('text-decoration-line', 'line-through');
	await expect(line.getByRole('link')).toHaveClass(/text-destructive/);
	await expect(replacement).toHaveText('Câble tressé');
	expect(await materials(api)).toHaveLength(4);
	expect((await recipe()).map((item) => item.kind === 'material' && item.material_id)).toEqual([
		1, 2
	]);

	// Another replacement drops the refusal, then takes the line.
	await replacement.click();
	await page.getByRole('option', { name: 'Câble lin' }).click();
	await expect(alert).toHaveCount(0);
	await expect(line.getByRole('link')).not.toHaveClass(/text-destructive/);
	await expect(line.getByRole('link')).not.toHaveCSS('text-decoration-line', 'line-through');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(confirmation).toBeHidden();
	await expect(rows(page).filter({ hasText: 'Câble textile' })).toHaveCount(0);
	expect(await recipe()).toMatchObject([
		{ material_id: 3, quantity: '1.5' },
		{ material_id: 2, quantity: '0.5' }
	]);
	expect(
		(await api.GET('/api/materials/{material_id}/offers', { params: { path: { material_id: 1 } } }))
			.response.status
	).toBe(404);
});

test('a replacement of another unit is refused with its reason, and the line stays', async ({
	page,
	api
}) => {
	const { recipe } = await seedRecipe(api);

	await page.goto(LIST);
	await rows(page)
		.filter({ hasText: 'Câble textile' })
		.getByRole('button', { name: 'Supprimer' })
		.click();

	const confirmation = page.getByRole('alertdialog');
	const line = confirmation.getByRole('row').filter({ hasText: 'Ligne de recette' });

	await confirmation.getByLabel('Remplacer par').click();
	await page.getByRole('option', { name: 'Douille E14' }).click();
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(confirmation.getByRole('alert')).toHaveText(
		'Les éléments en rouge sont comptés dans une autre unité que le remplaçant : choisissez un matériau de la même unité.'
	);
	await expect(line.getByRole('link')).toHaveClass(/text-destructive/);
	expect(await materials(api)).toHaveLength(4);
	expect((await recipe()).map((item) => item.kind === 'material' && item.material_id)).toEqual([
		1, 2
	]);
});

test('duplicates a material with or without its supplier offers', async ({ page, api }) => {
	await seedMaterials(api, [socket], [], ['Boutique Nord']);
	created(
		await api.POST('/api/materials/{material_id}/offers', {
			params: { path: { material_id: 1 } },
			body: {
				supplier_id: 1,
				lot_price: '14.39',
				quantity_per_lot: '10',
				link: 'https://example.com/offer'
			}
		})
	);
	const original = await materialOffers(api, 1);

	await page.goto(LIST);
	const source = rows(page).filter({ hasText: socket.name, hasNotText: '(copie)' });
	await source.getByRole('button', { name: 'Dupliquer' }).click();
	const dialog = page.getByRole('dialog', { name: 'Dupliquer' });
	const checkbox = dialog.getByRole('checkbox', { name: 'Dupliquer les offres' });
	await expect(checkbox).not.toBeChecked();
	await dialog.getByRole('button', { name: 'Créer' }).click();
	await expect(page).toHaveURL(/\/components\/materials\/2$/);
	expect(await materialOffers(api, 2)).toEqual([]);

	await page.getByRole('link', { name: 'Matériaux' }).click();
	await source.getByRole('button', { name: 'Dupliquer' }).click();
	await dialog.locator('#material-name').fill('Copie avec offres');
	await checkbox.click();
	await dialog.locator('#material-unit').click();
	await page.getByRole('option', { name: 'Mètres' }).click();
	await expect(dialog.getByRole('button', { name: 'Créer' })).toBeDisabled();
	await dialog.locator('#material-unit').click();
	await page.getByRole('option', { name: 'Pièces' }).click();
	await dialog.getByRole('button', { name: 'Créer' }).click();
	await expect(page).toHaveURL(/\/components\/materials\/3$/);
	const copied = await materialOffers(api, 3);

	expect(copied).toHaveLength(1);
	expect(copied[0]).toMatchObject({
		supplier_id: 1,
		lot_price: '14.39',
		link: 'https://example.com/offer'
	});
	expect(copied[0].id).not.toBe(original[0].id);
	expect(await materialOffers(api, 1)).toEqual(original);
});

test('keeps material actions within the viewport on mobile', async ({ page, api }) => {
	await seedMaterials(
		api,
		Array.from({ length: 16 }, (_, i) => ({
			...socket,
			name: 'Douille pour abat-jour de grand diamètre ' + i
		}))
	);
	await page.setViewportSize({ width: 390, height: 844 });
	await page.goto(LIST);
	const actions = page.getByRole('button', { name: 'Actions', exact: true }).first();
	await expect(actions).toBeVisible();
	await expect(page.locator('html')).toHaveJSProperty('scrollWidth', 390);
	await expect(page.getByRole('button', { name: 'Nouveau matériau' })).toBeInViewport({ ratio: 1 });
	await actions.click();
	await expect(page.getByRole('menu')).toBeVisible();
	await page.keyboard.press('Escape');
	await page.getByRole('button', { name: 'Page suivante' }).click();
	expect(await page.evaluate(() => window.scrollX)).toBe(0);
});
