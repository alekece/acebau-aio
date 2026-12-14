import type { Page } from '@playwright/test';

import type { components } from '../src/lib/api/schema.js';
import { expect, test } from './coverage.js';
import { FakeApi } from './fake-api.js';

type NewFilament = components['schemas']['NewFilament'];

const LIST = '/components?tab=filaments';
const KINDS = [{ name: 'PLA' }, { name: 'PLA Matte' }];

const cafe: NewFilament = {
	brand: 'Marque Alpha',
	kind: { name: 'PLA Matte' },
	colour: 'Café',
	shade: '#6f4e37'
};

function fakeApi(filaments: NewFilament[] = [], suppliers: string[] = []) {
	return new FakeApi(
		[],
		[],
		[],
		suppliers.map((name) => ({ name })),
		{ filament_kind: KINDS },
		[],
		[],
		[],
		[],
		filaments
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

/** The saved offers of the filament page. */
function offerRows(page: Page) {
	return page.getByRole('row').filter({ has: page.getByRole('button', { name: 'Retirer' }) });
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

/** Fills in a new offer of the filament page, then confirms it. */
async function addOffer(page: Page, offer: { supplier: string; price: string; link: string }) {
	await page.getByRole('button', { name: 'Nouvelle offre' }).click();
	await choose(page, '#offer-new-supplier', offer.supplier);
	await page.locator('#offer-new-price').fill(offer.price);
	await page.locator('#offer-new-link').fill(offer.link);
	await page.getByRole('button', { name: 'Valider la ligne' }).click();
}

test('lists filaments with their shade and best price, sorting, search and pages of 15 rows', async ({
	page
}) => {
	const api = fakeApi([
		cafe,
		...Array.from({ length: 15 }, (_, index) => ({
			brand: 'Marque Beta',
			kind: { name: 'PLA' },
			colour: `Teinte ${String(index + 1).padStart(2, '0')}`,
			shade: '#ffffff'
		}))
	]);

	api.filaments[0].best_price = '14.39';
	api.filaments[0].offer_count = 2;
	await open(page, api);

	await expect(rows(page)).toHaveCount(15);

	const first = rows(page).first();

	for (const [column, text] of ['Marque Alpha', 'PLA Matte', 'Café', '14,39 €/kg', '2'].entries()) {
		await expect(first.getByRole('cell').nth(column)).toHaveText(text);
	}
	await expect(first.locator('.rounded-full')).toHaveCSS('background-color', 'rgb(111, 78, 55)');
	await expect(rows(page).nth(1)).toContainText('—');

	await page.getByRole('button', { name: 'Meilleur prix au kg' }).click();
	await page.getByRole('button', { name: 'Meilleur prix au kg' }).click();
	await expect(rows(page).first()).toContainText('Teinte');
	await page.getByRole('button', { name: 'Page suivante' }).click();
	await expect(rows(page)).toHaveCount(1);
	await expect(rows(page).first()).toContainText('Café');

	await page.getByPlaceholder('Rechercher…').fill('caf');
	await expect(rows(page)).toHaveCount(1);
	await rows(page).first().getByRole('cell').nth(1).click();

	await expect(page).toHaveURL(/\/components\/filaments\/1$/);
	await expect(page.getByRole('heading', { name: 'Marque Alpha PLA Matte Café' })).toBeVisible();
	await expect(page.locator('#filament-kind')).toHaveText('PLA Matte');
	await expect(page.locator('#filament-shade')).toHaveValue('#6f4e37');
});

test('adds a filament taking the shade of a known colour, saves its fields, duplicates and deletes it', async ({
	page
}) => {
	const api = fakeApi([cafe]);

	await open(page, api);
	await page.getByRole('button', { name: 'Nouveau filament' }).click();

	const dialog = page.getByRole('dialog', { name: 'Nouveau filament' });

	await choose(page, '#filament-brand', 'Marque Gamma');
	await choose(page, '#filament-kind', 'PLA');
	await choose(page, '#filament-colour', 'Café');
	await expect(dialog.locator('#filament-shade')).toHaveValue('#6f4e37');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/components\/filaments\/2$/);
	await expect(page.getByRole('heading', { name: 'Marque Gamma PLA Café' })).toBeVisible();
	expect(api.savedFilaments.at(-1)).toEqual({
		brand: 'Marque Gamma',
		kind: { name: 'PLA' },
		colour: 'Café',
		shade: '#6f4e37',
		note: null
	});

	await choose(page, '#filament-kind', 'PLA Silk');
	await expect(page.getByRole('heading', { name: 'Marque Gamma PLA Silk Café' })).toBeVisible();
	expect(api.savedFilaments.at(-1)).toEqual({ kind: { name: 'PLA Silk' } });
	expect(api.entries('filament_kind').map((entry) => entry.name)).toEqual([
		'PLA',
		'PLA Matte',
		'PLA Silk'
	]);

	await choose(page, '#filament-colour', 'Sable');
	await expect.poll(() => api.filaments[1].colour).toBe('Sable');
	expect(api.savedFilaments.at(-1)).toEqual({ colour: 'Sable' });

	await page.locator('#filament-note').fill('Bobine en carton');
	await page.locator('#filament-note').press('Tab');
	await expect.poll(() => api.filaments[1].note).toBe('Bobine en carton');
	expect(api.savedFilaments.at(-1)).toEqual({ note: 'Bobine en carton' });

	await page.reload();
	await expect(page.locator('#filament-colour')).toHaveText('Sable');
	await expect(page.locator('#filament-note')).toHaveValue('Bobine en carton');

	await page.getByRole('link', { name: 'Filaments' }).click();

	const gamma = rows(page).filter({ hasText: 'Marque Gamma' });

	await gamma.getByRole('button', { name: 'Dupliquer' }).click();

	const copyDialog = page.getByRole('dialog', { name: 'Dupliquer' });

	await expect(copyDialog.locator('#filament-colour')).toHaveText('Sable (copie)');
	await expect(copyDialog.locator('#filament-kind')).toHaveText('PLA Silk');
	await copyDialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/components\/filaments\/3$/);
	expect(api.filaments[2]).toMatchObject({ colour: 'Sable (copie)', note: 'Bobine en carton' });

	await page.getByRole('link', { name: 'Filaments' }).click();

	const copy = rows(page).filter({ hasText: '(copie)' });

	await copy.getByRole('button', { name: 'Supprimer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('Marque Gamma PLA Silk Sable (copie)');
	await expect(confirmation).toContainText(
		'Le filament est supprimé définitivement, avec ses offres.'
	);
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(copy).toHaveCount(0);
	expect(api.filaments).toHaveLength(2);
});

test('adds a filament with two offers, one from a supplier typed anew, and lists its best price', async ({
	page
}) => {
	const api = fakeApi([cafe], ['Boutique Nord']);

	await open(page, api, '/components/filaments/1');
	await expect(page.getByText('Aucune offre')).toBeVisible();

	await addOffer(page, {
		supplier: 'Boutique Nord',
		price: '14.39',
		link: 'https://nord.example/cafe'
	});
	await expect(offerRows(page)).toHaveCount(1);
	await addOffer(page, { supplier: 'Boutique Sud', price: '16.99', link: '' });
	await expect(offerRows(page)).toHaveCount(2);

	expect(api.suppliers.map((supplier) => supplier.name)).toEqual(['Boutique Nord', 'Boutique Sud']);
	expect(api.savedOffers).toEqual([
		{ supplier_id: 1, lot_price: '14.39', link: 'https://nord.example/cafe' },
		{ supplier_id: 2, lot_price: '16.99', link: null }
	]);

	await page.reload();
	await expect(offerRows(page)).toHaveCount(2);
	await expect(page.locator('#offer-0-price')).toHaveValue('14.39');
	await expect(page.locator('#offer-1-price')).toHaveValue('16.99');
	await expect(
		offerRows(page)
			.filter({ hasText: 'Boutique Nord' })
			.getByRole('link', { name: 'Ouvrir le lien' })
	).toHaveAttribute('href', 'https://nord.example/cafe');

	await page.getByRole('link', { name: 'Filaments' }).click();
	await expect(rows(page).first()).toContainText('14,39 €/kg');
	await expect(rows(page).first().getByRole('cell').nth(4)).toHaveText('2');
});

test('edits a filament offer in place and asks before removing it', async ({ page }) => {
	const api = fakeApi([cafe], ['Boutique Nord', 'Boutique Sud']);

	api.addOffer(1, { supplier_id: 1, lot_price: '14.39', quantity_per_lot: '1000' }, 'filaments');
	api.addOffer(1, { supplier_id: 2, lot_price: '16.99', quantity_per_lot: '1000' }, 'filaments');
	await open(page, api, '/components/filaments/1');

	await page.locator('#offer-1-price').fill('12.5');
	await page.locator('#offer-1-price').press('Tab');
	await expect.poll(() => api.filaments[0].best_price).toBe('12.5');
	expect(api.savedOffers.at(-1)).toEqual({ lot_price: '12.5' });

	await choose(page, '#offer-0-supplier', 'Boutique Sud');
	await expect.poll(() => api.offers[0].supplier_id).toBe(2);

	await offerRows(page).first().getByRole('button', { name: 'Retirer' }).click();
	await page.getByRole('alertdialog').getByRole('button', { name: 'Supprimer' }).click();
	await expect(offerRows(page)).toHaveCount(1);
	expect(api.filaments[0]).toMatchObject({ best_price: '12.5', offer_count: 1 });
});

test('says why a filament request failed from its error code', async ({ page }) => {
	const api = fakeApi([cafe]);

	await open(page, api);
	await rows(page).first().getByRole('button', { name: 'Dupliquer' }).click();
	await choose(page, '#filament-colour', 'Café');

	const dialog = page.getByRole('dialog', { name: 'Dupliquer' });

	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	await expect(dialog).toBeVisible();
	expect(api.filaments).toHaveLength(1);

	await page.goto('/components/filaments/9');
	await expect(page.getByText("Cet élément n'existe plus.")).toBeVisible();
});
