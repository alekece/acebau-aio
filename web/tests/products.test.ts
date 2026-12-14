import { readFileSync } from 'node:fs';

import type { Page } from '@playwright/test';

import { expect, test } from './coverage.js';
import { FakeApi, type ProductSeed } from './fake-api.js';

const SAMPLE = readFileSync('static/samples/sample.3mf');
const MODEL_DROP = 'Déposez le modèle 3D ici ou cliquez pour le choisir';

async function open(page: Page, api: FakeApi, path = '/products') {
	await api.install(page);
	await page.goto(path);
}

function withProducts(products: ProductSeed[]) {
	return new FakeApi([], [], [], [], {}, [], [], [], products);
}

function rows(page: Page) {
	return page.getByRole('row').filter({ hasNot: page.getByRole('columnheader') });
}

function breadcrumb(page: Page) {
	return page
		.getByRole('navigation', { name: "Fil d'Ariane" })
		.getByRole('link', { name: 'Produits' });
}

function file(name: string, content: Buffer | string) {
	return { name, mimeType: 'application/octet-stream', buffer: Buffer.from(content) };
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

/** Adds a file of the type `type` to the version shown. */
async function addFile(page: Page, content: ReturnType<typeof file>, type: string) {
	await page.getByRole('button', { name: 'Ajouter un fichier' }).click();

	const dialog = page.getByRole('dialog', { name: 'Ajouter un fichier' });

	await dialog.locator('#file-input').setInputFiles(content);
	await choose(page, '#file-kind', type);
	await dialog.getByRole('button', { name: 'Créer' }).click();
	await expect(dialog).toBeHidden();
}

/** Adds a version to the product shown, starting from the price, description and files of the one on sale or not. */
async function addVersion(page: Page, copyDetails = true, price?: string) {
	await page.getByRole('button', { name: 'Nouvelle version' }).click();

	const dialog = page.getByRole('dialog', { name: 'Nouvelle version' });

	if (!copyDetails) {
		await dialog.getByLabel('Reprendre le prix, la description et les fichiers').click();
		await dialog.locator('#version-price').fill(price ?? '');
	}
	await dialog.getByRole('button', { name: 'Créer' }).click();
	await expect(dialog).toBeHidden();
}

async function chooseVersion(page: Page, version: string) {
	await page.getByRole('combobox', { name: 'Version' }).click();
	await page.getByRole('option', { name: version, exact: true }).click();
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText(version);
}

test('lists products with their version on sale and its price, and opens one', async ({ page }) => {
	const api = withProducts([
		{ category: 'Lampe', collection: 'Ondra', name: 'Mira', prices: ['120', '157.5'] },
		{ category: 'Suspension', collection: 'Vela', prices: ['89'] },
		{ collection: 'Ondra', name: 'Sol', prices: ['40'] }
	]);

	await open(page, api);

	await expect(rows(page)).toHaveCount(3);
	await expect(rows(page).nth(0)).toContainText('Lampe Ondra Mira');
	await expect(rows(page).nth(0)).toContainText('v2');
	await expect(rows(page).nth(0)).toContainText('157,50 €');
	await expect(rows(page).nth(1)).toContainText('Suspension Vela');
	await expect(rows(page).nth(1)).toContainText('89,00 €');

	// A product whose category was deleted shows it is to complete.
	await expect(rows(page).nth(2).getByRole('button', { name: 'À compléter' })).toBeVisible();
	await expect(rows(page).nth(0).getByRole('button', { name: 'À compléter' })).toHaveCount(0);

	await page.getByPlaceholder('Rechercher…').fill('vela');
	await expect(rows(page)).toHaveCount(1);
	await page.getByPlaceholder('Rechercher…').fill('');

	await rows(page).nth(0).getByRole('cell').nth(3).click();
	await expect(page).toHaveURL(/\/products\/1$/);
	await expect(page.getByRole('heading', { name: 'Lampe Ondra Mira' })).toBeVisible();
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v2');
	await expect(page.locator('#product-price')).toHaveValue('157.5');
});

test('creates Lampe Ondra with its model and notice, adds a version keeping them, then puts v1 back on sale', async ({
	page
}) => {
	const api = withProducts([]);

	await open(page, api);
	await expect(rows(page)).toContainText(["Aucun produit pour l'instant"]);

	await page.getByRole('button', { name: 'Nouveau produit' }).click();

	const dialog = page.getByRole('dialog', { name: 'Nouveau produit' });

	await expect(dialog.getByRole('button', { name: 'Créer' })).toBeDisabled();
	await choose(page, '#product-category', 'Lampe');
	await choose(page, '#product-collection', 'Ondra');
	await dialog.locator('#product-price').fill('157.5');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/products\/1$/);
	await expect(page.getByRole('heading', { name: 'Lampe Ondra' })).toBeVisible();
	expect(api.entries('product_category').map((entry) => entry.name)).toEqual(['Lampe']);
	expect(api.currentVersionOf(api.products[0])).toMatchObject({
		number: 1,
		price: '157.5',
		reseller_divider: '2.2'
	});

	await page.getByLabel(MODEL_DROP, { exact: true }).setInputFiles(file('ondra.3mf', SAMPLE));
	await expect(page.getByText('ondra.3mf')).toBeVisible();
	await addFile(page, file('notice.pdf', 'notice'), 'Notice');
	await expect(page.getByText('notice.pdf')).toBeVisible();

	await page.getByRole('button', { name: 'Voir en 3D' }).click();
	await expect(
		page
			.getByRole('dialog', { name: 'Lampe Ondra · v1' })
			.getByRole('img', { name: 'Lampe Ondra · v1' })
	).toBeVisible();
	await expect(
		page.getByRole('dialog', { name: 'Lampe Ondra · v1' }).locator('[data-status]')
	).toHaveAttribute('data-status', 'ready');
	await page.keyboard.press('Escape');

	await addVersion(page);
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v2');
	await expect(page.getByText('ondra.3mf')).toBeVisible();
	await expect(page.getByText('notice.pdf')).toBeVisible();

	const product = api.products[0];
	const v2 = api.currentVersionOf(product)!;

	expect(v2).toMatchObject({ number: 2, price: '157.5' });
	expect(v2.model_file_id).not.toBe(product.versions[0].model_file_id);
	expect(api.filesOf(product, v2)).toEqual([{ name: 'notice.pdf', type: 'Notice' }]);

	await chooseVersion(page, 'v1');
	await expect.poll(() => api.currentVersionOf(product)?.number).toBe(1);

	await breadcrumb(page).click();
	await expect(rows(page).first()).toContainText('Lampe Ondra');
	await expect(rows(page).first()).toContainText('v1');
	await expect(rows(page).first()).toContainText('157,50 €');
});

test('saves each field when it is left, to the product or its version on sale', async ({
	page
}) => {
	const api = withProducts([{ category: 'Lampe', collection: 'Ondra', prices: ['120'] }]);

	await open(page, api, '/products/1');
	await expect(page.getByRole('heading', { name: 'Lampe Ondra' })).toBeVisible();

	await page.locator('#product-name').fill('Mira');
	await page.locator('#product-price').fill('135');
	await expect(page.getByRole('heading', { name: 'Lampe Ondra Mira' })).toBeVisible();
	await page.locator('#product-description').fill('Lampe à poser en PLA.');
	await page.locator('#product-divider').click();
	await choose(page, '#product-collection', 'Vela');

	await expect(page.getByRole('heading', { name: 'Lampe Vela Mira' })).toBeVisible();

	const product = api.products[0];

	await expect.poll(() => api.currentVersionOf(product)?.description).toBe('Lampe à poser en PLA.');
	expect(product).toMatchObject({ name: 'Mira', code: 'MIR' });
	expect(api.entries('collection').find((entry) => entry.id === product.collection_id)?.name).toBe(
		'Vela'
	);
	expect(api.currentVersionOf(product)?.price).toBe('135');
});

test('a STEP model can be downloaded and replaced, but not previewed', async ({ page }) => {
	const api = withProducts([{ category: 'Lampe', collection: 'Ondra', prices: ['120'] }]);

	await open(page, api, '/products/1');
	await page.getByLabel(MODEL_DROP, { exact: true }).setInputFiles(file('ondra.step', 'step'));
	await expect(page.getByText('ondra.step')).toBeVisible();
	await expect(page.getByRole('link', { name: 'Télécharger' })).toHaveAttribute('download');

	await page.getByRole('button', { name: 'Voir en 3D' }).click();
	await expect(page.getByRole('dialog', { name: 'Lampe Ondra · v1' })).toContainText(
		"Ce type de fichier n'a pas d'aperçu 3D : téléchargez-le pour l'ouvrir."
	);
	await page.keyboard.press('Escape');

	const chooser = page.waitForEvent('filechooser');

	await page.getByRole('button', { name: 'Remplacer' }).and(page.locator('button')).click();
	await (await chooser).setFiles(file('ondra-corrige.step', 'corrected'));
	await expect(page.getByText('ondra-corrige.step')).toBeVisible();

	const model = api.currentVersionOf(api.products[0])!.model_file_id!;

	expect(api.files.get(model)?.content.toString()).toBe('corrected');
});

test('replaces and removes a file, and shows one whose type was deleted as to complete', async ({
	page
}) => {
	const api = withProducts([{ category: 'Lampe', collection: 'Ondra', prices: ['120'] }]);

	await open(page, api, '/products/1');
	await addFile(page, file('notice.pdf', 'v1'), 'Notice');
	await addFile(page, file('visuel.png', 'png'), 'Visuel');

	const notice = page.getByRole('row').filter({ hasText: 'notice.pdf' });
	const chooser = page.waitForEvent('filechooser');

	await notice.getByRole('button', { name: 'Remplacer' }).click();
	await (await chooser).setFiles(file('notice-v2.pdf', 'v2'));
	await expect(page.getByText('notice-v2.pdf')).toBeVisible();

	await page
		.getByRole('row')
		.filter({ hasText: 'visuel.png' })
		.getByRole('button', { name: 'Retirer' })
		.click();
	await page.getByRole('alertdialog').getByRole('button', { name: 'Supprimer' }).click();
	await expect(page.getByRole('row').filter({ hasText: 'visuel.png' })).toHaveCount(0);

	const product = api.products[0];

	expect(api.filesOf(product, api.currentVersionOf(product)!)).toEqual([
		{ name: 'notice-v2.pdf', type: 'Notice' }
	]);

	api.entries('file_type').splice(0);
	await page.reload();
	await expect(
		page.getByRole('row').filter({ hasText: 'notice-v2.pdf' }).getByText('À compléter')
	).toBeVisible();
});

test('a new version can start from another price, without the files', async ({ page }) => {
	const api = withProducts([{ category: 'Lampe', collection: 'Ondra', prices: ['120'] }]);

	await open(page, api, '/products/1');
	await page.locator('#product-description').fill('Première version.');
	await page.locator('#product-name').click();
	await addFile(page, file('notice.pdf', 'v1'), 'Notice');

	await addVersion(page, false, '139');
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v2');
	await expect(page.locator('#product-price')).toHaveValue('139');
	await expect(page.locator('#product-description')).toHaveValue('');
	await expect(page.getByText('Aucun fichier')).toBeVisible();
	expect(api.currentVersionOf(api.products[0])).toMatchObject({ price: '139', description: null });
});

test('duplicates a product through the dialog, and deletes one once confirmed', async ({
	page
}) => {
	const api = withProducts([
		{ category: 'Lampe', collection: 'Ondra', name: 'Mira', prices: ['120'] }
	]);

	await open(page, api);
	await rows(page).first().getByRole('button', { name: 'Dupliquer' }).click();

	const dialog = page.getByRole('dialog', { name: 'Dupliquer' });

	await expect(dialog.locator('#product-name')).toHaveValue('Mira (copie)');
	await expect(dialog.locator('#product-price')).toHaveValue('120');
	await dialog.locator('#product-name').fill('Sol');
	await dialog.getByRole('button', { name: 'Créer' }).click();
	await expect(page).toHaveURL(/\/products\/2$/);
	await expect(page.getByRole('heading', { name: 'Lampe Ondra Sol' })).toBeVisible();

	await breadcrumb(page).click();
	await expect(rows(page)).toHaveCount(2);
	await rows(page).filter({ hasText: 'Mira' }).getByRole('button', { name: 'Supprimer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('Supprimer Lampe Ondra Mira ?');
	await expect(confirmation).toContainText('avec ses versions, fichiers, variantes et recettes');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(rows(page)).toHaveCount(1);
	expect(api.products.map((product) => product.name)).toEqual(['Sol']);
});

test('creates no product when its first version is refused', async ({ page }) => {
	const api = withProducts([]);

	await open(page, api);
	await page.route('**/api/products/*/versions', (route) =>
		route.fulfill({ status: 422, json: { code: 'invalid_input' } })
	);
	await page.getByRole('button', { name: 'Nouveau produit' }).click();
	await choose(page, '#product-category', 'Lampe');
	await choose(page, '#product-collection', 'Ondra');
	const dialog = page.getByRole('dialog', { name: 'Nouveau produit' });

	await dialog.locator('#product-price').fill('157.5');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(
		page.getByText('Une valeur est manquante ou invalide ; corrigez-la puis réessayez.')
	).toBeVisible();
	await expect(dialog).toBeVisible();
	await expect.poll(() => api.products.length).toBe(0);
});
