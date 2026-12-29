import type { Page } from '@playwright/test';

import type { components } from '../src/lib/api/schema.js';
import { created, type Client } from './seed.js';
import { expect, test } from './services.js';

type NewFilament = components['schemas']['NewFilament'];

const LIST = '/components?tab=filaments';

const cafe: NewFilament = {
	brand: 'Marque Alpha',
	kind: { name: 'PLA Matte' },
	colour: 'Café',
	shade: '#6f4e37'
};

async function seedFilaments(api: Client, list: NewFilament[] = [], supplierNames: string[] = []) {
	const referentials = created(await api.GET('/api/referentials'));
	const kindRef = referentials.find(
		(item) => 'builtin' in item && item.builtin === 'filament_kind'
	)!;

	for (const name of supplierNames) created(await api.POST('/api/suppliers', { body: { name } }));
	for (const body of list) created(await api.POST('/api/filaments', { body }));

	return kindRef.id;
}

async function filament(api: Client, id: number) {
	return created(
		await api.GET('/api/filaments/{filament_id}', { params: { path: { filament_id: id } } })
	);
}

async function filaments(api: Client) {
	return created(await api.GET('/api/filaments')).records;
}

async function filamentOffers(api: Client, id: number) {
	return created(
		await api.GET('/api/filaments/{filament_id}/offers', { params: { path: { filament_id: id } } })
	);
}

async function kindEntries(api: Client, referentialId: number) {
	return created(
		await api.GET('/api/referentials/{referential_id}/entries', {
			params: { path: { referential_id: referentialId } }
		})
	);
}

/** The bodies the page sends from now on to create or change a filament, in order. */
function savedFilaments(page: Page) {
	const bodies: unknown[] = [];

	page.on('request', (request) => {
		if (
			['POST', 'PATCH'].includes(request.method()) &&
			/^\/api\/filaments(\/\d+)?$/.test(new URL(request.url()).pathname)
		) {
			bodies.push(request.postDataJSON());
		}
	});

	return bodies;
}

/** The bodies the page sends from now on to create or change a filament offer, in order. */
function savedOffers(page: Page) {
	const bodies: unknown[] = [];

	page.on('request', (request) => {
		if (
			['POST', 'PATCH'].includes(request.method()) &&
			/^\/api\/filaments\/\d+\/offers(\/\d+)?$/.test(new URL(request.url()).pathname)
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
	page,
	api
}) => {
	await seedFilaments(
		api,
		[
			cafe,
			...Array.from({ length: 15 }, (_, index) => ({
				brand: 'Marque Beta',
				kind: { name: 'PLA' },
				colour: `Teinte ${String(index + 1).padStart(2, '0')}`,
				shade: '#ffffff'
			}))
		],
		['Boutique Nord']
	);
	created(
		await api.POST('/api/filaments/{filament_id}/offers', {
			params: { path: { filament_id: 1 } },
			body: { supplier_id: 1, lot_price: '14.39', quantity_per_lot: '1000' }
		})
	);
	created(
		await api.POST('/api/filaments/{filament_id}/offers', {
			params: { path: { filament_id: 1 } },
			body: { supplier_id: 1, lot_price: '16.99', quantity_per_lot: '1000' }
		})
	);

	await page.goto(LIST);

	await expect(rows(page)).toHaveCount(15);

	const first = rows(page).first();

	for (const [column, text] of ['Marque Alpha', 'PLA Matte', 'Café', '14,39 €/kg', '2'].entries()) {
		await expect(first.getByRole('cell').nth(column)).toHaveText(text);
	}
	const swatch = first.getByRole('cell', { name: 'Café' }).locator('span[aria-hidden="true"]');
	await expect(swatch).toHaveCSS('background-color', 'rgb(111, 78, 55)');
	await expect(swatch).toHaveCSS('border-radius', '3px');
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
	await page.getByRole('button', { name: 'Teinte', exact: true }).click();
	await expect(page.getByLabel('Teinte 1', { exact: true })).toHaveValue('#6f4e37');
});

test('saves and shows a horizontal filament gradient', async ({ page, api }) => {
	await seedFilaments(api, [cafe]);
	await page.goto('/components/filaments/1');

	await page.setViewportSize({ width: 1440, height: 900 });
	const trigger = page.getByRole('button', { name: 'Teinte', exact: true });
	await trigger.press('Enter');
	const picker = page.getByRole('dialog', { name: 'Teinte' });
	const add = picker.getByRole('button', { name: 'Ajouter une couleur' });

	await add.click();
	await picker.getByLabel('Teinte 2', { exact: true }).fill('#ffffff');
	await add.click();
	await picker.getByLabel('Teinte 3', { exact: true }).fill('#000000');
	await add.click();
	await picker.getByLabel('Teinte 4', { exact: true }).fill('#446688');
	await expect(add).toBeDisabled();

	await expect
		.poll(async () => (await filament(api, 1)).shade)
		.toBe('linear-gradient(to right, #6f4e37, #ffffff, #000000, #446688)');
	await page.keyboard.press('Escape');
	await expect(picker).toBeHidden();
	await expect(trigger).toBeFocused();

	await page.goto(LIST);
	await expect(
		rows(page).first().getByRole('cell', { name: 'Café' }).locator('span[aria-hidden="true"]')
	).toHaveCSS(
		'background-image',
		'linear-gradient(to right, rgb(111, 78, 55), rgb(255, 255, 255), rgb(0, 0, 0), rgb(68, 102, 136))'
	);
	await rows(page).first().getByRole('cell').nth(1).click();
	await trigger.click();
	await expect(picker.getByLabel('Teinte 4', { exact: true })).toHaveValue('#446688');

	await picker.getByRole('button', { name: 'Retirer la couleur 2' }).click();
	await expect
		.poll(async () => (await filament(api, 1)).shade)
		.toBe('linear-gradient(to right, #6f4e37, #000000, #446688)');
	await picker.getByRole('button', { name: 'Retirer la couleur 3' }).click();
	await picker.getByRole('button', { name: 'Retirer la couleur 2' }).click();
	await expect.poll(async () => (await filament(api, 1)).shade).toBe('#6f4e37');
	await expect(picker.getByLabel('Teinte 1', { exact: true })).toHaveValue('#6f4e37');
});

test('adds a filament taking the shade of a known colour, saves its fields, duplicates and deletes it', async ({
	page,
	api
}) => {
	const kindId = await seedFilaments(api, [cafe]);
	const saved = savedFilaments(page);

	await page.goto(LIST);
	await page.getByRole('button', { name: 'Nouveau filament' }).click();

	const dialog = page.getByRole('dialog', { name: 'Nouveau filament' });
	const create = dialog.getByRole('button', { name: 'Créer' });

	await expect(create).toBeDisabled();

	await choose(page, '#filament-brand', 'Marque Gamma');
	await choose(page, '#filament-kind', 'PLA');
	await expect(create).toBeDisabled();
	await choose(page, '#filament-colour', 'Café');
	await dialog.getByRole('button', { name: 'Teinte', exact: true }).click();
	await expect(page.getByLabel('Teinte 1', { exact: true })).toHaveValue('#6f4e37');
	await page.keyboard.press('Escape');
	await create.click();

	await expect(page).toHaveURL(/\/components\/filaments\/2$/);
	await expect(page.getByRole('heading', { name: 'Marque Gamma PLA Café' })).toBeVisible();
	expect(saved.at(-1)).toEqual({
		brand: 'Marque Gamma',
		kind: { name: 'PLA' },
		colour: 'Café',
		shade: '#6f4e37',
		note: null
	});

	await choose(page, '#filament-kind', 'PLA Bois');
	await expect(page.getByRole('heading', { name: 'Marque Gamma PLA Bois Café' })).toBeVisible();
	expect(saved.at(-1)).toEqual({ kind: { name: 'PLA Bois' } });
	expect((await kindEntries(api, kindId)).map((entry) => entry.name)).toContain('PLA Bois');

	await choose(page, '#filament-colour', 'Sable');
	await expect.poll(async () => (await filament(api, 2)).colour).toBe('Sable');
	expect(saved.at(-1)).toEqual({ colour: 'Sable' });

	await page.locator('#filament-note').fill('Bobine en carton');
	await page.locator('#filament-note').press('Tab');
	await expect.poll(async () => (await filament(api, 2)).note).toBe('Bobine en carton');
	expect(saved.at(-1)).toEqual({ note: 'Bobine en carton' });

	await page.reload();
	await expect(page.locator('#filament-colour')).toHaveText('Sable');
	await expect(page.locator('#filament-note')).toHaveValue('Bobine en carton');

	await page.getByRole('link', { name: 'Filaments' }).click();

	const gamma = rows(page).filter({ hasText: 'Marque Gamma' });

	await expect(gamma).toContainText('PLA Bois');
	await gamma.getByRole('button', { name: 'Dupliquer' }).click();

	const copyDialog = page.getByRole('dialog', { name: 'Dupliquer' });

	await expect(copyDialog.locator('#filament-colour')).toHaveText('Sable');
	await expect(copyDialog.locator('#filament-kind')).toHaveText('PLA Bois');
	await choose(page, '#filament-brand', 'Marque Delta');
	await copyDialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/components\/filaments\/3$/);
	expect(await filament(api, 3)).toMatchObject({
		colour: 'Sable',
		note: 'Bobine en carton'
	});

	await page.getByRole('link', { name: 'Filaments' }).click();

	const copy = rows(page).filter({ hasText: 'Marque Delta' });

	await copy.getByRole('button', { name: 'Supprimer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('Marque Delta PLA Bois Sable');
	await expect(confirmation).toContainText('La suppression est définitive.');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(copy).toHaveCount(0);
	expect(await filaments(api)).toHaveLength(2);
});

test('adds a filament with two offers, one from a supplier typed anew, and lists its best price', async ({
	page,
	api
}) => {
	await seedFilaments(api, [cafe], ['Boutique Nord']);

	const saved = savedOffers(page);

	await page.goto('/components/filaments/1');
	await expect(page.getByText('Aucune offre')).toBeVisible();

	await addOffer(page, {
		supplier: 'Boutique Nord',
		price: '14.39',
		link: 'https://nord.example/cafe'
	});
	await expect(offerRows(page)).toHaveCount(1);
	await addOffer(page, { supplier: 'Boutique Sud', price: '16.99', link: '' });
	await expect(offerRows(page)).toHaveCount(2);

	const suppliers = created(await api.GET('/api/suppliers')).records;

	expect(suppliers.map((supplier) => supplier.name)).toEqual(['Boutique Nord', 'Boutique Sud']);
	expect(saved).toEqual([
		{ supplier_id: 1, lot_price: '14.39', link: 'https://nord.example/cafe' },
		{ supplier_id: 2, lot_price: '16.99', link: null }
	]);

	await page.reload();
	await expect(offerRows(page)).toHaveCount(2);
	await expect(page.locator('#offer-0-price')).toHaveValue('14.39');
	await expect(page.locator('#offer-1-price')).toHaveValue('16.99');
	const link = page.locator('#offer-0-link');
	const field = page.locator('[data-slot="input-group"]').filter({ has: link });
	const openLink = field.getByRole('link', { name: 'Ouvrir le lien' });
	const disabledLink = field.getByRole('button', { name: 'Ouvrir le lien' });

	await expect(openLink).toHaveAttribute('href', 'https://nord.example/cafe');
	for (const invalid of ['', 'example', 'javascript:void(0)']) {
		await link.fill(invalid);
		await expect(disabledLink).toBeVisible();
		await expect(disabledLink).toBeDisabled();
		await expect(openLink).toHaveCount(0);
	}

	const editedUrl = 'https://nord.example/edited-offer';
	await page.context().route(editedUrl, (route) => route.fulfill({ body: 'Supplier offer' }));
	await link.fill(editedUrl);
	await expect(openLink).toHaveAttribute('href', editedUrl);

	const popupPromise = page.waitForEvent('popup');
	await openLink.click();

	const popup = await popupPromise;

	await expect(popup).toHaveURL(editedUrl);
	await expect.poll(async () => (await filamentOffers(api, 1))[0].link).toBe(editedUrl);
	await popup.close();

	await page.getByRole('link', { name: 'Filaments' }).click();
	await expect(rows(page).first()).toContainText('14,39 €/kg');
	await expect(rows(page).first().getByRole('cell').nth(4)).toHaveText('2');
});

test('edits a filament offer in place and asks before removing it', async ({ page, api }) => {
	await seedFilaments(api, [cafe], ['Boutique Nord', 'Boutique Sud']);
	created(
		await api.POST('/api/filaments/{filament_id}/offers', {
			params: { path: { filament_id: 1 } },
			body: { supplier_id: 1, lot_price: '14.39', quantity_per_lot: '1000' }
		})
	);
	created(
		await api.POST('/api/filaments/{filament_id}/offers', {
			params: { path: { filament_id: 1 } },
			body: { supplier_id: 2, lot_price: '16.99', quantity_per_lot: '1000' }
		})
	);

	const saved = savedOffers(page);

	await page.goto('/components/filaments/1');

	await page.locator('#offer-1-price').fill('12.5');
	await page.locator('#offer-1-price').press('Tab');
	await expect.poll(async () => (await filament(api, 1)).best_price).toBe('12.5');
	expect(saved.at(-1)).toEqual({ lot_price: '12.5' });

	await choose(page, '#offer-0-supplier', 'Boutique Sud');
	await expect.poll(async () => (await filamentOffers(api, 1))[0].supplier_id).toBe(2);

	await offerRows(page).first().getByRole('button', { name: 'Retirer' }).click();
	await page.getByRole('alertdialog').getByRole('button', { name: 'Supprimer' }).click();
	await expect(offerRows(page)).toHaveCount(1);
	expect(await filament(api, 1)).toMatchObject({ best_price: '12.5', offer_count: 1 });
});

test('keeps the colour and diagonal shade when duplicating a filament', async ({ page, api }) => {
	const shade = 'linear-gradient(to bottom right, #6f4e37, #ffffff, #442266, #132457)';
	const colour = 'Café des montagnes aux reflets violets';
	await seedFilaments(api, [{ ...cafe, colour, shade }]);
	await page.setViewportSize({ width: 390, height: 844 });

	await page.goto(LIST);
	await expect(rows(page).first()).toContainText('PLA Matte');
	await rows(page).first().getByRole('button', { name: 'Actions' }).click();
	await page.getByRole('menuitem', { name: 'Dupliquer' }).click();

	const dialog = page.getByRole('dialog', { name: 'Dupliquer' });

	const name = dialog.locator('#filament-colour');
	await expect(name).toHaveText(colour);
	await expect
		.poll(() => name.locator('span').evaluate((text) => text.scrollWidth <= text.clientWidth))
		.toBe(true);
	const trigger = dialog.getByRole('button', { name: 'Teinte', exact: true });
	await expect(trigger.locator('span')).toHaveCSS(
		'background-image',
		'linear-gradient(to right bottom, rgb(111, 78, 55), rgb(255, 255, 255), rgb(68, 34, 102), rgb(19, 36, 87))'
	);
	await trigger.click();
	const picker = page.getByRole('dialog', { name: 'Teinte' });
	for (const [index, stop] of ['#6f4e37', '#ffffff', '#442266', '#132457'].entries()) {
		await expect(picker.getByLabel(`Teinte ${index + 1}`, { exact: true })).toHaveValue(stop);
	}
	await page.keyboard.press('Escape');
	await expect(dialog).toBeVisible();
	await expect(trigger).toBeFocused();
	await dialog.getByRole('button', { name: 'Créer' }).click();

	const conflict = dialog.getByRole('alert');
	await expect(conflict).toHaveText(
		'Un filament existe déjà avec cette marque, ce type et cette couleur.'
	);
	expect(await filaments(api)).toHaveLength(1);

	await choose(page, '#filament-brand', 'Marque Beta');
	await expect(conflict).toHaveCount(0);
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(
		page.getByRole('heading', { name: `Marque Beta PLA Matte ${colour}` })
	).toBeVisible();
	expect(await filaments(api)).toMatchObject([
		{ brand: cafe.brand, colour, shade },
		{ brand: 'Marque Beta', colour, shade }
	]);
});

test('says when a filament no longer exists', async ({ page }) => {
	await page.goto('/components/filaments/9');
	await expect(page.getByText("Cet élément n'existe plus.")).toBeVisible();
});

test('waits for filament kinds and choices when those requests arrive late', async ({
	page,
	api
}) => {
	await seedFilaments(api, [cafe]);

	await page.route('**/api/referentials/*/entries', async (route) => {
		await new Promise((resolve) => setTimeout(resolve, 250));
		await route.continue();
	});
	await page.route('**/api/filaments/colours', async (route) => {
		await new Promise((resolve) => setTimeout(resolve, 250));
		await route.continue();
	});

	await page.goto(LIST);
	await rows(page).first().getByRole('button', { name: 'Supprimer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('Marque Alpha PLA Matte Café');
	await confirmation.getByRole('button', { name: 'Annuler' }).click();

	await page.getByRole('button', { name: 'Nouveau filament' }).click();

	const dialog = page.getByRole('dialog', { name: 'Nouveau filament' });

	await choose(page, '#filament-brand', 'Marque Gamma');
	await choose(page, '#filament-kind', 'PLA');
	await choose(page, '#filament-colour', 'Café');
	await dialog.getByRole('button', { name: 'Teinte', exact: true }).click();
	await expect(page.getByLabel('Teinte 1', { exact: true })).toHaveValue('#6f4e37');
	await page.keyboard.press('Escape');
});

test('opens no filament dialog once another tab shows', async ({ page, api }) => {
	await seedFilaments(api, [cafe]);

	let release = () => {};
	const held = new Promise<void>((resolve) => (release = resolve));

	await page.route('**/api/filaments/colours', async (route) => {
		await held;
		await route.continue();
	});

	await page.goto(LIST);
	await page.getByRole('button', { name: 'Nouveau filament' }).click();
	await page.getByRole('tab', { name: 'Fournisseurs', exact: true }).click();
	await page.getByRole('button', { name: 'Nouveau fournisseur' }).click();

	const supplierDialog = page.getByRole('dialog', { name: 'Nouveau fournisseur' });
	const colours = page.waitForResponse('**/api/filaments/colours');

	await expect(supplierDialog).toBeVisible();
	release();
	await colours;
	await expect(supplierDialog).toBeVisible();
	await expect(page.getByRole('dialog', { name: 'Nouveau filament' })).toBeHidden();
});

test('duplicates a filament with or without its supplier offers', async ({ page, api }) => {
	await seedFilaments(api, [cafe], ['Boutique Nord']);
	created(
		await api.POST('/api/filaments/{filament_id}/offers', {
			params: { path: { filament_id: 1 } },
			body: { supplier_id: 1, lot_price: '14.39', link: 'https://example.com/offer' }
		})
	);
	const original = await filamentOffers(api, 1);

	await page.goto(LIST);
	const source = rows(page).filter({ hasText: cafe.brand });
	await source.getByRole('button', { name: 'Dupliquer' }).click();
	const dialog = page.getByRole('dialog', { name: 'Dupliquer' });
	const checkbox = dialog.getByRole('checkbox', { name: 'Dupliquer les offres' });
	await expect(checkbox).not.toBeChecked();
	await choose(page, '#filament-brand', 'Marque Beta');
	await dialog.getByRole('button', { name: 'Créer' }).click();
	await expect(page).toHaveURL(/\/components\/filaments\/2$/);
	expect(await filamentOffers(api, 2)).toEqual([]);

	await page.getByRole('link', { name: 'Filaments' }).click();
	await source.getByRole('button', { name: 'Dupliquer' }).click();
	await choose(page, '#filament-brand', 'Marque Gamma');
	await checkbox.click();
	await dialog.getByRole('button', { name: 'Créer' }).click();
	await expect(page).toHaveURL(/\/components\/filaments\/3$/);
	const copied = await filamentOffers(api, 3);

	expect(copied).toHaveLength(1);
	expect(copied[0]).toMatchObject({
		supplier_id: 1,
		lot_price: '14.39',
		link: 'https://example.com/offer'
	});
	expect(copied[0].id).not.toBe(original[0].id);
	expect(await filamentOffers(api, 1)).toEqual(original);
});
