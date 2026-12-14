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

function fakeApi(materials: MaterialSeed[] = [], categories: EntrySeed[] = []) {
	return new FakeApi([], [], [], [], { material_category: categories }, [], [], materials);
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

	await expect(confirmation).toContainText(
		'Le matériau est supprimé définitivement, avec ses offres.'
	);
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
