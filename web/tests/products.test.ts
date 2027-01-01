import { readFileSync } from 'node:fs';

import type { Locator, Page } from '@playwright/test';

import type { components } from '../src/lib/api/schema.js';
import { fakeProductDeletionImpact } from './fake-api.js';
import { created, upload, type Client } from './seed.js';
import { expect, test } from './services.js';

type BuiltinReferential = components['schemas']['BuiltinReferential'];
type NewEnvironment = components['schemas']['Environment'];

const SAMPLE = readFileSync('static/samples/sample.3mf');

const workshop: NewEnvironment = {
	name: 'Atelier',
	electricity_price: '0.2',
	usage: '0.5',
	labour_rate: '20'
};

type ProductSeed = {
	category: string;
	collection: string;
	name?: string;
	versions?: number;
};

async function fileText(api: Client, id: number) {
	return created(
		await api.GET('/api/files/{file_id}/content', {
			params: { path: { file_id: id } },
			parseAs: 'text'
		})
	);
}

async function builtinEntries(api: Client, builtin: BuiltinReferential) {
	const referentials = created(await api.GET('/api/referentials'));
	const ref = referentials.find((item) => 'builtin' in item && item.builtin === builtin)!;

	return created(
		await api.GET('/api/referentials/{referential_id}/entries', {
			params: { path: { referential_id: ref.id } }
		})
	);
}

async function customReferentials(api: Client) {
	const referentials = created(await api.GET('/api/referentials'));

	return referentials.filter((item) => 'name' in item);
}

async function entriesOf(api: Client, referentialId: number) {
	return created(
		await api.GET('/api/referentials/{referential_id}/entries', {
			params: { path: { referential_id: referentialId } }
		})
	);
}

async function productOf(api: Client, id: number) {
	return created(
		await api.GET('/api/products/{product_id}', { params: { path: { product_id: id } } })
	);
}

async function allProducts(api: Client) {
	return created(await api.GET('/api/products')).records;
}

async function productVersions(api: Client, id: number) {
	return created(
		await api.GET('/api/products/{product_id}/versions', { params: { path: { product_id: id } } })
	);
}

async function currentVersionOf(api: Client, productId: number) {
	const product = await productOf(api, productId);
	if (!product.current_version_id) return null;

	return created(
		await api.GET('/api/products/{product_id}/versions/{product_version_id}', {
			params: { path: { product_id: productId, product_version_id: product.current_version_id } }
		})
	);
}

async function filesOf(api: Client, productId: number, versionId: number) {
	const [links, fileTypes] = await Promise.all([
		api.GET('/api/products/{product_id}/versions/{product_version_id}/files', {
			params: { path: { product_id: productId, product_version_id: versionId } }
		}),
		builtinEntries(api, 'file_type')
	]);
	const records = created(links);

	return Promise.all(
		records.map(async (link) => {
			const stored = created(
				await api.GET('/api/files/{file_id}', { params: { path: { file_id: link.id } } })
			);
			const type = fileTypes.find((entry) => entry.id === link.file_type_id)?.name ?? null;

			return { name: stored.name, type };
		})
	);
}

async function optionsOf(api: Client, productId: number, versionId: number) {
	const [options, referentials] = await Promise.all([
		api.GET('/api/products/{product_id}/versions/{product_version_id}/options', {
			params: { path: { product_id: productId, product_version_id: versionId } }
		}),
		customReferentials(api)
	]);

	return Promise.all(
		created(options).map(async (option) => {
			const ref = referentials.find((item) => item.id === option.referential_id)!;
			const entries = await entriesOf(api, ref.id);

			return {
				name: option.name,
				attribute: ref.name,
				values: option.value_ids.map((id) => entries.find((entry) => entry.id === id)!.name)
			};
		})
	);
}

async function variantsOf(api: Client, productId: number, versionId: number) {
	return created(
		await api.GET('/api/products/{product_id}/versions/{product_version_id}/variants', {
			params: { path: { product_id: productId, product_version_id: versionId } }
		})
	);
}

/** Seeds the products `products`, made in the workshop, the only environment unless `environments` lists others. */
async function seedProducts(
	api: Client,
	products: ProductSeed[],
	environments: NewEnvironment[] = [workshop]
) {
	const envs = [];
	for (const body of environments)
		envs.push(created(await api.POST('/api/environments', { body })));

	for (const item of products) {
		const product = created(
			await api.POST('/api/products', {
				body: {
					category: { name: item.category },
					collection: { name: item.collection },
					...(item.name ? { name: item.name } : {})
				}
			})
		);

		for (let i = 0; i < (item.versions ?? 1); i++) {
			created(
				await api.POST('/api/products/{product_id}/versions', {
					params: { path: { product_id: product.id } },
					body: {
						reseller_divider: '2.2',
						labour_time: '1800',
						environment_id: envs[0].id
					}
				})
			);
		}
	}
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

/** Opens the picker via `trigger`, imports `content` and links it. */
async function importAndPick(page: Page, trigger: Locator, content: ReturnType<typeof file>) {
	await trigger.click();

	const dialog = page.getByRole('dialog', { name: 'Choisir un fichier' });
	const chooser = page.waitForEvent('filechooser');

	await dialog.getByRole('button', { name: 'Importer un fichier' }).click();
	await (await chooser).setFiles(content);
	await dialog.getByRole('button', { name: 'Sélectionner', exact: true }).click();
	await expect(dialog).toBeHidden();
}

/** Section containing the heading `title`. */
function section(page: Page, title: string) {
	return page.locator('section').filter({ has: page.getByRole('heading', { name: title }) });
}

/** Adds a 3D model to the version shown. */
async function addModel(page: Page, content: ReturnType<typeof file>) {
	await importAndPick(
		page,
		section(page, 'Modèle 3D').getByRole('button', { name: 'Ajouter un modèle' }),
		content
	);
}

/** Adds a file to the version shown. */
async function addFile(page: Page, content: ReturnType<typeof file>) {
	await importAndPick(
		page,
		section(page, 'Fichiers').getByRole('button', { name: 'Ajouter un fichier' }),
		content
	);
}

/**
 * Adds a version to the product shown starting from the description and
 * files of the current one or not.
 */
async function addVersion(page: Page, copyDetails = true) {
	await page.getByRole('button', { name: 'Nouvelle version' }).click();

	const dialog = page.getByRole('dialog', { name: 'Nouvelle version' });

	await expect(dialog.locator('#version-price')).toHaveCount(0);
	if (!copyDetails) await dialog.getByLabel('Reprendre la description et les fichiers').click();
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

test('lists products with their current version and no price before adding variants, and opens one', async ({
	page,
	api
}) => {
	await seedProducts(api, [
		{ category: 'Lampe', collection: 'Orbit', name: 'Mono', versions: 2 },
		{ category: 'Suspension', collection: 'Vela' },
		{ category: 'Table', collection: 'Orbit', name: 'Sol' }
	]);

	await page.goto('/products');

	await expect(rows(page)).toHaveCount(3);
	await expect(rows(page).nth(0)).toContainText('Lampe Orbit Mono');
	await expect(rows(page).nth(0)).toContainText('v2');
	await expect(rows(page).nth(0).getByRole('cell').nth(7)).toHaveText('—');
	await expect(rows(page).nth(1)).toContainText('Suspension Vela');
	await expect(rows(page).nth(1).getByRole('cell').nth(7)).toHaveText('—');
	await expect(rows(page).nth(2)).toContainText('Table Orbit Sol');

	await page.getByPlaceholder('Rechercher…').fill('vela');
	await expect(rows(page)).toHaveCount(1);
	await page.getByPlaceholder('Rechercher…').fill('');

	await rows(page).nth(0).getByRole('cell').nth(3).click();
	await expect(page).toHaveURL(/\/products\/1$/);
	await expect(page.getByRole('heading', { name: 'Lampe Orbit Mono' })).toBeVisible();
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v2');
	await expect(page.locator('#product-divider')).toBeVisible();
});

test('filters by hidden columns and resets filters independently of search', async ({
	page,
	api
}) => {
	await seedProducts(api, [
		{ category: 'Lampe', collection: 'Orbit', name: 'Mono' },
		{ category: 'Lampe', collection: 'Vela' },
		{ category: 'Table', collection: 'Orbit', name: 'Sol' }
	]);
	await page.goto('/products');
	await expect(rows(page)).toHaveCount(3);
	await page.getByRole('button', { name: 'Colonnes' }).click();
	const collection = page.getByRole('menuitemcheckbox', { name: 'Collection' });
	await expect(collection).toBeChecked();
	await collection.click();
	await page.keyboard.press('Escape');
	await expect(page.getByRole('columnheader', { name: 'Collection' })).toHaveCount(0);
	await page.getByRole('searchbox').fill('Lampe');
	await page.getByRole('button', { name: 'Filtres' }).click();
	await page.getByRole('combobox', { name: 'Collection' }).click();
	await page.getByRole('option', { name: 'Orbit' }).click();
	await expect(rows(page)).toHaveCount(1);
	await expect(rows(page).first()).toContainText('Mono');
	await expect(page.getByText('1 produit', { exact: true })).toBeVisible();
	await page.getByRole('button', { name: 'Réinitialiser' }).click();
	await expect(rows(page)).toHaveCount(2);
	await page.keyboard.press('Escape');
	await expect(page.getByRole('searchbox')).toHaveValue('Lampe');
});

test('a blank variant price stays unset and zero is a price', async ({ page, api }) => {
	await seedLamp(api);
	await page.goto('/products/1');
	const block = (label: string) => page.getByText(label, { exact: true }).first().locator('../..');
	await expect(block('Prix HT')).toContainText('—');
	await expect(page.locator('#product-price, #product-reseller-price')).toHaveCount(0);
	await page.getByRole('button', { name: 'Nouvelle variante' }).click();
	const price = page.locator('#variant-price');
	await expect(price).toHaveValue('');
	const ttc = page.locator('#variant-price-including-vat');
	await expect(ttc).toHaveAttribute('aria-readonly', 'true');
	await expect(ttc).toHaveText('—');
	await price.fill('16.625');
	await expect(ttc).toHaveText('19,95 €');
	await price.fill('16.6583333333');
	await expect(ttc).toHaveText('19,99 €');
	await price.clear();
	await expect(ttc).toHaveText('—');
	await page.getByRole('dialog').getByRole('button', { name: 'Créer' }).click();
	await expect(page.getByRole('heading', { name: 'NUV-LAM-M-CA' })).toBeVisible();
	await expect(
		page.getByRole('button', { name: 'Modifier le prix par défaut de la version' })
	).toHaveCount(0);
	const reseller = page.locator('#variant-reseller-price');
	await expect(reseller).toHaveAttribute('aria-readonly', 'true');
	await expect(reseller).toHaveText('—');
	await expect(block('Marge directe')).toContainText('—');
	await expect(block('Marge revendeur')).toContainText('—');
	await page.getByRole('link', { name: 'Lampe Nuvo' }).click();
	await expect(block('Prix HT')).toContainText('1 sans prix');
	await variantRow(page, 'NUV-LAM-M-CA').getByRole('link').click();
	await price.fill('0');
	await price.press('Tab');
	await expect(reseller).toHaveText('0,00 €');
	await page.reload();
	await expect(price).toHaveValue('0');
	await expect(ttc).toHaveText('0,00 €');
	await page.getByRole('link', { name: 'Lampe Nuvo' }).click();
	await expect(block('Prix HT')).toContainText('0,00 €');
	await expect(block('Prix HT')).not.toContainText('sans prix');
	await variantRow(page, 'NUV-LAM-M-CA').getByRole('button', { name: "Changer l'état" }).click();
	await page.getByRole('menuitemradio', { name: 'Archivé' }).click();
	await expect(block('Prix HT')).toContainText('—');
	await expect(block('Prix HT')).not.toContainText('sans prix');
	await page.goto('/products');
	await expect(rows(page).first().getByRole('cell').nth(7)).toHaveText('—');
});

test('TTC follows the global VAT rate without changing the exact HT price', async ({
	page,
	api
}) => {
	await seedLamp(api, [['M', 'Café', '16.6583333333']]);
	await page.goto('/products/1/versions/2/variants/1');
	const ttc = page.getByRole('textbox', { name: 'Prix public TTC' });
	await expect(ttc).toHaveText('19,99 €');
	await page.locator('#variant-weight').fill('123');
	await page.locator('#variant-weight').blur();
	await expect
		.poll(async () => (await variantsOf(api, 1, 2))[0])
		.toMatchObject({ weight: '123', price: '16.6583333333' });
	const ht = page.getByRole('spinbutton', { name: 'Prix public HT' });
	await ht.fill('100');
	await expect(ttc).toHaveText('120,00 €');
	await ht.fill('90');
	await expect(ttc).toHaveText('108,00 €');
	const patch = page.waitForRequest(
		(request) => request.method() === 'PATCH' && request.url().endsWith('/variants/1')
	);
	await ht.press('Tab');
	expect((await patch).postDataJSON()).toEqual({ price: '90' });
	await expect.poll(async () => (await variantsOf(api, 1, 2))[0].price).toBe('90');
	created(await api.PATCH('/api/settings', { body: { vat_rate: '0.1' } }));
	await page.reload();
	await expect(ht).toHaveValue('90');
	await expect(ttc).toHaveText('99,00 €');
	await ht.clear();
	await expect(ttc).toHaveText('—');
	await ht.press('Tab');
	await expect.poll(async () => (await variantsOf(api, 1, 2))[0].price).toBeNull();
});

test('an unfinished public price blocks saving until it is corrected or cleared', async ({
	page,
	api
}) => {
	await seedLamp(api, [['M', 'Café', '100']]);
	await page.goto('/products/1/versions/2/variants/1');
	const ht = page.getByRole('spinbutton', { name: 'Prix public HT' });
	await expect(ht).toHaveValue('100');
	await ht.press('End');
	await ht.press('e');
	await expect(ht).toHaveValue('100');
	await ht.press('ControlOrMeta+a');
	await ht.press('-');
	await ht.press('Tab');
	await expect(page.getByText('Saisissez un nombre ou videz le champ du prix.')).toBeVisible();
	await page.locator('#variant-weight').fill('123');
	await page.locator('#variant-weight').blur();
	await expect
		.poll(async () => (await variantsOf(api, 1, 2))[0])
		.toMatchObject({ weight: '123', price: '100' });
	await ht.fill('120');
	await ht.press('Tab');
	await expect.poll(async () => (await variantsOf(api, 1, 2))[0].price).toBe('120');
	await expect(page.locator('#variant-price-including-vat')).toHaveText('144,00 €');

	await page.goto('/products/1');
	await page.getByRole('button', { name: 'Nouvelle variante' }).click();
	const dialog = page.getByRole('dialog');
	const create = dialog.getByRole('button', { name: 'Créer' });
	await pickValue(page, dialog, 'Taille', 'L');
	await expect(create).toBeEnabled();
	const draftPrice = dialog.locator('#variant-price');
	await draftPrice.fill('100');
	await draftPrice.press('End');
	await draftPrice.press('e');
	await expect(draftPrice).toHaveValue('100');
	await draftPrice.press('ControlOrMeta+a');
	await draftPrice.press('-');
	await draftPrice.press('Tab');
	await expect(create).toBeDisabled();
	await draftPrice.press('Backspace');
	await expect(create).toBeEnabled();
});

test('a failed figures refresh does not lose a later edit back to the original pricing setting', async ({
	page,
	api
}) => {
	await seedLamp(api, [['M', 'Café', null]]);
	await page.goto('/products/1');
	const divider = page.locator('#product-divider');
	await expect(divider).toHaveValue('2.2');
	await page.route(
		'**/versions/2/figures',
		(route) => route.fulfill({ status: 503, json: { code: 'unavailable' } }),
		{ times: 1 }
	);
	await divider.fill('2');
	await divider.press('Tab');
	await expect.poll(async () => (await currentVersionOf(api, 1))?.reseller_divider).toBe('2');
	await divider.fill('2.2');
	await divider.press('Tab');
	await expect.poll(async () => (await currentVersionOf(api, 1))?.reseller_divider).toBe('2.2');

	await page.goto('/products/1/versions/2/variants/1');
	const variant = page.locator('#variant-price');
	await expect(variant).toHaveValue('');
	await page.route(
		'**/variants/1/figures',
		(route) => route.fulfill({ status: 503, json: { code: 'unavailable' } }),
		{ times: 1 }
	);
	await variant.fill('170');
	await variant.press('Tab');
	await expect.poll(async () => (await variantsOf(api, 1, 2))[0].price).toBe('170');
	await expect(page.getByText('Coût de fabrication', { exact: true })).toHaveCount(0);
	await variant.fill('');
	await variant.press('Tab');
	await expect.poll(async () => (await variantsOf(api, 1, 2))[0].price).toBeNull();
	await expect(page.getByText('Coût de fabrication', { exact: true })).toBeVisible();
});

test('creates Lampe Orbit with its model and notice, adds a version keeping them, then makes v1 current again', async ({
	page,
	api
}) => {
	await seedProducts(api, []);

	await page.goto('/products');
	await expect(rows(page)).toContainText(["Aucun produit pour l'instant"]);

	await page.getByRole('button', { name: 'Nouveau produit' }).click();

	const dialog = page.getByRole('dialog', { name: 'Nouveau produit' });

	await expect(dialog.getByRole('button', { name: 'Créer' })).toBeDisabled();
	await choose(page, '#product-category', 'Lampe');
	await choose(page, '#product-collection', 'Orbit');
	await expect(dialog.locator('#product-price')).toHaveCount(0);
	await expect(dialog.getByRole('button', { name: 'Créer' })).toBeDisabled();
	// The only environment shows without a choice: the API takes it.
	await expect(dialog.locator('#product-environment')).toHaveText('Atelier');
	const labourTime = dialog.locator('#product-labour-time');
	const create = dialog.getByRole('button', { name: 'Créer' });

	await labourTime.fill('30');
	await expect(create).toBeEnabled();
	await labourTime.clear();
	await expect(create).toBeDisabled();
	await labourTime.fill('30');
	await create.click();

	await expect(page).toHaveURL(/\/products\/1$/);
	await expect(page.getByRole('heading', { name: 'Lampe Orbit' })).toBeVisible();
	expect((await builtinEntries(api, 'product_category')).map((entry) => entry.name)).toEqual([
		'Lampe'
	]);
	expect(await currentVersionOf(api, 1)).toMatchObject({
		number: 1,
		reseller_divider: '2.2',
		labour_time: '1800',
		environment_id: 1
	});

	await addModel(page, file('orbit.3mf', SAMPLE));
	await expect(page.getByText('orbit.3mf')).toBeVisible();
	await addFile(page, file('notice.pdf', 'notice'));
	await expect(page.getByText('notice.pdf')).toBeVisible();

	const model = (await currentVersionOf(api, 1))!.model_file_id!;
	created(
		await api.PATCH('/api/files/{file_id}', {
			params: { path: { file_id: model } },
			body: { name: 'Orbit assembled' }
		})
	);
	await page.reload();
	await expect(page.getByText('Orbit assembled')).toBeVisible();

	await page.getByRole('button', { name: 'Voir en 3D' }).click();
	await expect(
		page
			.getByRole('dialog', { name: 'Lampe Orbit · v1' })
			.getByRole('img', { name: 'Lampe Orbit · v1' })
	).toBeVisible();
	await expect(
		page.getByRole('dialog', { name: 'Lampe Orbit · v1' }).locator('[data-status]')
	).toHaveAttribute('data-status', 'ready');
	await page.keyboard.press('Escape');

	await addVersion(page);
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v2');
	await expect(page.getByText('Orbit assembled')).toBeVisible();
	await expect(page.getByText('notice.pdf')).toBeVisible();

	const [v1, v2] = await productVersions(api, 1);

	expect(v2).toMatchObject({ number: 2 });
	expect(v2.model_file_id).toBe(v1.model_file_id);
	expect(await filesOf(api, 1, v2.id)).toEqual([{ name: 'notice.pdf', type: null }]);

	await chooseVersion(page, 'v1');
	await expect.poll(async () => (await currentVersionOf(api, 1))?.number).toBe(1);

	await breadcrumb(page).click();
	await expect(rows(page).first()).toContainText('Lampe Orbit');
	await expect(rows(page).first()).toContainText('v1');
	await expect(rows(page).first().getByRole('cell').nth(7)).toHaveText('—');
});

test('saves each field when it is left, to the product or its current version', async ({
	page,
	api
}) => {
	await seedProducts(api, [{ category: 'Lampe', collection: 'Orbit' }]);

	await page.goto('/products/1');
	await expect(page.getByRole('heading', { name: 'Lampe Orbit' })).toBeVisible();

	await page.locator('#product-name').fill('Mono');
	await page.locator('#product-divider').fill('2.5');
	await expect(page.getByRole('heading', { name: 'Lampe Orbit Mono' })).toBeVisible();
	await page.locator('#product-description').fill('Lampe à poser en PLA.');
	await page.locator('#product-divider').click();
	await choose(page, '#product-collection', 'Vela');

	await expect(page.getByRole('heading', { name: 'Lampe Vela Mono' })).toBeVisible();

	await expect
		.poll(async () => (await currentVersionOf(api, 1))?.description)
		.toBe('Lampe à poser en PLA.');

	const product = await productOf(api, 1);
	const collections = await builtinEntries(api, 'collection');

	expect(product).toMatchObject({ name: 'Mono', code: 'MON' });
	expect(collections.find((entry) => entry.id === product.collection_id)?.name).toBe('Vela');
	expect((await currentVersionOf(api, 1))?.reseller_divider).toBe('2.5');
	// The only environment shows without a choice.
	await expect(page.locator('#product-environment')).toHaveText('Atelier');
	await expect(page.getByRole('combobox', { name: 'Environnement' })).toHaveCount(0);
});

test('edits the labour time and environment of the current version, its labour cost following them', async ({
	page,
	api
}) => {
	await seedProducts(
		api,
		[{ category: 'Lampe', collection: 'Orbit', versions: 2 }],
		[workshop, { ...workshop, name: 'Annexe', labour_rate: '30' }]
	);
	const [v1] = await productVersions(api, 1);
	const labourCost = page.locator('#product-labour-cost');

	await page.goto('/products/1');
	await expect(page.getByRole('heading', { name: 'Informations et fabrication' })).toBeVisible();
	await expect(labourCost).toHaveText(/^10,00\s€$/);

	await page.locator('#product-labour-time').fill('45');
	await page.locator('#product-divider').click();
	await expect(labourCost).toHaveText(/^15,00\s€$/);
	await page.locator('#product-environment').click();
	await page.getByRole('option', { name: 'Annexe' }).click();
	await expect(labourCost).toHaveText(/^22,50\s€$/);
	expect(await currentVersionOf(api, 1)).toMatchObject({ labour_time: '2700', environment_id: 2 });

	await page.reload();
	await expect(page.locator('#product-labour-time')).toHaveValue('45');
	await expect(page.locator('#product-environment')).toHaveText('Annexe');
	await expect(labourCost).toHaveText(/^22,50\s€$/);

	// Choosing another version makes it current at once and shows its own fields.
	await chooseVersion(page, 'v1');
	await expect.poll(async () => (await productOf(api, 1)).current_version_id).toBe(v1.id);
	await expect(page.locator('#product-labour-time')).toHaveValue('30');
	await expect(page.locator('#product-environment')).toHaveText('Atelier');
	await expect(labourCost).toHaveText(/^10,00\s€$/);
});

test('a STEP model can be downloaded and replaced, but not previewed', async ({ page, api }) => {
	await seedProducts(api, [{ category: 'Lampe', collection: 'Orbit' }]);

	await page.goto('/products/1');
	await addModel(page, file('orbit.step', 'step'));
	await expect(page.getByText('orbit.step')).toBeVisible();
	await expect(page.getByRole('link', { name: 'Télécharger' })).toHaveAttribute('download');

	await page.getByRole('button', { name: 'Voir en 3D' }).click();
	await expect(page.getByRole('dialog', { name: 'Lampe Orbit · v1' })).toContainText(
		"Ce type de fichier n'a pas d'aperçu 3D : téléchargez-le pour l'ouvrir."
	);
	await page.keyboard.press('Escape');

	await importAndPick(
		page,
		section(page, 'Modèle 3D').getByRole('button', { name: 'Remplacer' }),
		file('orbit-corrige.step', 'corrected')
	);
	await expect(page.getByText('orbit-corrige.step')).toBeVisible();

	const model = (await currentVersionOf(api, 1))!.model_file_id!;

	expect(await fileText(api, model)).toBe('corrected');
});

test('attachments display the current type of their library files', async ({ page, api }) => {
	await seedProducts(api, [{ category: 'Lampe', collection: 'Orbit' }]);
	const version = (await currentVersionOf(api, 1))!;
	const files = [
		{ name: 'notice.pdf', content: 'notice', label: 'Fichier' },
		{ name: 'visuel.png', content: 'image', label: 'Image' },
		{ name: 'assemblage.3mf', content: SAMPLE, label: 'Modèle 3D' }
	];
	const ids: number[] = [];

	for (const { name, content } of files) {
		const id = await upload(api, name, content);

		ids.push(id);
		created(
			await api.POST('/api/products/{product_id}/versions/{product_version_id}/files', {
				params: { path: { product_id: 1, product_version_id: version.id } },
				body: { file_id: id, file_type: { name: 'Documentation' } }
			})
		);
	}

	await page.goto('/products/1');
	for (const { name, label } of files) {
		const row = page.getByRole('row').filter({ hasText: name });

		await expect(row.getByText(label, { exact: true })).toBeVisible();
		await expect(row.getByText('Documentation')).toHaveCount(0);
	}

	created(
		await api.PATCH('/api/files/{file_id}', {
			params: { path: { file_id: ids[0] } },
			body: { file_type: 'image' }
		})
	);
	await page.reload();
	await expect(
		page.getByRole('row').filter({ hasText: 'notice.pdf' }).getByText('Image', { exact: true })
	).toBeVisible();
	expect((await filesOf(api, 1, version.id)).map(({ type }) => type)).toEqual([
		'Documentation',
		'Documentation',
		'Documentation'
	]);

	await page.goto('/settings');
	await expect(page.getByText('Collections', { exact: false }).first()).toBeVisible();
	await expect(page.getByText('Types de fichier', { exact: true })).toHaveCount(0);
});

test('replaces and removes a file', async ({ page, api }) => {
	await seedProducts(api, [{ category: 'Lampe', collection: 'Orbit' }]);

	await page.goto('/products/1');
	await addFile(page, file('notice.pdf', 'v1'));
	await addFile(page, file('visuel.png', 'png'));

	const notice = page.getByRole('row').filter({ hasText: 'notice.pdf' });

	await importAndPick(
		page,
		notice.getByRole('button', { name: 'Remplacer' }),
		file('notice-v2.pdf', 'v2')
	);
	await expect(page.getByText('notice-v2.pdf')).toBeVisible();

	await page
		.getByRole('row')
		.filter({ hasText: 'visuel.png' })
		.getByRole('button', { name: 'Retirer' })
		.click();
	await expect(page.getByRole('alertdialog')).toContainText(
		'Le fichier est retiré de cette version ; il reste disponible'
	);
	await page.getByRole('alertdialog').getByRole('button', { name: 'Supprimer' }).click();
	await expect(page.getByRole('row').filter({ hasText: 'visuel.png' })).toHaveCount(0);

	const current = (await currentVersionOf(api, 1))!;

	expect(await filesOf(api, 1, current.id)).toEqual([{ name: 'notice-v2.pdf', type: null }]);
});

test('a new version can start without the description or files', async ({ page, api }) => {
	await seedProducts(api, [{ category: 'Lampe', collection: 'Orbit' }]);

	await page.goto('/products/1');
	await page.locator('#product-description').fill('Première version.');
	await page.locator('#product-name').click();
	await addFile(page, file('notice.pdf', 'v1'));

	await addVersion(page, false);
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v2');
	await expect(page.locator('#product-description')).toHaveValue('');
	await expect(page.getByText('Aucun fichier')).toBeVisible();
	expect(await currentVersionOf(api, 1)).toMatchObject({ description: null });
});

test('a new version can keep the description and files', async ({ page, api }) => {
	await seedProducts(api, [{ category: 'Lampe', collection: 'Orbit' }]);

	await page.goto('/products/1');
	await page.locator('#product-description').fill('Première version.');
	await page.locator('#product-name').click();
	await addFile(page, file('notice.pdf', 'v1'));

	await addVersion(page, true);
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v2');
	await expect(page.locator('#product-description')).toHaveValue('Première version.');
	await expect(page.getByText('notice.pdf')).toBeVisible();
	expect(await currentVersionOf(api, 1)).toMatchObject({
		description: 'Première version.'
	});
});

test('deletes versions down to the product, a replacement becoming current, the picker greying out the deleted numbers', async ({
	page,
	api
}) => {
	await seedProducts(api, [{ category: 'Lampe', collection: 'Brume', name: 'Tilda', versions: 3 }]);
	const picker = page.getByRole('combobox', { name: 'Version', exact: true });
	const confirmation = page.getByRole('alertdialog');

	await page.goto('/products/1');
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
	await expect(confirmation.getByRole('link', { name: 'BRU-LAM-TIL' })).toHaveAttribute(
		'href',
		'/products/1/versions/3/variants/1'
	);
	const replacement = confirmation.getByRole('combobox', { name: 'Version qui devient courante' });

	await expect(replacement).toHaveText('v2');
	await expect(confirmation.getByRole('button', { name: 'Supprimer' })).toBeEnabled();
	await chooseReplacement(page, 'v1');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(picker).toHaveText('v1');
	await expect(confirmation).toBeHidden();
	expect((await currentVersionOf(api, 1))?.number).toBe(1);

	await addVersion(page);
	await expect(picker).toHaveText('v4');
	await picker.click();
	await expect(page.getByRole('option', { name: 'v3' })).toBeDisabled();
	await page.keyboard.press('Escape');
	// Deleting a middle version (v2 among v1, v2, v4) preselects the most recently created remaining version (v4).
	await chooseVersion(page, 'v2');
	await page.getByRole('button', { name: 'Supprimer la version' }).click();
	await expect(replacement).toHaveText('v4');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(picker).toHaveText('v4');
	await expect(confirmation).toBeHidden();
	expect((await productVersions(api, 1)).map((version) => version.number)).toEqual([1, 4]);

	await chooseVersion(page, 'v1');
	await page.getByRole('button', { name: 'Supprimer la version' }).click();
	await expect(replacement).toHaveText('v4');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(picker).toHaveText('v4');
	await expect(confirmation).toBeHidden();

	await picker.click();
	await expect(page.getByRole('option', { name: 'v4' })).toBeEnabled();
	for (const deleted of ['v1', 'v2', 'v3']) {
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
	await expect(confirmation.getByRole('link', { name: 'Lampe Brume Tilda' })).toHaveAttribute(
		'href',
		'/products/1'
	);
	await expect(confirmation.getByRole('combobox')).toHaveCount(0);
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(page).toHaveURL(/\/products$/);
	await expect(rows(page)).toContainText(["Aucun produit pour l'instant"]);
	expect(await allProducts(api)).toEqual([]);
});

test('duplicates a product through the dialog, and deletes one once confirmed', async ({
	page,
	api
}) => {
	await seedProducts(api, [{ category: 'Lampe', collection: 'Orbit', name: 'Mono' }]);

	await page.goto('/products');
	await rows(page).first().getByRole('button', { name: 'Dupliquer' }).click();

	const dialog = page.getByRole('dialog', { name: 'Dupliquer' });

	await expect(dialog.locator('#product-name')).toHaveValue('Mono (copie)');
	await expect(dialog.locator('#product-price')).toHaveCount(0);
	await dialog.locator('#product-name').fill('Sol');
	await dialog.getByRole('button', { name: 'Créer' }).click();
	await expect(page).toHaveURL(/\/products\/2$/);
	await expect(page.getByRole('heading', { name: 'Lampe Orbit Sol' })).toBeVisible();

	await breadcrumb(page).click();
	await expect(rows(page)).toHaveCount(2);
	await fakeProductDeletionImpact(page, 1, [
		{
			effect: 'deleted',
			id: 1,
			kind: 'product_version',
			label: 'v1',
			parents: [{ id: 1, kind: 'product' }],
			takes: [
				{
					id: 1,
					kind: 'product_variant',
					label: 'Mono v1',
					parents: [
						{ id: 1, kind: 'product' },
						{ id: 1, kind: 'product_version' }
					]
				}
			]
		}
	]);
	await rows(page).filter({ hasText: 'Mono' }).getByRole('button', { name: 'Supprimer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('Supprimer Lampe Orbit Mono ?');
	await expect(confirmation.getByRole('link', { name: 'v1' })).toHaveAttribute(
		'href',
		'/products/1?version=1'
	);
	await expect(confirmation.getByRole('combobox')).toHaveCount(0);
	await confirmation.getByRole('button', { name: 'Voir ce que v1 emporte' }).click();
	await expect(confirmation.getByRole('link', { name: 'Mono v1' })).toBeVisible();
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(rows(page)).toHaveCount(1);
	expect((await allProducts(api)).map((product) => product.name)).toEqual(['Sol']);
});

test('asks where a new product is made when there are several environments, and a copy keeps its own', async ({
	page,
	api
}) => {
	await seedProducts(
		api,
		[{ category: 'Lampe', collection: 'Orbit', name: 'Mono' }],
		[workshop, { ...workshop, name: 'Annexe', labour_rate: '30' }]
	);

	await page.goto('/products');
	await rows(page).first().getByRole('button', { name: 'Dupliquer' }).click();

	const copy = page.getByRole('dialog', { name: 'Dupliquer' });

	await expect(copy.locator('#product-labour-time')).toHaveValue('30');
	await expect(copy.locator('#product-environment')).toHaveText('Atelier');
	await copy.getByRole('button', { name: 'Annuler' }).click();

	await page.getByRole('button', { name: 'Nouveau produit' }).click();

	const dialog = page.getByRole('dialog', { name: 'Nouveau produit' });

	await choose(page, '#product-category', 'Lampe');
	await choose(page, '#product-collection', 'Orbit');
	await dialog.locator('#product-name').fill('Sol');
	await expect(dialog.locator('#product-price')).toHaveCount(0);
	await dialog.locator('#product-labour-time').fill('45');
	await expect(dialog.getByRole('button', { name: 'Créer' })).toBeDisabled();
	await dialog.locator('#product-environment').click();
	await page.getByRole('option', { name: 'Annexe' }).click();
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/products\/2$/);
	expect(await currentVersionOf(api, 2)).toMatchObject({
		labour_time: '2700',
		environment_id: 2
	});
});

test('creates no product when its first version is refused', async ({ page, api }) => {
	await seedProducts(api, []);

	await page.goto('/products');
	await page.route('**/api/products/*/versions', (route) =>
		route.fulfill({ status: 422, json: { code: 'invalid_input' } })
	);
	await page.getByRole('button', { name: 'Nouveau produit' }).click();
	await choose(page, '#product-category', 'Lampe');
	await choose(page, '#product-collection', 'Orbit');
	const dialog = page.getByRole('dialog', { name: 'Nouveau produit' });

	await expect(dialog.locator('#product-price')).toHaveCount(0);
	await dialog.locator('#product-labour-time').fill('30');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(
		page.getByText('Une valeur est manquante ou invalide ; corrigez-la puis réessayez.')
	).toBeVisible();
	await expect(dialog).toBeVisible();
	await expect.poll(async () => (await allProducts(api)).length).toBe(0);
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
	await page
		.getByRole('dialog', { name: 'Nouvelle option' })
		.getByRole('button', { name: 'Créer', exact: true })
		.click();
	await expect(page.locator('#option-new-name')).toHaveCount(0);
}

async function seedWithAttributes(api: Client, products: ProductSeed[]) {
	const colour = created(
		await api.POST('/api/referentials', { body: { name: 'Couleur', shape: 'colour' } })
	);

	created(
		await api.POST('/api/referentials/{referential_id}/entries', {
			params: { path: { referential_id: colour.id } },
			body: { name: 'Café', shade: '#6f4e37' }
		})
	);
	await seedProducts(api, products);
}

test('picks options from shared attributes, creating attributes and values on the way', async ({
	page,
	api
}) => {
	await seedWithAttributes(api, [
		{ category: 'Lampe', collection: 'Nuvo' },
		{ category: 'Applique', collection: 'Nuvo' }
	]);

	await page.goto('/products/1');
	await addOption(page, 'Taille', ['M', 'L']);
	await addOption(page, 'Couleur', ['Café', 'Blé', 'Lin']);

	await expect
		.poll(async () => optionsOf(api, 1, 1))
		.toEqual([
			{ name: null, attribute: 'Taille', values: ['M', 'L'] },
			{ name: null, attribute: 'Couleur', values: ['Café', 'Blé', 'Lin'] }
		]);
	expect((await customReferentials(api)).find((item) => item.name === 'Taille')?.shape).toBe(
		'code'
	);

	// An option takes its attribute's name until renamed, and gets it back once its name is cleared.
	await page.locator('#option-1-name').fill('Couleur du socle');
	await page.locator('#option-1-name').press('Tab');
	await expect.poll(async () => (await optionsOf(api, 1, 1))[1].name).toBe('Couleur du socle');
	await page.locator('#option-1-name').fill('');
	await page.locator('#option-1-name').press('Tab');
	await expect(page.locator('#option-1-name')).toHaveValue('Couleur');
	await expect.poll(async () => (await optionsOf(api, 1, 1))[1].name).toBeNull();

	await page.reload();
	await expect(page.locator('#option-0-name')).toHaveValue('Taille');
	await expect(page.locator('#option-0-values')).toHaveText('M · L');
	await expect(page.locator('#option-1-values')).toHaveText('Café · Blé · Lin');

	// Opening a searchable picker near the bottom must not move the page to the portal's initial position.
	await page.setViewportSize({ width: 1280, height: 640 });
	for (const selector of ['#product-category', '#option-0-values']) {
		const trigger = page.locator(selector);
		await trigger.evaluate((node) => node.scrollIntoView({ block: 'center' }));
		const position = await page.evaluate(() => scrollY);
		expect(position).toBeGreaterThan(0);
		await trigger.click();
		await expect(page.locator('[data-slot=command-input]')).toBeFocused();
		expect(await page.evaluate(() => scrollY)).toBe(position);
		await page.keyboard.press('Escape');
		await expect(trigger).toBeFocused();
		await expect(page.locator('[data-slot=command-input]')).toHaveCount(0);
	}

	await page.goto('/products/2');
	await expect(page.getByRole('heading', { name: 'Applique Nuvo' })).toBeVisible();
	await addOption(page, 'Couleur', ['Café']);

	// Both products offer the same Café, with its code and shade.
	await expect
		.poll(async () => optionsOf(api, 2, 2))
		.toEqual([{ name: null, attribute: 'Couleur', values: ['Café'] }]);

	const colours = (await customReferentials(api)).find((item) => item.name === 'Couleur')!;
	const cafe = (await entriesOf(api, colours.id)).filter((entry) => entry.name === 'Café');
	const lampOptions = created(
		await api.GET('/api/products/{product_id}/versions/{product_version_id}/options', {
			params: { path: { product_id: 1, product_version_id: 1 } }
		})
	);
	const sconceOptions = created(
		await api.GET('/api/products/{product_id}/versions/{product_version_id}/options', {
			params: { path: { product_id: 2, product_version_id: 2 } }
		})
	);

	expect(cafe).toMatchObject([{ code: 'CA', shade: '#6f4e37' }]);
	expect(lampOptions[1].value_ids).toContain(cafe[0].id);
	expect(sconceOptions[0].value_ids).toEqual([cafe[0].id]);
});

test('unpicks a value and removes an option', async ({ page, api }) => {
	await seedWithAttributes(api, [{ category: 'Lampe', collection: 'Nuvo' }]);

	await page.goto('/products/1');
	await addOption(page, 'Couleur', ['Café', 'Blé']);
	await addOption(page, 'Taille', ['M']);

	await pickValues(page, '#option-0-values', ['Café']);
	await expect(page.locator('#option-0-values')).toHaveText('Blé');
	await expect.poll(async () => (await optionsOf(api, 1, 1))[0].values).toEqual(['Blé']);

	await page
		.getByRole('row')
		.filter({ has: page.locator('#option-1-name') })
		.getByRole('button', { name: 'Retirer' })
		.click();
	await page.getByRole('alertdialog').getByRole('button', { name: 'Supprimer' }).click();
	await expect(page.locator('#option-1-name')).toHaveCount(0);
	expect(await optionsOf(api, 1, 1)).toEqual([
		{ name: null, attribute: 'Couleur', values: ['Blé'] }
	]);
});

test('an option confirmed while the model links stays once the save ends', async ({
	page,
	api
}) => {
	await seedWithAttributes(api, [{ category: 'Lampe', collection: 'Nuvo' }]);
	await upload(api, 'nuvo.3mf', SAMPLE);
	let release = () => {};
	const linked = new Promise<void>((resolve) => (release = resolve));

	await page.goto('/products/1');
	await page.route('**/api/products/1/versions/1', async (route) => {
		if (route.request().method() === 'PATCH') await linked;
		await route.fallback();
	});
	await section(page, 'Modèle 3D').getByRole('button', { name: 'Ajouter un modèle' }).click();
	const picker = page.getByRole('dialog', { name: 'Choisir un fichier' });
	await picker.getByRole('row', { name: /nuvo\.3mf/ }).click();
	await picker.getByRole('button', { name: 'Sélectionner', exact: true }).click();
	await expect(picker).toBeHidden();
	await addOption(page, 'Couleur', ['Café']);
	release();

	await expect(page.getByText('nuvo.3mf')).toBeVisible();
	await expect
		.poll(async () => optionsOf(api, 1, 1))
		.toEqual([{ name: null, attribute: 'Couleur', values: ['Café'] }]);
	await expect(page.locator('#option-0-values')).toHaveText('Café');
});

test('a new version starts from the options of the previous one, or without them', async ({
	page,
	api
}) => {
	await seedWithAttributes(api, [{ category: 'Lampe', collection: 'Nuvo' }]);

	await page.goto('/products/1');
	await addOption(page, 'Couleur', ['Café']);

	await addVersion(page);
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v2');
	await expect(page.locator('#option-0-values')).toHaveText('Café');
	expect(await optionsOf(api, 1, 2)).toEqual([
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
	expect(await optionsOf(api, 1, 3)).toEqual([]);
});

/**
 * Seeds a lamp whose current version offers two sizes and three colours, with the variants given by their values, and
 * what a recipe can use: a base in two versions, the second current, a lampshade, a filament, a cable in metres and a
 * box of the packaging kind.
 */
async function seedLamp(
	api: Client,
	variants: [size: string, colour: string, price?: string | null][] = []
) {
	const sizeRef = created(
		await api.POST('/api/referentials', { body: { name: 'Taille', shape: 'code' } })
	);
	const sizeEntries = [];
	for (const name of ['M', 'L']) {
		sizeEntries.push(
			created(
				await api.POST('/api/referentials/{referential_id}/entries', {
					params: { path: { referential_id: sizeRef.id } },
					body: { name }
				})
			)
		);
	}
	const colourRef = created(
		await api.POST('/api/referentials', { body: { name: 'Couleur', shape: 'colour' } })
	);
	const colourEntries = [];
	for (const body of [
		{ name: 'Café', shade: '#6f4e37' },
		{ name: 'Blé', shade: '#dec48c' },
		{ name: 'Lin', shade: '#eee4d0' }
	]) {
		colourEntries.push(
			created(
				await api.POST('/api/referentials/{referential_id}/entries', {
					params: { path: { referential_id: colourRef.id } },
					body
				})
			)
		);
	}

	const f1 = await upload(api, 'socle-1.3mf', 'v1');
	const base = created(
		await api.POST('/api/printed-pieces', { body: { reference: 'NUV-SOCLE-M', file_id: f1 } })
	);
	const baseV2 = created(
		await api.POST('/api/printed-pieces/{printed_piece_id}/versions', {
			params: { path: { printed_piece_id: base.id } },
			body: {}
		})
	);
	const f2 = await upload(api, 'socle-2.3mf', 'v2');
	created(
		await api.PATCH('/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}', {
			params: { path: { printed_piece_id: base.id, printed_piece_version_id: baseV2.id } },
			body: { file_id: f2 }
		})
	);
	created(await api.POST('/api/printed-pieces', { body: { reference: 'NUV-ABAT-M' } }));

	created(await api.POST('/api/materials', { body: { name: 'Câble textile', unit: 'metre' } }));
	created(
		await api.POST('/api/materials', {
			body: { name: 'Boîte kraft', unit: 'piece', kind: 'packaging' }
		})
	);

	created(
		await api.POST('/api/filaments', {
			body: { brand: 'Filix', kind: { name: 'PLA' }, colour: 'Sable', shade: '#d8c3a5' }
		})
	);
	created(
		await api.POST('/api/filaments', {
			body: { brand: 'Filix', kind: { name: 'PLA' }, colour: 'Ardoise', shade: '#5b6670' }
		})
	);

	await seedProducts(api, [{ category: 'Lampe', collection: 'Nuvo', versions: 2 }]);
	const sizeOption = created(
		await api.POST('/api/products/{product_id}/versions/{product_version_id}/options', {
			params: { path: { product_id: 1, product_version_id: 2 } },
			body: { referential_id: sizeRef.id, value_ids: sizeEntries.map((entry) => entry.id) }
		})
	);
	const colourOption = created(
		await api.POST('/api/products/{product_id}/versions/{product_version_id}/options', {
			params: { path: { product_id: 1, product_version_id: 2 } },
			body: { referential_id: colourRef.id, value_ids: colourEntries.map((entry) => entry.id) }
		})
	);

	for (const [sizeName, colourName, price = '157.5'] of variants) {
		const sizeId = sizeEntries.find((entry) => entry.name === sizeName)!.id;
		const colourId = colourEntries.find((entry) => entry.name === colourName)!.id;

		created(
			await api.POST('/api/products/{product_id}/versions/{product_version_id}/variants', {
				params: { path: { product_id: 1, product_version_id: 2 } },
				body: {
					price,
					values: [
						{ option_id: sizeOption.id, value_id: sizeId },
						{ option_id: colourOption.id, value_id: colourId }
					]
				}
			})
		);
	}

	return { colourEntries };
}

/** Picks `value` for the option `option` among the fields of `scope`. */
async function pickValue(page: Page, scope: Locator, option: string, value: string) {
	await scope.getByRole('combobox', { name: option }).click();
	await page.getByRole('option', { name: value, exact: true }).click();
}

function variantRow(page: Page, sku: string) {
	return page.getByRole('row').filter({ has: page.getByRole('link', { name: sku, exact: true }) });
}

test('a failed variant archive shows the autosave error without an unhandled rejection', async ({
	page,
	api
}) => {
	await seedLamp(api, [['L', 'Blé', '120']]);
	await page.addInitScript(() => {
		window.addEventListener('unhandledrejection', () => {
			document.documentElement.dataset.unhandledRejection = 'true';
		});
	});
	await page.route('**/api/products/1/versions/2/variants/*', (route) =>
		route.request().method() === 'PATCH'
			? route.fulfill({ status: 503, json: { code: 'unavailable' } })
			: route.fallback()
	);

	await page.goto('/products/1');
	await variantRow(page, 'NUV-LAM-L-BL').getByRole('button', { name: "Changer l'état" }).click();
	await page.getByRole('menuitemradio', { name: 'Archivé' }).click();
	await expect(page.getByRole('status').getByLabel("Échec de l'enregistrement")).toBeVisible();
	await expect(
		page.getByText("L'API ne peut pas répondre pour l'instant ; réessayez plus tard.")
	).toBeVisible();
	const state = variantRow(page, 'NUV-LAM-L-BL').getByRole('button', { name: "Changer l'état" });
	await expect(state).toHaveText('Actif');
	await state.click();
	await expect(page.getByRole('menuitemradio', { name: 'Actif' })).toBeVisible();
	await expect(page.locator('html')).not.toHaveAttribute('data-unhandled-rejection', 'true');
});

test('changes a variant state from the table and next to its SKU', async ({ page, api }) => {
	await seedLamp(api, [
		['L', 'Blé', '120'],
		['M', 'Lin']
	]);

	const sku = 'NUV-LAM-L-BL';
	const variant = (await variantsOf(api, 1, 2)).find((candidate) => candidate.sku === sku)!;
	const row = variantRow(page, sku);
	const stateInRow = row.getByRole('button', { name: "Changer l'état" });

	await page.goto('/products/1');
	await stateInRow.click();
	await page.getByRole('menuitemradio', { name: 'Archivé' }).click();
	await expect(stateInRow).toHaveText('Archivé');
	const variants = page.locator('section').filter({
		has: page.getByRole('heading', { name: 'Variantes', exact: true })
	});
	await expect(variants.getByRole('row').last()).toContainText(sku);

	const stateHeader = variants.getByRole('columnheader', { name: 'État' });
	await expect(stateHeader).not.toHaveAttribute('aria-sort');
	await expect(stateHeader.getByRole('button')).toHaveCount(0);
	await variants.getByPlaceholder('Rechercher…').fill('Archivé');
	await expect(variants.getByRole('row')).toHaveCount(2);
	await expect(variants.getByRole('row').last()).toContainText(sku);
	await variants.getByPlaceholder('Rechercher…').fill('');
	const skuHeader = variants.getByRole('button', { name: 'SKU' });
	await skuHeader.click();
	await expect(variants.getByRole('row').last()).toContainText(sku);
	await skuHeader.click();
	await expect(variants.getByRole('row').last()).toContainText(sku);

	await page.goto('/products');
	const product = rows(page).first();
	await expect(product.getByRole('cell').nth(5)).toHaveText('1');
	await expect(product.getByRole('cell').nth(7)).toHaveText('157,50 €');

	await product.getByRole('link', { name: 'Lampe Nuvo' }).click();

	await row.getByRole('link', { name: sku }).click();
	const stateByTitle = page.getByRole('heading', { name: sku }).locator('..').getByRole('button', {
		name: "Changer l'état"
	});

	await expect(stateByTitle).toHaveText('Archivé');
	await stateByTitle.click();
	await page.getByRole('menuitemradio', { name: 'Actif' }).click();
	await expect(stateByTitle).toHaveText('Actif');
	await expect
		.poll(
			async () =>
				(await variantsOf(api, 1, 2)).find((candidate) => candidate.id === variant.id)?.archived
		)
		.toBe(false);
	await page.goto('/products/1');
	await expect(stateInRow).toHaveText('Actif');

	await page.goto('/products');
	await expect(product.getByRole('cell').nth(5)).toHaveText('2');
	await expect(product.getByRole('cell').nth(7)).toHaveText('≥ 120,00 €');
});

test('shows API figures, explains incomplete costs and warns only for flagged margins', async ({
	page,
	api
}) => {
	await seedLamp(api, [
		['M', 'Café', '120'],
		['L', 'Lin']
	]);
	const supplier = created(await api.POST('/api/suppliers', { body: { name: 'Filéo' } }));
	const machineModel = created(
		await api.POST('/api/machine-models', {
			body: {
				brand: 'Bolt Lab',
				name: 'P200',
				power_consumption: '1000',
				average_lifetime: '36000000',
				maintenance_cost: '0'
			}
		})
	);
	for (const [nickname, nozzle] of [
		['Basil', '400'],
		['Cedar', '600']
	]) {
		created(
			await api.POST('/api/machines', {
				body: {
					nickname,
					machine_model_id: machineModel.id,
					environment_id: 1,
					purchase_price: '0',
					additional_parts: '0',
					nozzle_diameter: nozzle,
					purchase_date: null,
					printed_time: '0',
					state: 'available'
				}
			})
		);
	}
	for (const profile of [
		{ nozzle_diameter: '400', printing_time: '3600', filament_mass: '100', quality: 5 },
		{ nozzle_diameter: '600', printing_time: '1800', filament_mass: '50', quality: 3 }
	]) {
		created(
			await api.POST(
				'/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}/profiles',
				{
					params: { path: { printed_piece_id: 1, printed_piece_version_id: 2 } },
					body: {
						machine_model_id: machineModel.id,
						pieces_per_plate: 1,
						...profile
					}
				}
			)
		);
	}
	created(
		await api.POST('/api/filaments/{filament_id}/offers', {
			params: { path: { filament_id: 1 } },
			body: { supplier_id: supplier.id, lot_price: '20', quantity_per_lot: '1000' }
		})
	);
	created(
		await api.POST('/api/materials/{material_id}/offers', {
			params: { path: { material_id: 2 } },
			body: { supplier_id: supplier.id, lot_price: '4', quantity_per_lot: '10' }
		})
	);
	created(
		await api.PATCH('/api/products/{product_id}/versions/{product_version_id}', {
			params: { path: { product_id: 1, product_version_id: 2 } },
			body: { labour_time: '5400' }
		})
	);
	const recipePath = {
		params: { path: { product_id: 1, product_version_id: 2, product_variant_id: 1 } }
	};
	created(
		await api.POST(
			'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/recipe-lines',
			{ ...recipePath, body: { kind: 'material', material_id: 1, quantity: '1' } }
		)
	);
	created(
		await api.POST(
			'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/recipe-lines',
			{ ...recipePath, body: { kind: 'material', material_id: 2, quantity: '1' } }
		)
	);
	created(
		await api.POST(
			'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/recipe-lines',
			{
				...recipePath,
				body: {
					kind: 'printed_piece',
					printed_piece_id: 1,
					printed_piece_version_id: 2,
					filament_id: 1,
					count: 1
				}
			}
		)
	);

	await page.emulateMedia({ colorScheme: 'light' });
	await page.goto('/products/1/versions/2/variants/1');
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
	await expect(cost).toContainText('≥ 32,76 €');
	const breakdown = page.getByRole('region', { name: 'Répartition du coût' });
	await expect(breakdown.getByRole('term')).toHaveText([
		'Impression',
		'Matériaux',
		"Coût de main d'œuvre",
		'Emballage'
	]);
	const getSplit = async () =>
		created(
			await api.GET(
				'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/figures',
				recipePath
			)
		).manufacturing_cost!;
	const euro = new Intl.NumberFormat('fr', { style: 'currency', currency: 'EUR' });
	async function expectAmounts(split: components['schemas']['CostSplit']) {
		await expect(breakdown.getByRole('definition')).toHaveText(
			[split.printing, split.materials, split.labour, split.packaging].map((amount) =>
				euro.format(amount as Intl.StringNumericLiteral)
			)
		);
	}
	const bestQuality = await getSplit();
	await expectAmounts(bestQuality);
	await expect(breakdown).toContainText('Certaines lignes de la recette n’ont pas de coût.');
	await incompleteHint(
		page
			.getByRole('heading', { name: 'NUV-LAM-M-CA' })
			.locator('..')
			.getByRole('button', { name: "Plus d'informations" })
	);
	const reseller = block('Marge revendeur');
	await expect(reseller).toContainText('≤ 39,9 %');
	await expect(reseller.locator('span.text-warning')).toHaveText('≤ 39,9 %');
	await expect(labelHint('Marge revendeur')).toHaveCount(0);
	await expect(block('Marge directe').locator('.text-warning')).toHaveCount(0);
	await expect(labelHint('Marge directe')).toHaveCount(0);
	await block('Prix HT').getByRole('button').hover();
	await expect(tooltip).toContainText('54,55 €');
	await page.getByRole('cell').getByRole('button', { name: 'Coût', exact: true }).hover();
	await expect(tooltip).toContainText('aucune offre');
	await expect(page.getByRole('row').filter({ hasText: 'Boîte kraft' })).toContainText('0,40 €');
	await page.getByRole('columnheader', { name: 'Coût' }).getByRole('button').click();
	await page.getByRole('columnheader', { name: 'Coût' }).getByRole('button').click();
	await expect(recipeElements(page)).toHaveText(['NUV-SOCLE-M', 'Boîte kraft', 'Câble textile']);

	await page.getByRole('link', { name: 'Lampe Nuvo' }).click();
	await expect(block('Prix HT')).toContainText('120,00 € – 157,50 €');
	await expect(block('Prix public TTC')).toContainText('144,00 € – 189,00 €');
	const point = block('Coût de fabrication').getByRole('button', { name: /NUV-LAM-M-CA/ });
	await point.hover();
	await expect(tooltip).toContainText('NUV-LAM-M-CA');
	await point.click();
	await expect(variantRow(page, 'NUV-LAM-M-CA').getByRole('link')).toBeFocused();
	const incomplete = variantRow(page, 'NUV-LAM-M-CA');
	await expect(incomplete).toContainText('≥ 32,76 €');
	await incompleteHint(
		incomplete.getByRole('cell').filter({ hasText: 'NUV-LAM-M-CA' }).getByRole('button')
	);
	await expect(
		incomplete.getByRole('cell').filter({ hasText: '≤ 39,9 %' }).getByRole('button')
	).toHaveCount(0);
	await expect(
		variantRow(page, 'NUV-LAM-L-LI')
			.getByRole('cell')
			.filter({ hasText: 'NUV-LAM-L-LI' })
			.getByRole('button')
	).toHaveCount(0);
	await page
		.getByRole('columnheader', { name: /Marge directe/ })
		.getByRole('button', { name: "Plus d'informations" })
		.hover();
	await expect(tooltip).toHaveText('Objectif : 70 %');
	await variantRow(page, 'NUV-LAM-L-LI').getByRole('link', { name: 'NUV-LAM-L-LI' }).click();
	const resellerField = page.locator('#variant-reseller-price');
	await expect(resellerField).toHaveText('71,59 €');
	await page.locator('#variant-price').fill('220');
	await page.locator('#variant-price').press('Tab');
	await expect(resellerField).toHaveText('100,00 €');
	await page.getByRole('link', { name: 'Lampe Nuvo' }).click();

	await breadcrumb(page).click();
	const product = rows(page).first();
	await expect(product).toContainText('≥ 120,00 €');
	await expect(product).toContainText('≤ 39,9 %');
	await expect(
		product.getByRole('cell').filter({ hasText: '≤ 39,9 %' }).getByRole('button')
	).toHaveCount(0);
	await incompleteHint(
		product.getByRole('cell').filter({ hasText: 'Lampe Nuvo' }).getByRole('button')
	);
	await page
		.getByRole('columnheader', { name: /Marge revendeur/ })
		.getByRole('button', { name: "Plus d'informations" })
		.hover();
	await expect(tooltip).toHaveText('Objectif : 45 %');
	await page.setViewportSize({ width: 800, height: 800 });
	await expect(page.getByRole('columnheader', { name: 'Marge directe' })).toBeVisible();

	await page.emulateMedia({ colorScheme: 'dark' });
	await page.goto('/settings?tab=products');
	await page.locator('#shown-cost').click();
	await page.getByRole('option', { name: 'Meilleur prix' }).click();
	await expect.poll(async () => (await getSplit()).printing).not.toBe(bestQuality.printing);

	await page.goto('/products/1/versions/2/variants/1');
	await expect(page.locator('html')).toHaveClass(/dark/);
	const bestPrice = await getSplit();
	await expectAmounts(bestPrice);
	await expect(breakdown).toContainText('Certaines lignes de la recette n’ont pas de coût.');

	await page.emulateMedia({ forcedColors: 'active' });
	await expectAmounts(bestPrice);

	created(
		await api.PATCH('/api/products/{product_id}/versions/{product_version_id}', {
			params: { path: { product_id: 1, product_version_id: 2 } },
			body: { labour_time: '0' }
		})
	);
	await page.emulateMedia({ forcedColors: 'none' });
	await page.goto('/products/1/versions/2/variants/2');
	await expect(cost).toHaveText('Coût de fabrication 0,00 €');
	await expect(breakdown.getByRole('definition')).toHaveText(Array(4).fill('0,00 €'));
	await expect(
		breakdown.getByText('Certaines lignes de la recette n’ont pas de coût.')
	).toHaveCount(0);

	await addRecipeLine(page, 'Câble textile', '1');
	await expect(cost).toHaveText('Coût de fabrication ≥ 0,00 €');
	await expect(breakdown).toContainText('Certaines lignes de la recette n’ont pas de coût.');
});

test('a negative margin uses the error colour, but zero below target only warns', async ({
	page,
	api
}) => {
	await seedLamp(api, [['M', 'Café', '20']]);
	created(
		await api.PATCH('/api/products/{product_id}/versions/{product_version_id}', {
			params: { path: { product_id: 1, product_version_id: 2 } },
			body: { labour_time: '3600', reseller_divider: '1.25' }
		})
	);
	await page.goto('/products/1/versions/2/variants/1');
	const negative = page.getByText('-25 %', { exact: true });
	await expect(negative).toHaveClass(/text-destructive/);
	await expect(negative).not.toHaveClass(/text-warning/);
	const zero = page
		.getByText('Marge directe', { exact: true })
		.locator('../..')
		.getByText('0 %', { exact: true });
	await expect(zero).toHaveClass(/text-warning/);
	await expect(zero).not.toHaveClass(/text-destructive/);
});

test('adds a variant and a copy, keeping their SKUs while their values change', async ({
	page,
	api
}) => {
	const { colourEntries } = await seedLamp(api);
	const dialog = page.getByRole('dialog', { name: 'Nouvelle variante' });
	const sku = dialog.locator('#variant-sku');

	await page.goto('/products/1');
	await page.getByRole('button', { name: 'Nouvelle variante' }).click();
	await expect(sku).toHaveText('NUV-LAM-M-CA');
	await pickValue(page, dialog, 'Taille', 'L');
	await expect(sku).toHaveText('NUV-LAM-L-CA');
	await dialog.locator('#variant-price').fill('189');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/products\/1\/versions\/2\/variants\/1$/);
	await expect(page.getByRole('heading', { name: 'NUV-LAM-L-CA' })).toBeVisible();
	await expect(page.getByRole('navigation', { name: "Fil d'Ariane" })).toHaveText(
		/^Produits\s*Lampe Nuvo\s*NUV-LAM-L-CA$/
	);

	// The fields save when left, and a click on the photo changes it.
	await expect(page.locator('#variant-price')).toHaveValue('189');
	await page.locator('#variant-weight').fill('1100');
	await page.locator('#variant-weight').blur();
	await importAndPick(page, page.getByRole('button', { name: 'Choisir une photo' }), {
		name: 'lampe.png',
		mimeType: 'image/png',
		buffer: Buffer.from('png')
	});
	await expect(page.getByRole('img', { name: 'NUV-LAM-L-CA' })).toBeVisible();
	await expect
		.poll(async () => (await variantsOf(api, 1, 2))[0])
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
	await expect(copy.locator('#variant-price')).toHaveValue('189');
	await expect(copy.locator('#variant-price-including-vat')).toHaveText('226,80 €');
	await copy.locator('#variant-price').fill('220');
	await expect(copy.getByLabel('Reprendre sa photo et ses caractéristiques')).toBeChecked();
	await copy.getByRole('button', { name: 'Créer' }).click();

	await expect(page.getByRole('heading', { name: 'NUV-LAM-L-BL' })).toBeVisible();

	const list = await variantsOf(api, 1, 2);
	const first = list.find((variant) => variant.id === 1)!;
	const second = list.find((variant) => variant.id === 2)!;

	expect(first.price).toBe('189');
	expect(second).toMatchObject({ price: '220', weight: '1100' });
	const price = page.locator('#variant-price');
	await expect(price).toHaveValue('220');
	await price.clear();
	await price.press('Tab');
	await expect
		.poll(async () => (await variantsOf(api, 1, 2)).find((item) => item.id === 2)?.price)
		.toBeNull();
	await page.reload();
	await expect(price).toHaveValue('');
	await expect(page.locator('#variant-reseller-price')).toHaveText('—');
	await page.goto('/products');
	await expect(rows(page).first()).toContainText('189,00 €');
	await expect(rows(page).first()).toContainText('1 sans prix');
	expect(second.photo_file_id).toBe(first.photo_file_id);

	// L Blé is taken, while L Lin is still available.
	await page.goto('/products/1/versions/2/variants/1');
	await page.getByRole('combobox', { name: 'Couleur' }).click();
	const taken = page.getByRole('option', { name: /Blé/ });
	await expect(taken).toContainText('Utilisé');
	await expect(taken).toBeDisabled();
	await page.getByRole('option', { name: 'Lin', exact: true }).click();
	await expect(page.getByRole('button', { name: 'Régénérer le SKU' })).toBeVisible();
	await expect(page.getByRole('heading', { name: 'NUV-LAM-L-CA' })).toBeVisible();

	// L Blé becomes L Café, whose SKU L Lin still has.
	await page.goto('/products/1/versions/2/variants/2');
	await pickValue(page, page.locator('main'), 'Couleur', 'Café');
	const cafe = colourEntries[0];

	await expect
		.poll(
			async () =>
				(await variantsOf(api, 1, 2)).find((variant) => variant.id === 2)!.values[1].value_id
		)
		.toBe(cafe.id);
	await page.reload();
	await expect(page.getByRole('combobox', { name: 'Couleur' })).toHaveText('Couleur · Café');
	await expect(page.getByRole('heading', { name: 'NUV-LAM-L-BL' })).toBeVisible();
	await expect(page.getByRole('button', { name: 'Régénérer le SKU' })).toHaveCount(0);

	await page.goto('/products/1/versions/2/variants/1');
	await page.getByRole('button', { name: 'Régénérer le SKU' }).click();
	await expect(page.getByRole('heading', { name: 'NUV-LAM-L-LI' })).toBeVisible();
	await expect(page.getByRole('button', { name: 'Régénérer le SKU' })).toHaveCount(0);
	expect((await variantsOf(api, 1, 2)).map((variant) => variant.sku)).toEqual([
		'NUV-LAM-L-BL',
		'NUV-LAM-L-LI'
	]);
});

test('a copy can leave out its photo, characteristics and price', async ({ page, api }) => {
	await seedLamp(api, [['M', 'Café']]);
	created(
		await api.PATCH(
			'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}',
			{
				params: { path: { product_id: 1, product_version_id: 2, product_variant_id: 1 } },
				body: { price: '140', weight: '750' }
			}
		)
	);

	await page.goto('/products/1');
	await variantRow(page, 'NUV-LAM-M-CA').getByRole('button', { name: 'Dupliquer' }).click();

	const copy = page.getByRole('dialog', { name: 'Dupliquer' });

	await pickValue(page, copy, 'Taille', 'L');
	await copy.getByLabel('Reprendre sa photo et ses caractéristiques').click();
	await expect(copy.locator('#variant-price')).toHaveValue('140');
	await copy.locator('#variant-price').clear();
	await copy.getByRole('button', { name: 'Créer' }).click();
	await expect(page.getByRole('heading', { name: 'NUV-LAM-L-CA' })).toBeVisible();
	await expect(page.locator('#variant-price')).toHaveValue('');
	expect((await variantsOf(api, 1, 2)).find((variant) => variant.id === 2)).toMatchObject({
		price: null,
		weight: null
	});
});

test('lists, searches, sorts and deletes the variants of the current version', async ({
	page,
	api
}) => {
	await seedLamp(api, [
		['M', 'Café', null],
		['M', 'Blé'],
		['L', 'Lin', '0']
	]);

	await page.goto('/products/1');
	await expect(page.getByRole('link', { name: /^NUV-LAM-/ })).toHaveText([
		'NUV-LAM-L-LI',
		'NUV-LAM-M-BL',
		'NUV-LAM-M-CA'
	]);

	await page.getByPlaceholder('Rechercher…').fill('0');
	await expect(page.getByRole('link', { name: /^NUV-LAM-/ })).toHaveText(['NUV-LAM-L-LI']);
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
	expect((await variantsOf(api, 1, 2)).map((variant) => variant.sku)).toEqual([
		'NUV-LAM-L-LI',
		'NUV-LAM-M-CA'
	]);

	await variantRow(page, 'NUV-LAM-L-LI')
		.getByRole('cell', { name: 'L · Lin', exact: true })
		.click();
	await expect(page).toHaveURL(/\/products\/1\/versions\/2\/variants\/3$/);
});

test('unpicking a value or removing an option lists the variants deleted with it', async ({
	page,
	api
}) => {
	await seedLamp(api, [
		['M', 'Café'],
		['L', 'Café'],
		['M', 'Blé']
	]);
	const confirmation = page.getByRole('alertdialog');

	await page.goto('/products/1');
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
	expect((await variantsOf(api, 1, 2)).map((variant) => variant.sku)).toEqual(['NUV-LAM-M-BL']);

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
	expect(await variantsOf(api, 1, 2)).toEqual([]);
});

test('a new version starts from the variants of the previous one, which keep their SKUs', async ({
	page,
	api
}) => {
	await seedLamp(api, [
		['M', 'Café', null],
		['L', 'Lin']
	]);

	await page.goto('/products/1');
	await addVersion(page);
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v3');
	await expect(page.getByRole('link', { name: /^NUV-LAM-/ })).toHaveText([
		'NUV-LAM-L-LI',
		'NUV-LAM-M-CA'
	]);
	await expect(variantRow(page, 'NUV-LAM-M-CA')).toContainText('M · Café');
	await expect(
		variantRow(page, 'NUV-LAM-M-CA').getByRole('button', { name: /^Compter / })
	).toBeVisible();

	const currentVersionId = (await productOf(api, 1)).current_version_id!;

	expect(
		(await variantsOf(api, 1, currentVersionId)).map(({ sku, price }) => ({ sku, price }))
	).toEqual([
		{ sku: 'NUV-LAM-L-LI', price: '157.5' },
		{ sku: 'NUV-LAM-M-CA', price: null }
	]);
});

test('the Products list counts the variants and unfolds them, each opening its page', async ({
	page,
	api
}) => {
	await seedLamp(api, [
		['M', 'Café'],
		['L', 'Lin', '189']
	]);

	await page.goto('/products');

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

test('applies a suggested HT price explicitly in the variant editor and starting recipes', async ({
	page,
	api
}) => {
	await seedLamp(api, [['M', 'Café', null]]);
	created(
		await api.PATCH('/api/products/{product_id}/versions/{product_version_id}', {
			params: { path: { product_id: 1, product_version_id: 2 } },
			body: { reseller_divider: '1.1' }
		})
	);

	await page.goto('/products/1/versions/2/variants/1');
	await addRecipeLine(page, 'Boîte kraft', '1');
	const label = 'Prix suggéré HT';
	const use = 'Utiliser le prix conseillé';
	const suggestion = (scope: Locator) => scope.getByText(label, { exact: true }).locator('../..');
	const hint = page.getByRole('button', { name: use });
	const figure = page.locator('[data-slot="tooltip-content"]:visible:not([data-state="closed"])');
	async function showSuggestion() {
		await page.mouse.move(0, 0);
		await hint.hover();
	}
	await showSuggestion();
	await expect(figure).toContainText('Certains coûts de la recette sont manquants.');
	await expect(hint).toBeDisabled();
	expect((await variantsOf(api, 1, 2))[0].price).toBeNull();

	const supplier = created(await api.POST('/api/suppliers', { body: { name: 'Filéo' } }));
	created(
		await api.POST('/api/materials/{material_id}/offers', {
			params: { path: { material_id: 2 } },
			body: { supplier_id: supplier.id, lot_price: '119.99', quantity_per_lot: '10' }
		})
	);
	await page.reload();
	await showSuggestion();
	await expect(figure).toContainText('73,33 € HT');
	await expect(figure).toContainText('La marge directe cible détermine ce prix.');
	await page.mouse.move(0, 0);
	await hint.focus();
	await page.keyboard.press('Tab');
	await page.keyboard.press('Shift+Tab');
	await expect(hint).toBeFocused();
	await expect(figure).toContainText('La marge directe cible détermine ce prix.');
	const price = page.locator('#variant-price');
	const priceIncludingVat = page.locator('#variant-price-including-vat');
	await page.getByRole('button', { name: use }).click();
	await expect(price).toHaveValue('73.33');
	await expect(priceIncludingVat).toHaveText('88,00 €');
	await showSuggestion();
	await expect(figure).toContainText('0,00 €');
	expect((await variantsOf(api, 1, 2))[0].price).toBe('73.33');

	await price.fill('65.83');
	await price.blur();
	await showSuggestion();
	await expect(figure).toContainText(/^Prix suggéré HT\s*73,33\s€ HT\s*−7,50\s€/);

	const quantity = page.locator('[id^="line-"][id$="-quantity"]');
	await quantity.fill('2');
	await quantity.blur();
	await showSuggestion();
	await expect(figure).toContainText(/^Prix suggéré HT\s*113,33\s€ HT\s*−47,50\s€/);
	expect((await variantsOf(api, 1, 2))[0].price).toBe('65.83');
	await page.getByRole('button', { name: use }).click();
	await expect(price).toHaveValue('113.33');
	await expect(priceIncludingVat).toHaveText('136,00 €');
	await showSuggestion();
	await expect(figure).toContainText('0,00 €');
	expect((await variantsOf(api, 1, 2))[0].price).toBe('113.33');

	await page.getByRole('link', { name: 'Lampe Nuvo' }).click();
	await page.getByRole('button', { name: 'Nouvelle variante' }).click();
	const draft = page.getByRole('dialog', { name: 'Nouvelle variante' });
	await pickValue(page, draft, 'Taille', 'L');
	await pickValue(page, draft, 'Recette de départ', 'NUV-LAM-M-CA');
	await expect(suggestion(draft)).toHaveText(/^Prix suggéré HT\s*113,33\s€ HT\s*$/);
	await expect(draft.locator('#variant-price')).toHaveValue('');
	await draft.getByRole('button', { name: use }).click();
	await expect(draft.locator('#variant-price')).toHaveValue('113.33');
	await draft.getByRole('button', { name: 'Créer' }).click();
	await expect(page.getByRole('heading', { name: 'NUV-LAM-L-CA' })).toBeVisible();
	expect((await variantsOf(api, 1, 2)).find(({ sku }) => sku === 'NUV-LAM-L-CA')?.price).toBe(
		'113.33'
	);

	await page.getByRole('link', { name: 'Lampe Nuvo' }).click();
	await variantRow(page, 'NUV-LAM-M-CA').getByRole('button', { name: 'Dupliquer' }).click();
	const copy = page.getByRole('dialog', { name: 'Dupliquer' });
	await expect(suggestion(copy)).toContainText('113,33 € HT');
	await copy.getByLabel('Copier la recette').click();
	await expect(suggestion(copy)).toContainText('33,34 € HT');
	await expect(copy.locator('#variant-price')).toHaveValue('113.33');
	await pickValue(page, copy, 'Couleur', 'Blé');
	await copy.getByRole('button', { name: use }).click();
	await expect(copy.locator('#variant-price')).toHaveValue('33.34');
	await copy.getByRole('button', { name: 'Créer' }).click();
	await expect(page.getByRole('heading', { name: 'NUV-LAM-M-BL' })).toBeVisible();
	expect((await variantsOf(api, 1, 2)).find(({ sku }) => sku === 'NUV-LAM-M-BL')?.price).toBe(
		'33.34'
	);
});

test('previews the cost of a complete recipe line without saving it', async ({ page, api }) => {
	await seedLamp(api, [['M', 'Café']]);
	const supplier = created(await api.POST('/api/suppliers', { body: { name: 'Filéo' } }));
	created(
		await api.POST('/api/materials/{material_id}/offers', {
			params: { path: { material_id: 1 } },
			body: { supplier_id: supplier.id, lot_price: '13.2', quantity_per_lot: '10' }
		})
	);
	await page.goto('/products/1/versions/2/variants/1');
	await page.getByRole('button', { name: 'Nouvel élément' }).click();
	await page.locator('#line-new-element').click();
	await page.getByRole('option', { name: 'Câble textile', exact: true }).click();
	await page.locator('#line-new-quantity').fill('150');
	await expect(
		page.getByRole('row').filter({ has: page.locator('#line-new-element') })
	).toContainText('1,98 €');
	expect(await recipeOf(api, 1)).toHaveLength(0);
});

/** The elements of the recipe shown, in the order of its rows. */
function recipeElements(page: Page) {
	return page.locator('[id^="line-"][id$="-element"]');
}

/** The recipe of the variant `variant` in the API: what each line uses, and how much of it. */
async function recipeOf(api: Client, variant: number) {
	const lines = created(
		await api.GET(
			'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/recipe-lines',
			{
				params: { path: { product_id: 1, product_version_id: 2, product_variant_id: variant } }
			}
		)
	);

	return lines.map((line) =>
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
	page,
	api
}) => {
	await seedLamp(api, [['M', 'Café']]);

	await page.goto('/products/1/versions/2/variants/1');
	await expect(page.getByText("Rien pour l'instant")).toBeVisible();

	// Lines take the units of their element and show no cost.
	await addRecipeLine(page, 'Boîte kraft', '1');
	await addRecipeLine(page, 'NUV-SOCLE-M', '1', 'Sable');
	await expect(page.locator('[id^="line-"][id$="-filament"]')).toHaveText('Filix PLA Sable');
	await addRecipeLine(page, 'Câble textile', '150');
	await expect(page.getByRole('columnheader', { name: 'Coût' })).toBeVisible();
	await expect(recipeElements(page)).toHaveText(['NUV-SOCLE-M', 'Câble textile', 'Boîte kraft']);
	expect(await recipeOf(api, 1)).toEqual([
		{
			kind: 'printed_piece',
			printed_piece_id: 1,
			printed_piece_version_id: 2,
			filament_id: 1,
			count: 1
		},
		{ kind: 'material', material_id: 1, quantity: '1.5' },
		{ kind: 'material', material_id: 2, quantity: '1' }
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
	await page.getByPlaceholder('Rechercher…').fill('pla ard');
	await expect(page.getByRole('option')).toHaveCount(1);
	await page.getByRole('option', { name: 'Ardoise', exact: true }).click();
	await expect
		.poll(async () => recipeOf(api, 1))
		.toEqual([
			{
				kind: 'printed_piece',
				printed_piece_id: 1,
				printed_piece_version_id: 1,
				filament_id: 2,
				count: 3
			},
			{ kind: 'material', material_id: 1, quantity: '2' },
			{ kind: 'material', material_id: 2, quantity: '1' }
		]);

	// The saved recipe edits survive a reload from Rust and PostgreSQL.
	await page.reload();
	await expect(recipeElements(page)).toHaveText(['NUV-SOCLE-M', 'Câble textile', 'Boîte kraft']);
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v1');
	await expect(page.locator('[id^="line-"][id$="-quantity"]').nth(0)).toHaveValue('3');
	await expect(page.locator('[id^="line-"][id$="-quantity"]').nth(1)).toHaveValue('200');
	await expect(page.locator('[id^="line-"][id$="-filament"]')).toHaveText('Filix PLA Ardoise');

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
	expect(await recipeOf(api, 1)).toHaveLength(2);
});

test('refuses a second line of the same element, telling why on its row', async ({ page, api }) => {
	await seedLamp(api, [['M', 'Café']]);
	const taken = 'Cette variante a déjà une ligne de cet élément : modifiez plutôt sa quantité.';

	await page.goto('/products/1/versions/2/variants/1');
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
	expect(await recipeOf(api, 1)).toHaveLength(3);

	// A piece printed in the filament of another line of its version is refused on its row.
	const lines = created(
		await api.GET(
			'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/recipe-lines',
			{ params: { path: { product_id: 1, product_version_id: 2, product_variant_id: 1 } } }
		)
	);
	const slateLine = lines.find((line) => line.kind === 'printed_piece' && line.filament_id === 2);
	const slate = page
		.getByRole('row')
		.filter({ has: page.locator(`#line-${slateLine?.id}-filament`) });

	await slate.locator('[id$="-filament"]').click();
	await page.getByRole('option', { name: 'Sable', exact: true }).click();
	await expect(slate).toContainText(taken);
	await expect(slate.locator('[id$="-filament"]')).toContainText('Ardoise');
	expect((await recipeOf(api, 1)).filter((line) => line.kind === 'printed_piece')).toEqual([
		expect.objectContaining({ filament_id: 1 }),
		expect.objectContaining({ filament_id: 2 })
	]);
});

test('replaces a saved recipe element in place and uses the new piece defaults', async ({
	page,
	api
}) => {
	await seedLamp(api, [['M', 'Café']]);
	await page.goto('/products/1/versions/2/variants/1');
	await addRecipeLine(page, 'Câble textile', '150');
	await addRecipeLine(page, 'Boîte kraft', '1');

	const element = page.locator('#line-1-element');
	const quantity = page.locator('#line-1-quantity');
	const pick = async (name: string) => {
		await element.click();
		await page.getByRole('option', { name, exact: true }).click();
	};

	await pick('NUV-SOCLE-M');
	await expect(element).toHaveText('NUV-SOCLE-M');
	await expect(page.locator('#line-1-version')).toHaveText('v2');
	await expect(page.locator('#line-1-filament')).toHaveText('Filix PLA Ardoise');
	await expect(quantity).toHaveValue('1');

	await page.locator('#line-1-version').click();
	await page.getByRole('option', { name: 'v1', exact: true }).click();
	await page.locator('#line-1-filament').click();
	await page.getByRole('option', { name: 'Sable', exact: true }).click();
	await quantity.fill('3');
	await quantity.blur();
	await expect
		.poll(() => recipeOf(api, 1))
		.toContainEqual({
			kind: 'printed_piece',
			printed_piece_id: 1,
			printed_piece_version_id: 1,
			filament_id: 1,
			count: 3
		});

	// The API refuses a duplicate, leaving the previous element and its fields in place.
	const refused = page.waitForResponse(
		(response) =>
			response.request().method() === 'PATCH' && response.url().endsWith('/recipe-lines/1')
	);
	await pick('Boîte kraft');
	expect((await refused).ok()).toBe(false);
	await expect(
		page.getByRole('row').filter({ has: element }).getByText('Cette variante a déjà une ligne')
	).toBeVisible();
	await expect(element).toHaveText('NUV-SOCLE-M');

	await pick('Câble textile');
	await expect(element).toHaveText('Câble textile');
	await expect(page.locator('#line-1-filament')).toHaveCount(0);
	await expect(quantity).toHaveValue('100');
	await quantity.fill('250');
	await quantity.blur();
	await expect
		.poll(() => recipeOf(api, 1))
		.toContainEqual({
			kind: 'material',
			material_id: 1,
			quantity: '2.5'
		});

	await page.reload();
	await expect(element).toHaveText('Câble textile');
	await expect(quantity).toHaveValue('250');
	await expect(recipeElements(page)).toHaveCount(2);
});

test('saves the next recipe element selected while a replacement is in flight', async ({
	page,
	api
}) => {
	await seedLamp(api, [['M', 'Café']]);
	await page.goto('/products/1/versions/2/variants/1');
	await addRecipeLine(page, 'Câble textile', '150');

	const element = page.locator('#line-1-element');
	const quantity = page.locator('#line-1-quantity');
	const endpoint = '**/recipe-lines/1';
	let release = () => {};
	const held = new Promise<void>((resolve) => (release = resolve));
	await page.route(
		endpoint,
		async (route) => {
			await held;
			await route.continue();
		},
		{ times: 1 }
	);
	const started = page.waitForRequest(
		(request) => request.method() === 'PATCH' && request.url().endsWith('/recipe-lines/1')
	);
	await element.click();
	await page.getByRole('option', { name: 'NUV-SOCLE-M', exact: true }).click();
	await started;

	await element.click();
	await page.getByRole('option', { name: 'Câble textile', exact: true }).click();
	release();

	await expect
		.poll(() => recipeOf(api, 1))
		.toEqual([{ kind: 'material', material_id: 1, quantity: '1' }]);
	await expect(element).toHaveText('Câble textile');
	await expect(quantity).toHaveValue('100');
});

test('a new variant can start from another recipe, and a copy takes its recipe unless unticked', async ({
	page,
	api
}) => {
	await seedLamp(api, [['M', 'Café']]);

	const recipePath = {
		params: { path: { product_id: 1, product_version_id: 2, product_variant_id: 1 } }
	};

	created(
		await api.POST(
			'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/recipe-lines',
			{ ...recipePath, body: { kind: 'material', material_id: 1, quantity: '1.5' } }
		)
	);
	created(
		await api.POST(
			'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/recipe-lines',
			{ ...recipePath, body: { kind: 'material', material_id: 2, quantity: '1' } }
		)
	);
	await page.goto('/products/1');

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
	expect(await recipeOf(api, 2)).toEqual(await recipeOf(api, 1));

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
	expect(await recipeOf(api, 4)).toEqual([]);
});

test('keeps products, material offers and variant forms within the viewport', async ({
	page,
	api
}) => {
	await seedLamp(api, [['M', 'Café']]);

	async function checkWidths() {
		for (const width of [1440, 1280, 1024]) {
			await page.setViewportSize({ width, height: 900 });
			await expect(page.locator('html'), page.url()).toHaveJSProperty('scrollWidth', width);
		}
	}

	await page.goto('/products');
	await expect(page.getByRole('row').filter({ hasText: 'Nuvo' })).toBeVisible();
	await checkWidths();
	await expect(page.getByRole('button', { name: 'Nouveau produit' })).toBeInViewport({ ratio: 1 });

	await page.goto('/components/materials/1');
	await page.getByRole('button', { name: 'Nouvelle offre' }).click();
	await expect(page.locator('#offer-new-price')).toBeVisible();
	await checkWidths();

	await page.goto('/products/1/versions/2/variants/1');
	await addRecipeLine(page, 'NUV-SOCLE-M', '1', 'Sable');
	await checkWidths();
});

test('keeps variants close to the summary and the options editor compact at every width', async ({
	page,
	api
}) => {
	await seedWithAttributes(api, [{ category: 'Lampe', collection: 'Orbit' }]);
	await page.goto('/products/1');

	const variants = page.getByRole('heading', { name: 'Variantes', exact: true });
	const making = page.locator('#product-divider');
	const options = page.locator('section').filter({
		has: page.getByRole('heading', { name: 'Options', exact: true })
	});
	const add = options.getByRole('button', { name: 'Nouvelle option' });
	const fields = page.locator(
		'#product-divider, #product-labour-time, #product-environment, #product-labour-cost'
	);

	await expect(variants).toBeVisible();
	await expect(options.getByRole('table')).toHaveCount(0);

	async function checkWidths() {
		for (const width of [1440, 1280, 1024, 390]) {
			await page.setViewportSize({ width, height: 900 });
			await expect(page.locator('html')).toHaveJSProperty('scrollWidth', width);
			expect((await variants.boundingBox())!.y).toBeLessThan((await making.boundingBox())!.y);
			await add.scrollIntoViewIfNeeded();
			await expect(add).toBeInViewport({ ratio: 1 });
			await expect(fields).toHaveCount(4);

			const rows = await fields.evaluateAll((inputs) =>
				inputs.map((input) => input.closest('[data-slot="field"]')!.getBoundingClientRect().top)
			);
			expect(new Set(rows).size).toBe(width >= 1280 ? 1 : width === 1024 ? 2 : 4);
		}
	}

	await checkWidths();
	await add.focus();
	await add.press('Enter');
	const dialog = page.getByRole('dialog', { name: 'Nouvelle option' });
	await expect(dialog).toBeVisible();
	await choose(page, '#option-new-source', 'Couleur');
	await pickValues(page, '#option-new-values', ['Café']);
	await dialog.getByRole('button', { name: 'Créer', exact: true }).click();
	await expect(options.getByRole('table')).toBeVisible();
	await expect(page.locator('#option-0-name')).toHaveValue('Couleur');

	await page.emulateMedia({ colorScheme: 'dark' });
	await expect(page.locator('html')).toHaveClass(/dark/);
	await checkWidths();
	await page.locator('#option-0-name').fill('Couleur du socle');
	await page.locator('#option-0-name').press('Tab');
	await expect.poll(async () => (await optionsOf(api, 1, 1))[0].name).toBe('Couleur du socle');
});
