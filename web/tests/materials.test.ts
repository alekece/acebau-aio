import type { Page } from '@playwright/test';

import { expect, test } from './coverage.js';
import { FakeApi, type EntrySeed, type MaterialSeed } from './fake-api.js';

const LIST = '/components?tab=materials';

const socket: MaterialSeed = {
	name: 'Douille E14',
	unit: 'piece',
	note: 'Pour les ampoules LED E14',
	best_price: '1.99',
	offer_count: 2
};

function fakeApi(
	materials: MaterialSeed[] = [],
	categories: EntrySeed[] = [],
	suppliers: string[] = []
) {
	return new FakeApi(
		[],
		[],
		[],
		suppliers.map((name) => ({ name })),
		{ material_category: categories },
		[],
		[],
		materials
	);
}

async function open(page: Page, api: FakeApi, path = LIST) {
	await api.install(page);
	await page.goto(path);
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
	page
}) => {
	const api = fakeApi([
		socket,
		{ name: 'Câble textile', unit: 'metre', best_price: '1.25', offer_count: 2 },
		...Array.from({ length: 15 }, (_, index) => ({
			name: `Vis ${String(index + 1).padStart(2, '0')}`,
			unit: 'piece' as const
		}))
	]);

	await open(page, api);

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

test('adds a material, saves its fields when left, duplicates and deletes it', async ({ page }) => {
	const api = fakeApi();

	await open(page, api);
	await expect(rows(page)).toContainText(["Aucun matériau pour l'instant"]);

	await page.getByRole('button', { name: 'Nouveau matériau' }).click();

	const dialog = page.getByRole('dialog');

	await dialog.locator('#material-name').fill('Câble textile');
	await dialog.locator('#material-unit').click();
	await page.getByRole('option', { name: 'Mètres' }).click();
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/components\/materials\/1$/);
	await expect(page.getByRole('heading', { name: 'Câble textile' })).toBeVisible();
	expect(api.savedMaterials[0]).toEqual({
		name: 'Câble textile',
		unit: 'metre',
		kind: 'component',
		note: null,
		category: null
	});

	await page.locator('#material-kind').click();
	await page.getByRole('option', { name: 'Emballage' }).click();
	await expect.poll(() => api.materials[0].kind).toBe('packaging');
	expect(api.savedMaterials.at(-1)).toEqual({ kind: 'packaging' });

	await page.locator('#material-note').fill('Coloris lin');
	await page.locator('#material-note').press('Tab');
	await expect.poll(() => api.materials[0].note).toBe('Coloris lin');
	expect(api.savedMaterials.at(-1)).toEqual({ note: 'Coloris lin' });

	await page.locator('#material-name').fill('Câble textile 2×0,75 mm²');
	await page.locator('#material-name').press('Tab');
	await expect(page.getByRole('heading', { name: 'Câble textile 2×0,75 mm²' })).toBeVisible();

	await page.reload();
	await expect(page.locator('#material-kind')).toHaveText('Emballage');
	await expect(page.locator('#material-note')).toHaveValue('Coloris lin');

	await page.locator('#material-note').fill('');
	await page.locator('#material-note').press('Tab');
	await expect.poll(() => api.materials[0].note).toBeNull();

	await page.getByRole('link', { name: 'Matériaux' }).click();
	await expect(rows(page).first()).toContainText('Câble textile 2×0,75 mm²');
	await expect(rows(page).first().getByRole('cell').nth(3)).toHaveText('0');
	await rows(page).first().getByRole('button', { name: 'Dupliquer' }).click();
	await expect(dialog.locator('#material-name')).toHaveValue('Câble textile 2×0,75 mm² (copie)');
	await expect(dialog.locator('#material-unit')).toHaveText('Mètres');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/components\/materials\/2$/);
	expect(api.materials[1]).toMatchObject({ unit: 'metre', kind: 'packaging' });

	await page.getByRole('link', { name: 'Matériaux' }).click();

	const copy = rows(page).filter({ hasText: '(copie)' });

	await copy.getByRole('button', { name: 'Supprimer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('La suppression est définitive.');
	await expect(confirmation.getByLabel('Remplacer par')).toHaveCount(0);
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(copy).toHaveCount(0);
	expect(api.materials).toHaveLength(1);
});

test('a duplicated material keeps its category', async ({ page }) => {
	const api = fakeApi([{ ...socket, category: { id: 7 } }]);

	await open(page, api);
	await rows(page).first().getByRole('button', { name: 'Dupliquer' }).click();
	await page.getByRole('dialog').getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/components\/materials\/2$/);
	expect(api.savedMaterials[0]).toMatchObject({ name: 'Douille E14 (copie)', category: { id: 7 } });
	expect(api.materials[1].category_id).toBe(7);
});

test('picks a category or creates one, lists it and warns while there is none', async ({
	page
}) => {
	const api = fakeApi([socket, { name: 'Câble textile', unit: 'metre' }], [{ name: 'Électrique' }]);

	await open(page, api);
	await expect(rows(page).first().getByRole('button', { name: 'Aucune catégorie' })).toBeVisible();

	await rows(page).first().getByRole('button', { name: 'Aucune catégorie' }).click();
	await expect(page).toHaveURL(/\/components\/materials\/2$/);
	await expect(page.locator('#material-category')).toHaveText('Choisir une catégorie');

	await page.locator('#material-category').click();
	await page.getByRole('option', { name: 'Électrique' }).click();
	await expect
		.poll(() => api.materials[1].category_id)
		.toBe(api.entries('material_category')[0].id);
	expect(api.savedMaterials.at(-1)).toEqual({ category: { name: 'Électrique' } });

	await page.goto('/components/materials/1');
	await page.locator('#material-category').click();
	await page.locator('[data-slot="command-input"]').fill('Luminaire');
	await page.getByRole('option', { name: 'Créer « Luminaire »' }).click();
	await expect(page.locator('#material-category')).toHaveText('Luminaire');
	await expect.poll(() => api.materials[0].category_id).not.toBeNull();
	expect(api.entries('material_category').map((entry) => entry.name)).toEqual([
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

test('says why a material request failed from its error code', async ({ page }) => {
	const api = fakeApi([socket, { name: 'Câble textile', unit: 'metre' }]);

	await open(page, api);
	await page.getByRole('button', { name: 'Nouveau matériau' }).click();
	await page.getByRole('dialog').locator('#material-name').fill('Câble textile');
	await page.getByRole('dialog').getByRole('button', { name: 'Créer' }).click();

	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	await expect(page.getByRole('dialog')).toBeVisible();
	expect(api.materials).toHaveLength(2);

	await page.goto('/components/materials/1');
	await page.locator('#material-name').fill('Câble textile');
	await page.locator('#material-name').press('Tab');

	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	await expect(page.getByRole('heading', { name: 'Douille E14' })).toBeVisible();

	await page.goto('/components/materials/9');
	await expect(page.getByText("Cet élément n'existe plus.")).toBeVisible();
});

test('adds a material with two offers, one from a supplier typed anew', async ({ page }) => {
	const api = fakeApi([], [], ['Amazon']);

	await open(page, api);
	await page.getByRole('button', { name: 'Nouveau matériau' }).click();
	await page.getByRole('dialog').locator('#material-name').fill('Câble textile');
	await page.getByRole('dialog').locator('#material-unit').click();
	await page.getByRole('option', { name: 'Mètres' }).click();
	await page.getByRole('dialog').getByRole('button', { name: 'Créer' }).click();
	await expect(page).toHaveURL(/\/components\/materials\/1$/);
	await expect(page.getByText('Aucune offre')).toBeVisible();

	await addOffer(page, {
		supplier: 'Amazon',
		price: '12.90',
		lot: '1000',
		link: 'https://www.amazon.fr/cable'
	});
	await expect(offerRows(page)).toHaveCount(1);
	await addOffer(page, {
		supplier: 'Lumière & Co',
		price: '25',
		lot: '2000',
		link: 'https://lumiere.example/cable'
	});
	await expect(offerRows(page)).toHaveCount(2);

	expect(api.suppliers.map((supplier) => supplier.name)).toEqual(['Amazon', 'Lumière & Co']);
	expect(api.savedOffers).toEqual([
		{
			supplier_id: 1,
			brand: null,
			lot_price: '12.9',
			quantity_per_lot: '10',
			link: 'https://www.amazon.fr/cable'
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
	await expect(offerRows(page).filter({ hasText: 'Amazon' })).toContainText('1,29 €/m');
	await expect(offerRows(page).filter({ hasText: 'Lumière & Co' })).toContainText('1,25 €/m');
	await expect(page.locator('#offer-1-lot')).toHaveValue('2000');
	for (const [supplier, link] of [
		['Amazon', 'https://www.amazon.fr/cable'],
		['Lumière & Co', 'https://lumiere.example/cable']
	]) {
		await expect(
			offerRows(page).filter({ hasText: supplier }).getByRole('link', { name: 'Ouvrir le lien' })
		).toHaveAttribute('href', link);
	}

	await page.getByRole('link', { name: 'Matériaux' }).click();
	await expect(rows(page).first()).toContainText('1,25 €/m');
	await expect(rows(page).first().getByRole('cell').nth(3)).toHaveText('2');

	await page.goto('/components?tab=suppliers');
	await expect(rows(page).filter({ hasText: 'Lumière & Co' })).toHaveCount(1);
});

test('edits offers in place, sorts, searches and pages them, and asks before removing one', async ({
	page
}) => {
	const api = fakeApi([{ name: 'Câble textile', unit: 'metre' }], [], ['Amazon', 'Ikea']);

	for (let price = 11; price <= 21; price++) {
		api.addOffer(1, { supplier_id: 1, lot_price: String(price), quantity_per_lot: '10' });
	}

	await open(page, api, '/components/materials/1');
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
	expect(api.savedOffers.at(-1)).toEqual({ lot_price: '9' });

	await page.locator('#offer-0-brand').fill('Lumi');
	await page.locator('#offer-0-brand').press('Tab');
	await expect.poll(() => api.offers[0].brand).toBe('Lumi');
	expect(api.savedOffers.at(-1)).toEqual({ brand: 'Lumi' });

	await choose(page, '#offer-0-supplier', 'Ikea');
	await expect.poll(() => api.offers[0].supplier_id).toBe(2);
	expect(api.savedOffers.at(-1)).toEqual({ supplier_id: 2 });

	await page.getByRole('button', { name: 'Nouvelle offre' }).click();
	await expect(page.getByRole('button', { name: 'Valider la ligne' })).toBeDisabled();
	await page.getByRole('button', { name: 'Annuler' }).click();
	await expect(page.locator('#offer-new-price')).toHaveCount(0);

	await offerRows(page).first().getByRole('button', { name: 'Retirer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText("L'offre est supprimée définitivement.");
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(page.locator('#offer-0-brand')).not.toHaveValue('Lumi');
	expect(api.offers).toHaveLength(10);
	expect(api.materials[0]).toMatchObject({ best_price: '1.2', offer_count: 10 });
	expect(api.savedOffers).toHaveLength(3);
});

test('saves a new offer once when its confirmation is clicked twice', async ({ page }) => {
	const api = fakeApi([{ name: 'Câble textile', unit: 'metre' }], [], ['Amazon']);

	await open(page, api, '/components/materials/1');
	await page.getByRole('button', { name: 'Nouvelle offre' }).click();
	await choose(page, '#offer-new-supplier', 'Amazon');
	await page.locator('#offer-new-price').fill('12.90');
	await page.locator('#offer-new-lot').fill('1000');
	await page.getByRole('button', { name: 'Valider la ligne' }).dblclick();

	await expect(offerRows(page)).toHaveCount(1);
	expect(api.offers).toHaveLength(1);
});

test('keeps a new offer whose supplier no longer exists and says why', async ({ page }) => {
	const api = fakeApi([{ name: 'Câble textile', unit: 'metre' }], [], ['Amazon']);

	await open(page, api, '/components/materials/1');
	await expect(page.getByText('Aucune offre')).toBeVisible();
	api.suppliers.splice(0, 1);
	await addOffer(page, { supplier: 'Amazon', price: '12.90', lot: '1000', link: '' });

	await expect(page.getByText("Un élément choisi n'existe plus")).toBeVisible();
	await expect(page.locator('#offer-new-price')).toHaveValue('12.90');
	expect(api.offers).toHaveLength(0);
});

/**
 * A fake API with three cables counted by the metre and a socket by the piece, the first cable with an offer, and one
 * variant whose recipe uses the first two cables.
 */
function recipeApi() {
	const api = new FakeApi(
		[
			{
				name: 'Atelier',
				electricity_price: '0.2',
				usage: '0.3',
				fixed_costs: '0',
				labour_rate: '20'
			}
		],
		[],
		[],
		[{ name: 'Filéo' }],
		{},
		[],
		[],
		[
			{ name: 'Câble textile', unit: 'metre' },
			{ name: 'Câble tressé', unit: 'metre' },
			{ name: 'Câble lin', unit: 'metre' },
			{ name: 'Douille E14', unit: 'piece' }
		],
		[{ category: 'Lampe', collection: 'Nuvo', name: 'Mira', prices: ['120'], variants: [[]] }]
	);

	api.addOffer(1, { supplier_id: 1, lot_price: '12.90', quantity_per_lot: '10' });
	api.addRecipeLine(1, { kind: 'material', material_id: 1, quantity: '1.5' });
	api.addRecipeLine(1, { kind: 'material', material_id: 2, quantity: '0.5' });

	return api;
}

test('a refused replacement shows its reason once and its rows in red, then another one takes the line', async ({
	page
}) => {
	const api = recipeApi();
	const sku = api.variants[0].sku;

	await open(page, api);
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
		`Ligne de recette Lampe Nuvo Mira v1 · ${sku} · Câble textile`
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
	expect(api.materials).toHaveLength(4);
	expect(api.recipeLines.map((item) => item.kind === 'material' && item.material_id)).toEqual([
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
	expect(api.recipeLines).toMatchObject([
		{ material_id: 3, quantity: '1.5' },
		{ material_id: 2, quantity: '0.5' }
	]);
	expect(api.offers).toHaveLength(0);
});

test('a replacement of another unit is refused with its reason, and the line stays', async ({
	page
}) => {
	const api = recipeApi();

	await open(page, api);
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
	expect(api.materials).toHaveLength(4);
	expect(api.recipeLines.map((item) => item.kind === 'material' && item.material_id)).toEqual([
		1, 2
	]);
});
