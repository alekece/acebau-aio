import type { Page } from '@playwright/test';

import type { components } from '../src/lib/api/schema.js';
import { created, type Client } from './seed.js';
import { expect, test } from './services.js';

type NewSupplier = components['schemas']['Supplier'];

const LIST = '/components?tab=suppliers';

const loftDepot = {
	name: 'Loft Depot',
	website: 'https://loftdepot.fr',
	phone: '+33297000000',
	note: 'Magasin de la Gare'
};

/** Adds `suppliers` in order, so the first gets the identifier 1. */
async function addSuppliers(api: Client, suppliers: NewSupplier[]) {
	for (const body of suppliers) created(await api.POST('/api/suppliers', { body }));
}

async function supplier(api: Client, id: number) {
	return created(
		await api.GET('/api/suppliers/{supplier_id}', { params: { path: { supplier_id: id } } })
	);
}

async function suppliers(api: Client) {
	return created(await api.GET('/api/suppliers')).records;
}

/** The bodies the page sends from now on to create or change a supplier, in order. */
function savedSuppliers(page: Page) {
	const bodies: unknown[] = [];

	page.on('request', (request) => {
		if (
			['POST', 'PATCH'].includes(request.method()) &&
			/^\/api\/suppliers(\/\d+)?$/.test(new URL(request.url()).pathname)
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

test('lists suppliers with sorting, search and pages of 15 rows', async ({ page, api }) => {
	await addSuppliers(api, [
		loftDepot,
		{ name: 'Parcelbox', email: 'contact@parcelbox.fr' },
		...Array.from({ length: 15 }, (_, index) => ({
			name: `Grossiste ${String(index + 1).padStart(2, '0')}`
		}))
	]);

	await page.goto(LIST);

	await expect(rows(page)).toHaveCount(15);
	await expect(rows(page).first()).toContainText('Grossiste 01');
	await expect(
		page.getByText(["Données d'ex", 'emple pour valider le style.'].join(''))
	).toHaveCount(0);

	await page.getByRole('button', { name: 'Nom' }).click();
	await page.getByRole('button', { name: 'Nom' }).click();
	await expect(rows(page).first()).toContainText('Parcelbox');

	await page.getByPlaceholder('Rechercher…').fill('02 97');
	await expect(rows(page)).toHaveCount(1);
	await expect(rows(page).first()).toContainText('02 97 00 00 00');
	await expect(rows(page).first()).toContainText('Magasin de la Gare');

	await rows(page).first().getByRole('cell').nth(1).click();
	await expect(page).toHaveURL(/\/components\/suppliers\/1$/);
	await expect(page.getByRole('heading', { name: 'Loft Depot' })).toBeVisible();
	await expect(page.locator('#supplier-phone')).toHaveValue('02 97 00 00 00');
	await expect(page.getByRole('link', { name: 'Ouvrir le lien' })).toHaveAttribute(
		'href',
		'https://loftdepot.fr/'
	);
});

test('opens a valid supplier website from the create dialog', async ({ page }) => {
	await page.goto(LIST);
	await page.getByRole('button', { name: 'Nouveau fournisseur' }).click();

	const dialog = page.getByRole('dialog');
	const site = dialog.locator('#supplier-site');
	const disabledLink = dialog.getByRole('button', { name: 'Ouvrir le lien' });

	for (const value of ['', 'depot.example', 'mailto:contact@depot.example']) {
		await site.fill(value);
		await expect(disabledLink).toBeVisible();
		await expect(disabledLink).toBeDisabled();
	}

	const url = 'https://depot.example/contact';
	await page.context().route(url, (route) => route.fulfill({ body: 'Supplier site' }));
	await site.fill(url);
	await site.press('Tab');
	await expect(dialog.getByRole('link', { name: 'Ouvrir le lien' })).toBeFocused();

	const popupPromise = page.waitForEvent('popup');
	await page.keyboard.press('Enter');
	const popup = await popupPromise;
	await expect(popup).toHaveURL(url);
	await popup.close();
	await expect(dialog).toBeVisible();
});

test('adds a supplier, refuses an invalid email on its page and deletes it', async ({
	page,
	api
}) => {
	const saved = savedSuppliers(page);

	await page.goto(LIST);
	await expect(rows(page)).toContainText(["Aucun fournisseur pour l'instant"]);

	await page.getByRole('button', { name: 'Nouveau fournisseur' }).click();

	const dialog = page.getByRole('dialog');
	const create = dialog.getByRole('button', { name: 'Créer' });
	const name = dialog.locator('#supplier-name');

	await expect(name).toHaveAttribute('required', '');
	await expect(create).toBeDisabled();
	await name.fill('Loft Depot');
	await expect(create).toBeEnabled();
	await name.fill('   ');
	await expect(create).toBeDisabled();
	await name.fill('Loft Depot');
	await dialog.locator('#supplier-phone').pressSequentially('0297000000');
	await expect(dialog.locator('#supplier-phone')).toHaveValue('02 97 00 00 00');
	await create.click();

	await expect(page).toHaveURL(/\/components\/suppliers\/1$/);
	await expect(page.getByRole('heading', { name: 'Loft Depot' })).toBeVisible();
	expect(saved[0]).toEqual({
		name: 'Loft Depot',
		website: null,
		email: null,
		phone: '02 97 00 00 00',
		note: null
	});
	expect((await supplier(api, 1)).phone).toBe('+33297000000');
	await expect(page.locator('#supplier-phone')).toHaveValue('02 97 00 00 00');

	const email = page.locator('#supplier-email');

	await email.fill('contact.loftdepot.fr');
	await email.press('Tab');
	await expect(page.locator('#supplier-email-error')).toBeVisible();
	expect((await supplier(api, 1)).email).toBeNull();

	await page.locator('#supplier-note').fill('Magasin de la Gare');
	await page.locator('#supplier-note').press('Tab');
	await expect.poll(async () => (await supplier(api, 1)).note).toBe('Magasin de la Gare');
	expect(saved.at(-1)).toEqual({ note: 'Magasin de la Gare' });
	await expect(email).toHaveValue('contact.loftdepot.fr');

	await email.fill('contact@loftdepot.fr');
	await email.press('Tab');
	await expect.poll(async () => (await supplier(api, 1)).email).toBe('contact@loftdepot.fr');
	await expect(page.locator('#supplier-email-error')).toHaveCount(0);

	await page.reload();
	await expect(page.locator('#supplier-email')).toHaveValue('contact@loftdepot.fr');
	await expect(page.locator('#supplier-phone')).toHaveValue('02 97 00 00 00');

	await page.getByRole('link', { name: 'Fournisseurs' }).click();

	const row = rows(page).filter({ hasText: 'Loft Depot' });

	await expect(row).toContainText('02 97 00 00 00');
	await row.getByRole('button', { name: 'Supprimer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('La suppression est définitive.');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(row).toHaveCount(0);
	expect(await suppliers(api)).toHaveLength(0);
});

test('keeps a rejected international phone number from creating a supplier', async ({
	page,
	api
}) => {
	await page.goto(LIST);
	await page.getByRole('button', { name: 'Nouveau fournisseur' }).click();

	const dialog = page.getByRole('dialog');
	const phone = dialog.locator('#supplier-phone');
	const create = dialog.getByRole('button', { name: 'Créer' });

	await dialog.locator('#supplier-name').fill('Loft Depot');
	await phone.fill('+120255501234');
	await expect(phone).toHaveValue('+120255501234');
	await expect(phone).toHaveAttribute('aria-invalid', 'true');
	await expect(create).toBeDisabled();

	await expect(dialog).toBeVisible();
	await expect(phone).toHaveValue('+120255501234');
	expect(await suppliers(api)).toHaveLength(0);

	await phone.fill('+12025550123');
	await create.click();
	await expect(page).toHaveURL(/\/components\/suppliers\/1$/);
	expect((await supplier(api, 1)).phone).toBe('+12025550123');
});

test('a late supplier save does not replace a material heading', async ({ page, api }) => {
	await addSuppliers(api, [loftDepot]);
	created(await api.POST('/api/materials', { body: { name: 'Douille E14', unit: 'piece' } }));

	await page.goto('/components/suppliers/1');

	let releasePatch: () => void = () => {};
	let patchStarted: () => void = () => {};
	const patchReleased = new Promise<void>((resolve) => (releasePatch = resolve));
	const started = new Promise<void>((resolve) => (patchStarted = resolve));

	await page.route('**/api/suppliers/1', async (route) => {
		if (route.request().method() === 'PATCH') {
			patchStarted();
			await patchReleased;
		}

		await route.fallback();
	});

	await page.locator('#supplier-note').fill('Nouveau commerce');
	await page.locator('#supplier-note').press('Tab');
	await started;
	await page.getByRole('link', { name: 'Fournisseurs' }).click();
	await page.getByRole('tab', { name: 'Matériaux' }).click();
	await page.getByRole('link', { name: 'Douille E14' }).click();
	await expect(page).toHaveURL(/\/components\/materials\/1$/);
	await expect(page.getByRole('heading', { name: 'Douille E14' })).toBeVisible();

	releasePatch();
	await expect.poll(async () => (await supplier(api, 1)).note).toBe('Nouveau commerce');
	await expect(page.getByRole('heading', { name: 'Douille E14' })).toBeVisible();
});

test('clears an optional field on the page', async ({ page, api }) => {
	await addSuppliers(api, [loftDepot]);

	const saved = savedSuppliers(page);

	await page.goto('/components/suppliers/1');

	const phone = page.locator('#supplier-phone');

	await expect(phone).toHaveValue('02 97 00 00 00');
	await phone.fill('');
	await phone.press('Tab');
	await expect.poll(async () => (await supplier(api, 1)).phone).toBeNull();
	expect(saved.at(-1)).toEqual({ phone: null });
});

test('duplicates a supplier through the dialog, then opens the copy', async ({ page, api }) => {
	await addSuppliers(api, [loftDepot]);

	await page.goto(LIST);
	await rows(page).first().getByRole('button', { name: 'Dupliquer' }).click();

	const dialog = page.getByRole('dialog');

	await expect(dialog.locator('#supplier-name')).toHaveValue('Loft Depot (copie)');
	await expect(dialog.locator('#supplier-phone')).toHaveValue('02 97 00 00 00');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/components\/suppliers\/2$/);
	await expect(page.getByRole('heading', { name: 'Loft Depot (copie)' })).toBeVisible();
	expect(await supplier(api, 2)).toMatchObject({ ...loftDepot, name: 'Loft Depot (copie)' });
});

test('says why a supplier request failed from its error code', async ({ page, api }) => {
	await addSuppliers(api, [loftDepot, { name: 'Workbench' }]);

	await page.goto(LIST);
	await page.getByRole('button', { name: 'Nouveau fournisseur' }).click();
	await page.getByRole('dialog').locator('#supplier-name').fill('Workbench');
	await page.getByRole('dialog').getByRole('button', { name: 'Créer' }).click();

	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	await expect(page.getByRole('dialog')).toBeVisible();
	expect(await suppliers(api)).toHaveLength(2);

	await page.goto('/components/suppliers/1');
	await page.locator('#supplier-name').fill('Workbench');
	await page.locator('#supplier-name').press('Tab');

	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	await expect(page.getByRole('heading', { name: 'Loft Depot' })).toBeVisible();

	await page.goto('/components/suppliers/9');
	await expect(page.getByText("Cet élément n'existe plus.")).toBeVisible();
});

/** Adds a supplier selling a material and a filament, and another selling the material too. */
async function addSellingSuppliers(api: Client) {
	await addSuppliers(api, [{ name: 'Atelier Nord' }, { name: 'Comptoir Sud' }]);

	const cable = created(
		await api.POST('/api/materials', { body: { name: 'Câble textile', unit: 'metre' } })
	);
	const filament = created(
		await api.POST('/api/filaments', {
			body: { brand: 'Marque Alpha', kind: { name: 'PLA Matte' }, colour: 'Café', shade: '#6f4e37' }
		})
	);
	const material = { params: { path: { material_id: cable.id } } };

	created(
		await api.POST('/api/materials/{material_id}/offers', {
			...material,
			body: { supplier_id: 1, brand: 'Filéo', lot_price: '12.90', quantity_per_lot: '10' }
		})
	);
	created(
		await api.POST('/api/materials/{material_id}/offers', {
			...material,
			body: { supplier_id: 2, lot_price: '14', quantity_per_lot: '10' }
		})
	);
	created(
		await api.POST('/api/filaments/{filament_id}/offers', {
			params: { path: { filament_id: filament.id } },
			body: { supplier_id: 1, lot_price: '16.99', quantity_per_lot: '1000' }
		})
	);
}

/** The offers on the material and the filament of `addSellingSuppliers`. */
async function sellingOffers(api: Client) {
	const material = created(
		await api.GET('/api/materials/{material_id}/offers', { params: { path: { material_id: 1 } } })
	);
	const filament = created(
		await api.GET('/api/filaments/{filament_id}/offers', { params: { path: { filament_id: 1 } } })
	);

	return [...material, ...filament];
}

test('lists the offers of a supplier, each opening its item', async ({ page, api }) => {
	await addSellingSuppliers(api);

	await page.goto('/components/suppliers/1');

	const offers = page.getByRole('row').filter({ has: page.getByRole('link') });

	await expect(offers).toHaveCount(2);
	await expect(offers.nth(0).getByRole('cell')).toHaveText(['Câble textile', 'Filéo', '1,29 €/m']);
	await expect(offers.nth(1).getByRole('cell')).toHaveText([
		'Marque Alpha PLA Matte Café',
		'',
		'16,99 €/kg'
	]);

	await offers.nth(1).getByRole('cell').nth(2).click();
	await expect(page).toHaveURL(/\/components\/filaments\/1$/);
	await expect(page.getByRole('heading', { name: 'Marque Alpha PLA Matte Café' })).toBeVisible();
});

test('shows the supplier again when going back from one of its items', async ({ page, api }) => {
	await addSellingSuppliers(api);

	await page.goto('/components/suppliers/1');
	await page.getByRole('link', { name: 'Câble textile' }).click();
	await expect(page).toHaveURL(/\/components\/materials\/1$/);
	await expect(page.locator('#material-name')).toHaveValue('Câble textile');

	await page.goBack();
	await expect(page).toHaveURL(/\/components\/suppliers\/1$/);
	await expect(page.getByRole('heading', { name: 'Atelier Nord' })).toBeVisible();
	await expect(page.locator('#supplier-name')).toHaveValue('Atelier Nord');
	await expect(page.locator('#material-name')).toHaveCount(0);
});

test('lists its offers when deleting a supplier, offers no replacement, then deletes them', async ({
	page,
	api
}) => {
	await addSellingSuppliers(api);

	await page.goto(LIST);
	await rows(page)
		.filter({ hasText: 'Atelier Nord' })
		.getByRole('button', { name: 'Supprimer' })
		.click();

	const confirmation = page.getByRole('alertdialog');

	await expect(
		confirmation.getByRole('row').filter({ hasNot: page.getByRole('columnheader') })
	).toHaveText([
		'Offre Câble textile · Atelier Nord',
		'Offre Marque Alpha PLA Matte Café · Atelier Nord'
	]);
	await expect(
		confirmation.getByRole('link', { name: 'Câble textile · Atelier Nord' })
	).toHaveAttribute('href', '/components/materials/1');
	await expect(confirmation.getByLabel('Remplacer par')).toHaveCount(0);
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(rows(page).filter({ hasText: 'Atelier Nord' })).toHaveCount(0);
	expect((await sellingOffers(api)).map((offer) => offer.supplier_id)).toEqual([2]);

	await page.getByRole('tab', { name: 'Matériaux' }).click();
	await expect(rows(page).filter({ hasText: 'Câble textile' })).toContainText('1,40 €/m');
	await page.getByRole('tab', { name: 'Filaments' }).click();
	await expect(rows(page).filter({ hasText: 'Café' })).not.toContainText('€/kg');
});
