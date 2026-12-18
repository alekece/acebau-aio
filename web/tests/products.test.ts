import { readFileSync } from 'node:fs';

import type { Locator, Page } from '@playwright/test';

import { expect, test } from './coverage.js';
import { FakeApi, type ProductSeed } from './fake-api.js';

const SAMPLE = readFileSync('static/samples/sample.3mf');
const MODEL_DROP = 'Déposez le modèle 3D ici ou cliquez pour le choisir';

async function open(page: Page, api: FakeApi, path = '/products') {
	await api.install(page);
	await page.goto(path);
}

const workshop = { name: 'Atelier', electricity_price: '0.2', usage: '0.5', labour_rate: '20' };

/** The products `products`, made in the workshop, the only environment unless `environments` lists others. */
function withProducts(products: ProductSeed[], environments = [workshop]) {
	return new FakeApi(environments, [], [], [], {}, [], [], [], products);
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

/** Adds a version to the product shown, starting from the price, description and files of the current one or not. */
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
	const picker = page.getByRole('combobox', { name: 'Version', exact: true });

	await picker.click();
	await page.getByRole('option', { name: version, exact: true }).click();
	await expect(picker).toHaveText(version);
}

/** Picks, in the confirmation of the current version's deletion, the version that becomes current in its place. */
async function chooseReplacement(page: Page, version: string) {
	await page.getByRole('combobox', { name: 'Version qui devient courante' }).click();
	await page.getByRole('option', { name: version, exact: true }).click();
}

test('lists products with their current version and its price, and opens one', async ({ page }) => {
	const api = withProducts([
		{ category: 'Lampe', collection: 'Ondra', name: 'Mira', prices: ['120', '157.5'] },
		{ category: 'Suspension', collection: 'Vela', prices: ['89'] },
		{ category: 'Table', collection: 'Ondra', name: 'Sol', prices: ['40'] }
	]);

	await open(page, api);

	await expect(rows(page)).toHaveCount(3);
	await expect(rows(page).nth(0)).toContainText('Lampe Ondra Mira');
	await expect(rows(page).nth(0)).toContainText('v2');
	await expect(rows(page).nth(0)).toContainText('157,50 €');
	await expect(rows(page).nth(1)).toContainText('Suspension Vela');
	await expect(rows(page).nth(1)).toContainText('89,00 €');
	await expect(rows(page).nth(2)).toContainText('Table Ondra Sol');

	await page.getByPlaceholder('Rechercher…').fill('vela');
	await expect(rows(page)).toHaveCount(1);
	await page.getByPlaceholder('Rechercher…').fill('');

	await rows(page).nth(0).getByRole('cell').nth(3).click();
	await expect(page).toHaveURL(/\/products\/1$/);
	await expect(page.getByRole('heading', { name: 'Lampe Ondra Mira' })).toBeVisible();
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v2');
	await expect(page.locator('#product-price')).toHaveValue('157.5');
});

test('a failed figures refresh does not lose a later edit back to the original price', async ({
	page
}) => {
	const api = withLamp([['M', 'Café']]);
	await open(page, api, '/products/1');
	const product = page.locator('#product-price');
	await expect(product).toHaveValue('157.5');
	await page.route(
		'**/versions/2/figures',
		(route) => route.fulfill({ status: 503, json: { code: 'unavailable' } }),
		{ times: 1 }
	);
	await product.fill('170');
	await product.press('Tab');
	await expect.poll(() => api.currentVersionOf(api.products[0])?.price).toBe('170');
	await product.fill('157.5');
	await product.press('Tab');
	await expect.poll(() => api.currentVersionOf(api.products[0])?.price).toBe('157.5');

	await page.getByRole('link', { name: 'NUV-LAM-M-CA' }).click();
	const variant = page.locator('#variant-price');
	await expect(variant).toHaveValue('');
	await page.route(
		'**/variants/1/figures',
		(route) => route.fulfill({ status: 503, json: { code: 'unavailable' } }),
		{ times: 1 }
	);
	await variant.fill('170');
	await variant.press('Tab');
	await expect.poll(() => api.variants[0].price).toBe('170');
	await expect(page.getByText('Coût de fabrication', { exact: true })).toHaveCount(0);
	await variant.fill('');
	await variant.press('Tab');
	await expect.poll(() => api.variants[0].price).toBeNull();
	await expect(page.getByText('Coût de fabrication', { exact: true })).toBeVisible();
});

test('creates Lampe Ondra with its model and notice, adds a version keeping them, then makes v1 current again', async ({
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
	await expect(dialog.getByRole('button', { name: 'Créer' })).toBeDisabled();
	// The only environment shows without a choice: the API takes it.
	await expect(dialog.locator('#product-environment')).toHaveText('Atelier');
	await dialog.locator('#product-labour-time').fill('30');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/products\/1$/);
	await expect(page.getByRole('heading', { name: 'Lampe Ondra' })).toBeVisible();
	expect(api.entries('product_category').map((entry) => entry.name)).toEqual(['Lampe']);
	expect(api.currentVersionOf(api.products[0])).toMatchObject({
		number: 1,
		price: '157.5',
		reseller_divider: '2.2',
		labour_time: '1800',
		environment_id: 1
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

test('saves each field when it is left, to the product or its current version', async ({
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
	// The only environment shows without a choice.
	await expect(page.locator('#product-environment')).toHaveText('Atelier');
	await expect(page.getByRole('combobox', { name: 'Environnement' })).toHaveCount(0);
});

test('edits the labour time and environment of the current version, its labour cost following them', async ({
	page
}) => {
	const api = withProducts(
		[{ category: 'Lampe', collection: 'Ondra', prices: ['120', '135'] }],
		[workshop, { ...workshop, name: 'Annexe', labour_rate: '30' }]
	);
	const product = api.products[0];
	const [v1, v2] = product.versions;
	const labourCost = page.locator('#product-labour-cost');

	await open(page, api, '/products/1');
	await expect(page.getByRole('heading', { name: 'Prix et fabrication' })).toBeVisible();
	await expect(labourCost).toHaveText(/^10,00\s€$/);

	await page.locator('#product-labour-time').fill('45');
	await page.locator('#product-price').click();
	await expect(labourCost).toHaveText(/^15,00\s€$/);
	await page.locator('#product-environment').click();
	await page.getByRole('option', { name: 'Annexe' }).click();
	await expect(labourCost).toHaveText(/^22,50\s€$/);
	expect(v2).toMatchObject({ labour_time: '2700', environment_id: 2 });

	await page.reload();
	await expect(page.locator('#product-labour-time')).toHaveValue('45');
	await expect(page.locator('#product-environment')).toHaveText('Annexe');
	await expect(labourCost).toHaveText(/^22,50\s€$/);

	// Choosing another version makes it current at once and shows its own fields.
	await chooseVersion(page, 'v1');
	await expect.poll(() => product.current_version_id).toBe(v1.id);
	await expect(page.locator('#product-labour-time')).toHaveValue('30');
	await expect(page.locator('#product-environment')).toHaveText('Atelier');
	await expect(labourCost).toHaveText(/^10,00\s€$/);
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

test('replaces and removes a file', async ({ page }) => {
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

test('deletes versions down to the product, a replacement becoming current, the picker greying out the deleted numbers', async ({
	page
}) => {
	const api = withProducts([
		{ category: 'Lampe', collection: 'Brume', name: 'Tilda', prices: ['100', '110', '120'] }
	]);
	const picker = page.getByRole('combobox', { name: 'Version', exact: true });
	const confirmation = page.getByRole('alertdialog');

	await open(page, api, '/products/1');
	await expect(picker).toHaveText('v3');

	await page.getByRole('button', { name: 'Nouvelle variante' }).click();
	await page
		.getByRole('dialog', { name: 'Nouvelle variante' })
		.getByRole('button', { name: 'Créer' })
		.click();
	await expect(page).toHaveURL(/\/products\/1\/versions\/3\/variants\/1$/);
	await expect(page.getByRole('heading', { name: 'BRU-LAM-TIL' })).toBeVisible();

	await page.goBack();
	await expect(picker).toHaveText('v3');

	await page.getByRole('button', { name: 'Supprimer la version' }).click();
	await expect(confirmation).toContainText('Supprimer Lampe Brume Tilda v3 ?');
	await expect(confirmation).toContainText('BRU-LAM-TIL');
	await expect(confirmation).toContainText(
		'avec ses options, ses variantes et leurs recettes. Ses fichiers restent disponibles.'
	);
	await expect(confirmation.getByRole('button', { name: 'Supprimer' })).toBeDisabled();
	await chooseReplacement(page, 'v1');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(picker).toHaveText('v1');
	await expect(page.locator('#product-price')).toHaveValue('100');

	await addVersion(page);
	await expect(picker).toHaveText('v4');
	await picker.click();
	await expect(page.getByRole('option', { name: 'v3' })).toBeDisabled();
	await page.keyboard.press('Escape');
	await page.getByRole('button', { name: 'Supprimer la version' }).click();
	await chooseReplacement(page, 'v2');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(picker).toHaveText('v2');
	expect(api.products[0].versions.map((version) => version.number)).toEqual([1, 2]);

	await chooseVersion(page, 'v1');
	await page.getByRole('button', { name: 'Supprimer la version' }).click();
	await chooseReplacement(page, 'v2');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(picker).toHaveText('v2');

	await picker.click();
	await expect(page.getByRole('option', { name: 'v2' })).toBeEnabled();
	for (const deleted of ['v1', 'v3']) {
		await expect(page.getByRole('option', { name: deleted })).toBeDisabled();
	}
	// A disabled option takes no pointer: the hover lands on what holds it.
	await page.getByRole('option', { name: 'v3' }).locator('..').hover();
	await expect(page.getByText('Version supprimée')).toBeVisible();
	await page.mouse.move(0, 0);
	await expect(page.getByText('Version supprimée')).toBeHidden();
	await page.keyboard.press('Escape');
	await expect(page.getByRole('listbox')).toBeHidden();

	await page.getByRole('button', { name: 'Supprimer la version' }).click();
	await expect(confirmation).toContainText(
		"C'est la dernière version du produit : le produit est supprimé avec elle"
	);
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(page).toHaveURL(/\/products$/);
	await expect(rows(page)).toContainText(["Aucun produit pour l'instant"]);
	expect(api.products).toEqual([]);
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
	await expect(confirmation).toContainText(
		'avec ses versions, variantes et recettes. Ses fichiers restent disponibles.'
	);
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(rows(page)).toHaveCount(1);
	expect(api.products.map((product) => product.name)).toEqual(['Sol']);
});

test('asks where a new product is made when there are several environments, and a copy keeps its own', async ({
	page
}) => {
	const api = withProducts(
		[{ category: 'Lampe', collection: 'Ondra', name: 'Mira', prices: ['120'] }],
		[workshop, { ...workshop, name: 'Annexe', labour_rate: '30' }]
	);

	await open(page, api);
	await rows(page).first().getByRole('button', { name: 'Dupliquer' }).click();

	const copy = page.getByRole('dialog', { name: 'Dupliquer' });

	await expect(copy.locator('#product-labour-time')).toHaveValue('30');
	await expect(copy.locator('#product-environment')).toHaveText('Atelier');
	await copy.getByRole('button', { name: 'Annuler' }).click();

	await page.getByRole('button', { name: 'Nouveau produit' }).click();

	const dialog = page.getByRole('dialog', { name: 'Nouveau produit' });

	await choose(page, '#product-category', 'Lampe');
	await choose(page, '#product-collection', 'Ondra');
	await dialog.locator('#product-name').fill('Sol');
	await dialog.locator('#product-price').fill('90');
	await dialog.locator('#product-labour-time').fill('45');
	await expect(dialog.getByRole('button', { name: 'Créer' })).toBeDisabled();
	await dialog.locator('#product-environment').click();
	await page.getByRole('option', { name: 'Annexe' }).click();
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/products\/2$/);
	expect(api.currentVersionOf(api.products[1])).toMatchObject({
		labour_time: '2700',
		environment_id: 2
	});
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
	await dialog.locator('#product-labour-time').fill('30');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(
		page.getByText('Une valeur est manquante ou invalide ; corrigez-la puis réessayez.')
	).toBeVisible();
	await expect(dialog).toBeVisible();
	await expect.poll(() => api.products.length).toBe(0);
});

/** Picks the values in the value picker `id`, creating those it does not offer yet; each must leave one option. */
async function pickValues(page: Page, id: string, values: string[]) {
	await page.locator(id).click();
	for (const value of values) {
		await page.getByPlaceholder('Rechercher…').last().fill(value);

		const option = page
			.getByRole('option', { name: new RegExp(`^(${value}|Créer « ${value} »)$`) })
			.first();

		// Click once the search has filtered the list down to it, not while the list is still shifting.
		await expect(page.getByRole('option')).toHaveCount(1);
		await option.click();
	}
	await page.keyboard.press('Escape');
}

/** Adds an option of the attribute `attribute`, created when it does not exist yet, with the values. */
async function addOption(page: Page, attribute: string, values: string[]) {
	await page.getByRole('button', { name: 'Nouvelle option' }).click();
	await choose(page, '#option-new-source', attribute);
	await expect(page.locator('#option-new-name')).toHaveValue(attribute);
	await pickValues(page, '#option-new-values', values);
	await page.getByRole('button', { name: 'Valider la ligne' }).click();
	await expect(page.locator('#option-new-name')).toHaveCount(0);
}

function withAttributes(products: ProductSeed[]) {
	return new FakeApi(
		[],
		[],
		[],
		[],
		{},
		[{ name: 'Couleur', shape: 'colour', entries: [{ name: 'Café', shade: '#6f4e37' }] }],
		[],
		[],
		products
	);
}

test('picks options from shared attributes, creating attributes and values on the way', async ({
	page
}) => {
	const api = withAttributes([
		{ category: 'Lampe', collection: 'Nuvo', prices: ['120'] },
		{ category: 'Applique', collection: 'Nuvo', prices: ['90'] }
	]);

	await open(page, api, '/products/1');
	await addOption(page, 'Taille', ['M', 'L']);
	await addOption(page, 'Couleur', ['Café', 'Blé', 'Lin']);

	const [lamp, sconce] = api.products;

	await expect
		.poll(() => api.optionsOf(lamp, api.currentVersionOf(lamp)!))
		.toEqual([
			{ name: null, attribute: 'Taille', values: ['M', 'L'] },
			{ name: null, attribute: 'Couleur', values: ['Café', 'Blé', 'Lin'] }
		]);
	expect(api.referentials.find((item) => item.name === 'Taille')?.shape).toBe('code');

	// An option takes its attribute's name until renamed, and gets it back once its name is cleared.
	await page.locator('#option-1-name').fill('Couleur du socle');
	await page.locator('#option-1-name').press('Tab');
	await expect
		.poll(() => api.optionsOf(lamp, api.currentVersionOf(lamp)!)[1].name)
		.toBe('Couleur du socle');
	await page.locator('#option-1-name').fill('');
	await page.locator('#option-1-name').press('Tab');
	await expect(page.locator('#option-1-name')).toHaveValue('Couleur');
	await expect.poll(() => api.optionsOf(lamp, api.currentVersionOf(lamp)!)[1].name).toBeNull();

	await page.reload();
	await expect(page.locator('#option-0-name')).toHaveValue('Taille');
	await expect(page.locator('#option-0-values')).toHaveText('M · L');
	await expect(page.locator('#option-1-values')).toHaveText('Café · Blé · Lin');

	await page.goto('/products/2');
	await expect(page.getByRole('heading', { name: 'Applique Nuvo' })).toBeVisible();
	await addOption(page, 'Couleur', ['Café']);

	// Both products offer the same Café, with its code and shade.
	await expect
		.poll(() => api.optionsOf(sconce, api.currentVersionOf(sconce)!))
		.toEqual([{ name: null, attribute: 'Couleur', values: ['Café'] }]);

	const colours = api.referentials.find((item) => item.name === 'Couleur')!;
	const cafe = colours.entries.filter((entry) => entry.name === 'Café');

	expect(cafe).toMatchObject([{ code: 'CA', shade: '#6f4e37' }]);
	expect(lamp.options[1].value_ids).toContain(cafe[0].id);
	expect(sconce.options[0].value_ids).toEqual([cafe[0].id]);
});

test('unpicks a value and removes an option', async ({ page }) => {
	const api = withAttributes([{ category: 'Lampe', collection: 'Nuvo', prices: ['120'] }]);

	await open(page, api, '/products/1');
	await addOption(page, 'Couleur', ['Café', 'Blé']);
	await addOption(page, 'Taille', ['M']);

	const lamp = api.products[0];

	await pickValues(page, '#option-0-values', ['Café']);
	await expect(page.locator('#option-0-values')).toHaveText('Blé');
	await expect
		.poll(() => api.optionsOf(lamp, api.currentVersionOf(lamp)!)[0].values)
		.toEqual(['Blé']);

	await page
		.getByRole('row')
		.filter({ has: page.locator('#option-1-name') })
		.getByRole('button', { name: 'Retirer' })
		.click();
	await page.getByRole('alertdialog').getByRole('button', { name: 'Supprimer' }).click();
	await expect(page.locator('#option-1-name')).toHaveCount(0);
	expect(api.optionsOf(lamp, api.currentVersionOf(lamp)!)).toEqual([
		{ name: null, attribute: 'Couleur', values: ['Blé'] }
	]);
});

test('an option confirmed while the model uploads stays once the upload ends', async ({ page }) => {
	const api = withAttributes([{ category: 'Lampe', collection: 'Nuvo', prices: ['120'] }]);
	let release = () => {};
	const uploaded = new Promise<void>((resolve) => (release = resolve));

	await open(page, api, '/products/1');
	await page.route('**/api/files', async (route) => {
		await uploaded;
		await route.fallback();
	});
	await page.getByLabel(MODEL_DROP, { exact: true }).setInputFiles(file('nuvo.3mf', SAMPLE));
	await addOption(page, 'Couleur', ['Café']);
	release();

	await expect(page.getByText('nuvo.3mf')).toBeVisible();

	const lamp = api.products[0];

	await expect
		.poll(() => api.optionsOf(lamp, api.currentVersionOf(lamp)!))
		.toEqual([{ name: null, attribute: 'Couleur', values: ['Café'] }]);
	await expect(page.locator('#option-0-values')).toHaveText('Café');
});

test('a new version starts from the options of the previous one, or without them', async ({
	page
}) => {
	const api = withAttributes([{ category: 'Lampe', collection: 'Nuvo', prices: ['120'] }]);

	await open(page, api, '/products/1');
	await addOption(page, 'Couleur', ['Café']);

	await addVersion(page);
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v2');
	await expect(page.locator('#option-0-values')).toHaveText('Café');

	const lamp = api.products[0];

	expect(api.optionsOf(lamp, api.currentVersionOf(lamp)!)).toEqual([
		{ name: null, attribute: 'Couleur', values: ['Café'] }
	]);

	await page.getByRole('button', { name: 'Nouvelle version' }).click();

	const dialog = page.getByRole('dialog', { name: 'Nouvelle version' });

	await dialog.getByLabel('Reprendre les options et variantes de la version précédente').click();
	await dialog.getByRole('button', { name: 'Créer' }).click();
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v3');
	await expect(
		page.getByText("Aucune option : le produit n'a qu'une seule variante possible")
	).toBeVisible();
	expect(api.optionsOf(lamp, api.currentVersionOf(lamp)!)).toEqual([]);
});

/**
 * A lamp whose current version offers two sizes and three colours, with the variants given by their values, and what
 * a recipe can use: a base in two versions, the second current, a lampshade, a filament, a cable in metres and a box
 * of the packaging kind.
 */
function withLamp(variants: string[][] = []) {
	return new FakeApi(
		[],
		[],
		[],
		[],
		{ filament_kind: [{ name: 'PLA' }] },
		[
			{ name: 'Taille', shape: 'code', entries: [{ name: 'M' }, { name: 'L' }] },
			{
				name: 'Couleur',
				shape: 'colour',
				entries: [
					{ name: 'Café', shade: '#6f4e37' },
					{ name: 'Blé', shade: '#dec48c' },
					{ name: 'Lin', shade: '#eee4d0' }
				]
			}
		],
		[
			{
				reference: 'NUV-SOCLE-M',
				files: [
					{ name: 'socle-1.3mf', content: 'v1' },
					{ name: 'socle-2.3mf', content: 'v2' }
				]
			},
			{ reference: 'NUV-ABAT-M' }
		],
		[
			{ name: 'Câble textile', unit: 'metre' },
			{ name: 'Boîte kraft', unit: 'piece', kind: 'packaging' }
		],
		[
			{
				category: 'Lampe',
				collection: 'Nuvo',
				prices: ['120', '157.5'],
				options: [
					{ attribute: 'Taille', values: ['M', 'L'] },
					{ attribute: 'Couleur', values: ['Café', 'Blé', 'Lin'] }
				],
				variants
			}
		],
		[
			{ brand: 'Filix', kind: { name: 'PLA' }, colour: 'Sable', shade: '#d8c3a5' },
			{ brand: 'Filix', kind: { name: 'PLA' }, colour: 'Ardoise', shade: '#5b6670' }
		]
	);
}

/** Picks `value` for the option `option` among the fields of `scope`. */
async function pickValue(page: Page, scope: Locator, option: string, value: string) {
	await scope.getByRole('combobox', { name: option }).click();
	await page.getByRole('option', { name: value, exact: true }).click();
}

function variantRow(page: Page, sku: string) {
	return page.getByRole('row').filter({ has: page.getByRole('link', { name: sku, exact: true }) });
}

test('shows API figures, explains incomplete costs and warns only for flagged margins', async ({
	page
}) => {
	const api = withLamp([
		['M', 'Café'],
		['L', 'Lin']
	]);
	api.addRecipeLine(1, { kind: 'material', material_id: 1, quantity: '1' });
	api.addRecipeLine(1, { kind: 'material', material_id: 2, quantity: '1' });
	api.variantCosts.set(1, {
		product_variant_id: 1,
		complete: false,
		labour_cost: '4',
		manufacturing_cost: { best_price: '12.4', best_quality: '12.4' },
		recipe_lines: [
			{ recipe_line_id: api.recipeLines[0].id, cost: null, missing: 'material_without_offer' },
			{
				recipe_line_id: api.recipeLines[1].id,
				cost: { best_price: '0.3', best_quality: '0.4' },
				missing: null
			}
		]
	});
	api.variantFigures.set(1, {
		product_variant_id: 1,
		price: '120',
		reseller_price: '54',
		complete: false,
		unpriced_lines: 1,
		manufacturing_cost: {
			printing: '6',
			materials: '2',
			packaging: '0.4',
			labour: '4',
			total: '12.4'
		},
		direct_margin: { rate: '0.38', under_target: true },
		reseller_margin: { rate: '0.49', under_target: null }
	});
	await open(page, api, '/products/1/versions/2/variants/1');
	const block = (label: string) => page.getByText(label, { exact: true }).first().locator('../..');
	const labelHint = (label: string) =>
		page.getByText(label, { exact: true }).first().locator('..').getByRole('button');
	const tooltip = page.locator('[data-slot="tooltip-content"]:visible').last();
	async function incompleteHint(button: Locator) {
		await expect(button.locator('svg.lucide-triangle-alert')).toBeVisible();
		await expect(button).toHaveClass(/text-muted-foreground/);
		await button.hover();
		await expect(tooltip).toHaveText('Coût incomplet');
	}
	const cost = block('Coût de fabrication');
	await expect(cost).toContainText('≥ 12,40 €');
	await expect(cost.getByRole('button')).toHaveCount(1);
	await labelHint('Coût de fabrication').hover();
	await expect(tooltip).toContainText('Impression');
	await expect(tooltip).toContainText('6,00 €');
	await incompleteHint(
		page
			.getByRole('heading', { name: 'NUV-LAM-M-CA' })
			.locator('..')
			.getByRole('button', { name: "Plus d'informations" })
	);
	const direct = block('Marge directe');
	await expect(direct).toContainText('≤ 38 %');
	await expect(direct.locator('span.text-warning')).toHaveText('≤ 38 %');
	await expect(direct.getByRole('button')).toHaveCount(1);
	await expect(labelHint('Marge directe').locator('svg.lucide-info')).toBeVisible();
	await labelHint('Marge directe').hover();
	await expect(tooltip).toHaveText('Objectif : 70 %');
	await expect(block('Marge revendeur').locator('.text-warning')).toHaveCount(0);
	await labelHint('Marge revendeur').hover();
	await expect(tooltip).toHaveText('Objectif : 45 %');
	await block('Prix HT').getByRole('button').hover();
	await expect(tooltip).toContainText('54,00 €');
	await page.getByRole('cell').getByRole('button', { name: 'Coût', exact: true }).hover();
	await expect(tooltip).toContainText('aucune offre');
	await expect(page.getByRole('row').filter({ hasText: 'Boîte kraft' })).toContainText('0,40 €');
	await page.getByRole('columnheader', { name: 'Coût' }).getByRole('button').click();
	await page.getByRole('columnheader', { name: 'Coût' }).getByRole('button').click();
	await expect(recipeElements(page)).toHaveText(['Boîte kraft', 'Câble textile']);

	await page.getByRole('link', { name: 'Lampe Nuvo' }).click();
	await expect(block('Prix HT')).toContainText('120,00 € – 157,50 €');
	await expect(block('Coût de fabrication').getByRole('button')).toHaveCount(0);
	const incomplete = variantRow(page, 'NUV-LAM-M-CA');
	await expect(incomplete).toContainText('≥ 12,40 €');
	await incompleteHint(
		incomplete.getByRole('cell').filter({ hasText: 'NUV-LAM-M-CA' }).getByRole('button')
	);
	await expect(
		incomplete.getByRole('cell').filter({ hasText: '≤ 38 %' }).getByRole('button')
	).toHaveCount(0);
	await expect(
		variantRow(page, 'NUV-LAM-L-LI')
			.getByRole('cell')
			.filter({ hasText: 'NUV-LAM-L-LI' })
			.getByRole('button')
	).toHaveCount(0);
	await page
		.getByRole('columnheader', { name: /Marge directe/ })
		.getByRole('button')
		.hover();
	await expect(tooltip).toHaveText('Objectif : 70 %');
	await expect(page.locator('#product-reseller-price')).toHaveText('71,59 €');
	await page.locator('#product-price').fill('220');
	await page.locator('#product-price').press('Tab');
	await expect(page.locator('#product-reseller-price')).toHaveText('100,00 €');

	await breadcrumb(page).click();
	const product = rows(page).first();
	await expect(product).toContainText('≥ 120,00 €');
	await expect(product).toContainText('≤ 38 %');
	await expect(
		product.getByRole('cell').filter({ hasText: '≤ 38 %' }).getByRole('button')
	).toHaveCount(0);
	await incompleteHint(
		product.getByRole('cell').filter({ hasText: 'Lampe Nuvo' }).getByRole('button')
	);
	await page
		.getByRole('columnheader', { name: /Marge revendeur/ })
		.getByRole('button')
		.hover();
	await expect(tooltip).toHaveText('Objectif : 45 %');
	await page.setViewportSize({ width: 800, height: 800 });
	await expect(page.getByRole('columnheader', { name: 'Marge directe' })).toHaveCount(0);
});

test('a negative margin uses the error colour, but zero below target only warns', async ({
	page
}) => {
	const api = withLamp([['M', 'Café']]);
	api.variantFigures.set(1, {
		product_variant_id: 1,
		price: '20',
		reseller_price: '16',
		complete: true,
		unpriced_lines: 0,
		manufacturing_cost: {
			printing: '0',
			materials: '0',
			packaging: '0',
			labour: '20',
			total: '20'
		},
		direct_margin: { rate: '0', under_target: true },
		reseller_margin: { rate: '-0.25', under_target: true }
	});
	await open(page, api, '/products/1/versions/2/variants/1');
	const negative = page.getByText('-25 %', { exact: true });
	await expect(negative).toHaveClass(/text-destructive/);
	await expect(negative).not.toHaveClass(/text-warning/);
	const zero = page.getByText('0 %', { exact: true });
	await expect(zero).toHaveClass(/text-warning/);
	await expect(zero).not.toHaveClass(/text-destructive/);
});

test('adds a variant and a copy, keeping their SKUs while their values change', async ({
	page
}) => {
	const api = withLamp();
	const dialog = page.getByRole('dialog', { name: 'Nouvelle variante' });
	const sku = dialog.locator('#variant-sku');

	await open(page, api, '/products/1');
	await page.getByRole('button', { name: 'Nouvelle variante' }).click();
	await expect(sku).toHaveText('NUV-LAM-M-CA');
	await pickValue(page, dialog, 'Taille', 'L');
	await expect(sku).toHaveText('NUV-LAM-L-CA');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/products\/1\/versions\/2\/variants\/1$/);
	await expect(page.getByRole('heading', { name: 'NUV-LAM-L-CA' })).toBeVisible();
	await expect(page.getByRole('navigation', { name: "Fil d'Ariane" })).toHaveText(
		/^Produits\s*Lampe Nuvo\s*NUV-LAM-L-CA$/
	);

	// The fields save when left, and a click on the photo changes it.
	await page.locator('#variant-price').fill('189');
	await page.locator('#variant-weight').fill('1100');
	await page.locator('#variant-weight').blur();
	await page
		.locator('input[type=file]')
		.setInputFiles({ name: 'lampe.png', mimeType: 'image/png', buffer: Buffer.from('png') });
	await expect(page.getByRole('img', { name: 'NUV-LAM-L-CA' })).toBeVisible();
	await expect
		.poll(() => api.variants[0])
		.toMatchObject({ price: '189', weight: '1100', photo_file_id: expect.any(Number) });

	await page.getByRole('link', { name: 'Lampe Nuvo' }).click();
	await expect(variantRow(page, 'NUV-LAM-L-CA')).toContainText('L · Café');
	await expect(variantRow(page, 'NUV-LAM-L-CA')).toContainText('189,00 €');
	await variantRow(page, 'NUV-LAM-L-CA').getByRole('button', { name: 'Dupliquer' }).click();

	const copy = page.getByRole('dialog', { name: 'Dupliquer' });

	// A copy with its source's values cannot be created.
	await expect(copy.locator('#variant-sku')).toHaveText('NUV-LAM-L-CA');
	await expect(copy.getByText('Une autre variante a déjà ces options.')).toBeVisible();
	await expect(copy.getByRole('button', { name: 'Créer' })).toBeDisabled();
	await pickValue(page, copy, 'Couleur', 'Blé');
	await expect(copy.locator('#variant-sku')).toHaveText('NUV-LAM-L-BL');
	await expect(
		copy.getByLabel('Reprendre sa photo, ses caractéristiques et son prix')
	).toBeChecked();
	await copy.getByRole('button', { name: 'Créer' }).click();

	await expect(page.getByRole('heading', { name: 'NUV-LAM-L-BL' })).toBeVisible();
	expect(api.variants[1]).toMatchObject({ price: '189', weight: '1100' });
	expect(api.variants[1].photo_file_id).not.toBe(api.variants[0].photo_file_id);

	// L Café becomes L Lin: its SKU stays, and the one its values make is free.
	await page.goto('/products/1/versions/2/variants/1');
	await pickValue(page, page.locator('main'), 'Couleur', 'Lin');
	await expect(page.getByRole('button', { name: 'Régénérer le SKU' })).toBeVisible();
	await expect(page.getByRole('heading', { name: 'NUV-LAM-L-CA' })).toBeVisible();

	// L Blé becomes L Café, whose SKU L Lin still has.
	await page.goto('/products/1/versions/2/variants/2');
	await pickValue(page, page.locator('main'), 'Couleur', 'Café');
	const cafe = api.referentials.find((item) => item.name === 'Couleur')!.entries[0];

	await expect.poll(() => api.variants[1].values[1].value_id).toBe(cafe.id);
	await page.reload();
	await expect(page.getByRole('combobox', { name: 'Couleur' })).toHaveText('Café');
	await expect(page.getByRole('heading', { name: 'NUV-LAM-L-BL' })).toBeVisible();
	await expect(page.getByRole('button', { name: 'Régénérer le SKU' })).toHaveCount(0);

	await page.goto('/products/1/versions/2/variants/1');
	await page.getByRole('button', { name: 'Régénérer le SKU' }).click();
	await expect(page.getByRole('heading', { name: 'NUV-LAM-L-LI' })).toBeVisible();
	await expect(page.getByRole('button', { name: 'Régénérer le SKU' })).toHaveCount(0);
	expect(api.variants.map((variant) => variant.sku)).toEqual(['NUV-LAM-L-LI', 'NUV-LAM-L-BL']);
});

test('a copy can leave out its photo, characteristics and price', async ({ page }) => {
	const api = withLamp([['M', 'Café']]);

	api.variants[0].price = '140';
	api.variants[0].weight = '750';
	await open(page, api, '/products/1');
	await variantRow(page, 'NUV-LAM-M-CA').getByRole('button', { name: 'Dupliquer' }).click();

	const copy = page.getByRole('dialog', { name: 'Dupliquer' });

	await pickValue(page, copy, 'Taille', 'L');
	await copy.getByLabel('Reprendre sa photo, ses caractéristiques et son prix').click();
	await copy.getByRole('button', { name: 'Créer' }).click();
	await expect(page.getByRole('heading', { name: 'NUV-LAM-L-CA' })).toBeVisible();
	await expect(page.locator('#variant-price')).toHaveValue('');
	expect(api.variants[1]).toMatchObject({ price: null, weight: null });
});

test('lists, searches, sorts and deletes the variants of the current version', async ({ page }) => {
	const api = withLamp([
		['M', 'Café'],
		['M', 'Blé'],
		['L', 'Lin']
	]);

	await open(page, api, '/products/1');
	await expect(page.getByRole('link', { name: /^NUV-LAM-/ })).toHaveText([
		'NUV-LAM-L-LI',
		'NUV-LAM-M-BL',
		'NUV-LAM-M-CA'
	]);

	await page.getByPlaceholder('Rechercher…').fill('blé');
	await expect(page.getByRole('link', { name: /^NUV-LAM-/ })).toHaveText(['NUV-LAM-M-BL']);
	await page.getByPlaceholder('Rechercher…').fill('');
	await page.getByRole('button', { name: 'SKU' }).click();
	await page.getByRole('button', { name: 'SKU' }).click();
	await expect(page.getByRole('link', { name: /^NUV-LAM-/ }).first()).toHaveText('NUV-LAM-M-CA');

	await variantRow(page, 'NUV-LAM-M-BL').getByRole('button', { name: 'Supprimer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('Supprimer NUV-LAM-M-BL ?');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(variantRow(page, 'NUV-LAM-M-BL')).toHaveCount(0);
	expect(api.variants.map((variant) => variant.sku)).toEqual(['NUV-LAM-M-CA', 'NUV-LAM-L-LI']);

	await variantRow(page, 'NUV-LAM-L-LI').getByRole('cell').nth(2).click();
	await expect(page).toHaveURL(/\/products\/1\/versions\/2\/variants\/3$/);
});

test('unpicking a value or removing an option lists the variants deleted with it', async ({
	page
}) => {
	const api = withLamp([
		['M', 'Café'],
		['L', 'Café'],
		['M', 'Blé']
	]);
	const confirmation = page.getByRole('alertdialog');

	await open(page, api, '/products/1');
	await page.locator('#option-1-values').click();
	await page.getByRole('option', { name: 'Café', exact: true }).click();
	await expect(confirmation).toContainText('Supprimer Café ?');
	await expect(confirmation).toContainText('NUV-LAM-L-CA');
	await expect(confirmation).toContainText('NUV-LAM-M-CA');
	await expect(confirmation).not.toContainText('NUV-LAM-M-BL');
	// The list of values closes, so it cannot cover the confirmation.
	await expect(page.getByRole('listbox')).toBeHidden();
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(page.getByRole('link', { name: /^NUV-LAM-/ })).toHaveText(['NUV-LAM-M-BL']);
	expect(api.variants.map((variant) => variant.sku)).toEqual(['NUV-LAM-M-BL']);

	await page.getByRole('heading', { name: 'Lampe Nuvo' }).click();
	await expect(page.getByRole('listbox')).toBeHidden();

	// A value no variant takes goes without asking.
	await pickValues(page, '#option-1-values', ['Lin']);
	await expect(page.locator('#option-1-values')).toHaveText('Blé');

	await page
		.getByRole('row')
		.filter({ has: page.locator('#option-0-name') })
		.getByRole('button', { name: 'Retirer' })
		.click();
	await expect(confirmation).toContainText('NUV-LAM-M-BL');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(page.getByText('Aucune variante')).toBeVisible();
	expect(api.variants).toEqual([]);
});

test('a new version starts from the variants of the previous one, which keep their SKUs', async ({
	page
}) => {
	const api = withLamp([
		['M', 'Café'],
		['L', 'Lin']
	]);

	await open(page, api, '/products/1');
	await addVersion(page);
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v3');
	await expect(page.getByRole('link', { name: /^NUV-LAM-/ })).toHaveText([
		'NUV-LAM-L-LI',
		'NUV-LAM-M-CA'
	]);
	await expect(variantRow(page, 'NUV-LAM-M-CA')).toContainText('M · Café');

	const lamp = api.products[0];

	expect(
		api.variants.filter((variant) => variant.product_version_id === lamp.current_version_id)
	).toHaveLength(2);
});

test('the Products list counts the variants and unfolds them, each opening its page', async ({
	page
}) => {
	const api = withLamp([
		['M', 'Café'],
		['L', 'Lin']
	]);

	api.variants[1].price = '189';
	await open(page, api);

	const lamp = rows(page).first();

	await expect(lamp).toContainText('Lampe Nuvo');
	await expect(lamp.getByRole('cell').nth(5)).toHaveText('2');
	await expect(lamp).toContainText('≥ 157,50 €');
	await lamp.getByRole('button', { name: 'Afficher les variantes de Lampe Nuvo' }).click();
	await expect(rows(page)).toHaveCount(3);
	await expect(rows(page).nth(1)).toContainText('NUV-LAM-L-LI');
	await expect(rows(page).nth(1)).toContainText('L · Lin');
	await expect(rows(page).nth(1)).toContainText('189,00 €');
	await expect(rows(page).nth(2)).toContainText('NUV-LAM-M-CA');

	await rows(page).nth(1).getByRole('cell').nth(1).click();
	await expect(page).toHaveURL(/\/products\/1\/versions\/2\/variants\/2$/);
	await expect(page.getByRole('heading', { name: 'NUV-LAM-L-LI' })).toBeVisible();
});

/** Adds a line using `element` to the recipe shown, with the colour of its filament for a printed piece, and how much it takes. */
async function addRecipeLine(page: Page, element: string, quantity: string, filament?: string) {
	await page.getByRole('button', { name: 'Nouvel élément' }).click();
	await page.locator('#line-new-element').click();
	await page.getByRole('option', { name: element, exact: true }).click();
	if (filament) {
		await page.locator('#line-new-filament').click();
		await page.getByRole('option', { name: filament, exact: true }).click();
	}
	await page.locator('#line-new-quantity').fill(quantity);
	await page.getByRole('button', { name: 'Valider la ligne' }).click();
	await expect(page.locator('#line-new-element')).toHaveCount(0);
}

test('previews the cost of a complete recipe line without saving it', async ({ page }) => {
	const api = withLamp([['M', 'Café']]);
	api.recipeCostPreview = { cost: { best_price: '1.21', best_quality: '1.98' } };
	await open(page, api, '/products/1/versions/2/variants/1');
	await page.getByRole('button', { name: 'Nouvel élément' }).click();
	await page.locator('#line-new-element').click();
	await page.getByRole('option', { name: 'Câble textile', exact: true }).click();
	await page.locator('#line-new-quantity').fill('150');
	await expect(
		page.getByRole('row').filter({ has: page.locator('#line-new-element') })
	).toContainText('1,98 €');
	expect(api.recipeLines).toHaveLength(0);
});

/** The elements of the recipe shown, in the order of its rows. */
function recipeElements(page: Page) {
	return page.locator('[id^="line-"][id$="-element"]');
}

/** The recipe of the variant `variant` in the fake API: what each line uses, and how much of it. */
function recipeOf(api: FakeApi, variant: number) {
	return api.recipeLines
		.filter((line) => line.product_variant_id === variant)
		.map((line) =>
			line.kind === 'printed_piece'
				? {
						kind: line.kind,
						printed_piece_id: line.printed_piece_id,
						printed_piece_version_id: line.printed_piece_version_id,
						filament_id: line.filament_id,
						count: line.count
					}
				: { kind: line.kind, material_id: line.material_id, quantity: line.quantity }
		);
}

test('saves the recipe through the API, grouped, and edits and removes its lines', async ({
	page
}) => {
	const api = withLamp([['M', 'Café']]);

	await open(page, api, '/products/1/versions/2/variants/1');
	await expect(page.getByText("Rien pour l'instant")).toBeVisible();

	// Lines take the units of their element and show no cost.
	await addRecipeLine(page, 'Boîte kraft', '1');
	await addRecipeLine(page, 'NUV-SOCLE-M', '1', 'Sable');
	await expect(page.locator('[id^="line-"][id$="-filament"]')).toHaveText('Filix PLA Sable');
	await addRecipeLine(page, 'Câble textile', '150');
	await expect(page.getByRole('columnheader', { name: 'Coût' })).toBeVisible();
	await expect(recipeElements(page)).toHaveText(['NUV-SOCLE-M', 'Câble textile', 'Boîte kraft']);
	expect(recipeOf(api, 1)).toEqual([
		{ kind: 'material', material_id: 2, quantity: '1' },
		{
			kind: 'printed_piece',
			printed_piece_id: 1,
			printed_piece_version_id: 2,
			filament_id: 1,
			count: 1
		},
		{ kind: 'material', material_id: 1, quantity: '1.5' }
	]);

	// The lines stay, grouped, and each field saves as it changes.
	await page.reload();
	await expect(recipeElements(page)).toHaveText(['NUV-SOCLE-M', 'Câble textile', 'Boîte kraft']);
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v2');
	await page.getByRole('combobox', { name: 'Version' }).click();
	await page.getByRole('option', { name: 'v1', exact: true }).click();
	await page.locator('[id^="line-"][id$="-quantity"]').nth(0).fill('3');
	await page.locator('[id^="line-"][id$="-quantity"]').nth(0).blur();
	await page.locator('[id^="line-"][id$="-quantity"]').nth(1).fill('200');
	await page.locator('[id^="line-"][id$="-quantity"]').nth(1).blur();
	await page.locator('[id^="line-"][id$="-filament"]').click();
	await page.getByRole('option', { name: 'Ardoise', exact: true }).click();
	await expect
		.poll(() => recipeOf(api, 1))
		.toEqual([
			{ kind: 'material', material_id: 2, quantity: '1' },
			{
				kind: 'printed_piece',
				printed_piece_id: 1,
				printed_piece_version_id: 1,
				filament_id: 2,
				count: 3
			},
			{ kind: 'material', material_id: 1, quantity: '2' }
		]);

	// The table sorts by a column, then removes a line once confirmed.
	await page.getByRole('button', { name: 'Élément', exact: true }).click();
	await expect(recipeElements(page)).toHaveText(['Boîte kraft', 'Câble textile', 'NUV-SOCLE-M']);
	await page
		.getByRole('row')
		.filter({ hasText: 'Boîte kraft' })
		.getByRole('button', { name: 'Retirer' })
		.click();
	await page.getByRole('alertdialog').getByRole('button', { name: 'Supprimer' }).click();
	await expect(recipeElements(page)).toHaveText(['Câble textile', 'NUV-SOCLE-M']);
	expect(recipeOf(api, 1)).toHaveLength(2);
});

test('refuses a second line of the same element, telling why on its row', async ({ page }) => {
	const api = withLamp([['M', 'Café']]);
	const taken = 'Cette variante a déjà une ligne de cet élément : modifiez plutôt sa quantité.';

	await open(page, api, '/products/1/versions/2/variants/1');
	await addRecipeLine(page, 'Câble textile', '150');
	await addRecipeLine(page, 'NUV-SOCLE-M', '1', 'Sable');
	await addRecipeLine(page, 'NUV-SOCLE-M', '1', 'Ardoise');

	// A second line of the same material stays apart with the reason.
	await page.getByRole('button', { name: 'Nouvel élément' }).click();
	await page.locator('#line-new-element').click();
	await page.getByRole('option', { name: 'Câble textile', exact: true }).click();
	await page.locator('#line-new-quantity').fill('50');
	await page.getByRole('button', { name: 'Valider la ligne' }).click();
	await expect(
		page.getByRole('row').filter({ has: page.locator('#line-new-element') })
	).toContainText(taken);
	expect(recipeOf(api, 1)).toHaveLength(3);

	// A piece printed in the filament of another line of its version is refused on its row.
	const slateLine = api.recipeLines.find(
		(line) => line.kind === 'printed_piece' && line.filament_id === 2
	);
	const slate = page
		.getByRole('row')
		.filter({ has: page.locator(`#line-${slateLine?.id}-filament`) });

	await slate.locator('[id$="-filament"]').click();
	await page.getByRole('option', { name: 'Sable', exact: true }).click();
	await expect(slate).toContainText(taken);
	await expect(slate.locator('[id$="-filament"]')).toContainText('Ardoise');
	expect(recipeOf(api, 1).filter((line) => line.kind === 'printed_piece')).toEqual([
		expect.objectContaining({ filament_id: 1 }),
		expect.objectContaining({ filament_id: 2 })
	]);
});

test('a new variant can start from another recipe, and a copy takes its recipe unless unticked', async ({
	page
}) => {
	const api = withLamp([['M', 'Café']]);

	api.addRecipeLine(1, { kind: 'material', material_id: 1, quantity: '1.5' });
	api.addRecipeLine(1, { kind: 'material', material_id: 2, quantity: '1' });
	await open(page, api, '/products/1');

	// A new variant starts with an empty recipe unless another one is picked.
	await page.getByRole('button', { name: 'Nouvelle variante' }).click();

	const dialog = page.getByRole('dialog', { name: 'Nouvelle variante' });

	await pickValue(page, dialog, 'Taille', 'L');
	await expect(dialog.getByRole('combobox', { name: 'Recette de départ' })).toHaveText(
		'Recette vide'
	);
	await dialog.getByRole('combobox', { name: 'Recette de départ' }).click();
	await page.getByRole('option', { name: 'NUV-LAM-M-CA' }).click();
	await dialog.getByRole('button', { name: 'Créer' }).click();
	await expect(page.getByRole('heading', { name: 'NUV-LAM-L-CA' })).toBeVisible();
	await expect(recipeElements(page)).toHaveText(['Câble textile', 'Boîte kraft']);
	expect(recipeOf(api, 2)).toEqual(recipeOf(api, 1));

	// A copy takes the recipe of its source, unless unticked.
	await page.getByRole('link', { name: 'Lampe Nuvo' }).click();
	await variantRow(page, 'NUV-LAM-M-CA').getByRole('button', { name: 'Dupliquer' }).click();

	let copy = page.getByRole('dialog', { name: 'Dupliquer' });

	await expect(copy.getByLabel('Copier la recette')).toBeChecked();
	await pickValue(page, copy, 'Couleur', 'Blé');
	await copy.getByRole('button', { name: 'Créer' }).click();
	await expect(page.getByRole('heading', { name: 'NUV-LAM-M-BL' })).toBeVisible();
	await expect(recipeElements(page)).toHaveText(['Câble textile', 'Boîte kraft']);

	await page.getByRole('link', { name: 'Lampe Nuvo' }).click();
	await variantRow(page, 'NUV-LAM-M-CA').getByRole('button', { name: 'Dupliquer' }).click();
	copy = page.getByRole('dialog', { name: 'Dupliquer' });
	await pickValue(page, copy, 'Couleur', 'Lin');
	await copy.getByLabel('Copier la recette').click();
	await copy.getByRole('button', { name: 'Créer' }).click();
	await expect(page.getByRole('heading', { name: 'NUV-LAM-M-LI' })).toBeVisible();
	await expect(page.getByText("Rien pour l'instant")).toBeVisible();
	expect(recipeOf(api, 4)).toEqual([]);
});
