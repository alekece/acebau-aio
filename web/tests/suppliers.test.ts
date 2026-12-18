import type { Page } from '@playwright/test';

import { expect, test } from './coverage.js';
import { FakeApi } from './fake-api.js';

const LIST = '/components?tab=suppliers';

const leroyMerlin = {
	name: 'Leroy Merlin',
	website: 'leroymerlin.fr',
	phone: '+33297000000',
	note: 'Magasin de Lanester'
};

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

test('lists suppliers with sorting, search and pages of 15 rows', async ({ page }) => {
	const api = new FakeApi(
		[],
		[],
		[],
		[
			leroyMerlin,
			{ name: 'Packhelp', email: 'contact@packhelp.fr' },
			...Array.from({ length: 15 }, (_, index) => ({
				name: `Grossiste ${String(index + 1).padStart(2, '0')}`
			}))
		]
	);

	await open(page, api);

	await expect(rows(page)).toHaveCount(15);
	await expect(rows(page).first()).toContainText('Grossiste 01');
	await expect(
		page.getByText(["Données d'ex", 'emple pour valider le style.'].join(''))
	).toHaveCount(0);

	await page.getByRole('button', { name: 'Nom' }).click();
	await page.getByRole('button', { name: 'Nom' }).click();
	await expect(rows(page).first()).toContainText('Packhelp');

	await page.getByPlaceholder('Rechercher…').fill('02 97');
	await expect(rows(page)).toHaveCount(1);
	await expect(rows(page).first()).toContainText('02 97 00 00 00');
	await expect(rows(page).first()).toContainText('Magasin de Lanester');

	await rows(page).first().getByRole('cell').nth(1).click();
	await expect(page).toHaveURL(/\/components\/suppliers\/1$/);
	await expect(page.getByRole('heading', { name: 'Leroy Merlin' })).toBeVisible();
	await expect(page.locator('#supplier-phone')).toHaveValue('02 97 00 00 00');
});

test('adds a supplier, refuses an invalid email on its page and deletes it', async ({ page }) => {
	const api = new FakeApi();

	await open(page, api);
	await expect(rows(page)).toContainText(["Aucun fournisseur pour l'instant"]);

	await page.getByRole('button', { name: 'Nouveau fournisseur' }).click();

	const dialog = page.getByRole('dialog');

	await dialog.locator('#supplier-name').fill('Leroy Merlin');
	await dialog.locator('#supplier-phone').pressSequentially('0297000000');
	await expect(dialog.locator('#supplier-phone')).toHaveValue('02 97 00 00 00');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/components\/suppliers\/1$/);
	await expect(page.getByRole('heading', { name: 'Leroy Merlin' })).toBeVisible();
	expect(api.savedSuppliers[0]).toEqual({
		name: 'Leroy Merlin',
		website: null,
		email: null,
		phone: '02 97 00 00 00',
		note: null
	});
	expect(api.suppliers[0].phone).toBe('+33297000000');
	await expect(page.locator('#supplier-phone')).toHaveValue('02 97 00 00 00');

	const email = page.locator('#supplier-email');

	await email.fill('contact.leroymerlin.fr');
	await email.press('Tab');
	await expect(page.locator('#supplier-email-error')).toBeVisible();
	expect(api.suppliers[0].email).toBeNull();

	await page.locator('#supplier-note').fill('Magasin de Lanester');
	await page.locator('#supplier-note').press('Tab');
	await expect.poll(() => api.suppliers[0].note).toBe('Magasin de Lanester');
	expect(api.savedSuppliers.at(-1)).toEqual({ note: 'Magasin de Lanester' });
	await expect(email).toHaveValue('contact.leroymerlin.fr');

	await email.fill('contact@leroymerlin.fr');
	await email.press('Tab');
	await expect.poll(() => api.suppliers[0].email).toBe('contact@leroymerlin.fr');
	await expect(page.locator('#supplier-email-error')).toHaveCount(0);

	await page.reload();
	await expect(page.locator('#supplier-email')).toHaveValue('contact@leroymerlin.fr');
	await expect(page.locator('#supplier-phone')).toHaveValue('02 97 00 00 00');

	await page.getByRole('link', { name: 'Fournisseurs' }).click();

	const row = rows(page).filter({ hasText: 'Leroy Merlin' });

	await expect(row).toContainText('02 97 00 00 00');
	await row.getByRole('button', { name: 'Supprimer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('La suppression est définitive.');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(row).toHaveCount(0);
	expect(api.suppliers).toHaveLength(0);
});

test('keeps a rejected international phone number from creating a supplier', async ({ page }) => {
	const api = new FakeApi();

	await open(page, api);
	await page.getByRole('button', { name: 'Nouveau fournisseur' }).click();

	const dialog = page.getByRole('dialog');
	const phone = dialog.locator('#supplier-phone');
	const create = dialog.getByRole('button', { name: 'Créer' });

	await dialog.locator('#supplier-name').fill('Leroy Merlin');
	await phone.fill('+120255501234');
	await expect(phone).toHaveValue('+120255501234');
	await expect(phone).toHaveAttribute('aria-invalid', 'true');
	await expect(create).toBeDisabled();

	await expect(dialog).toBeVisible();
	await expect(phone).toHaveValue('+120255501234');
	expect(api.suppliers).toHaveLength(0);

	await phone.fill('+12025550123');
	await create.click();
	await expect(page).toHaveURL(/\/components\/suppliers\/1$/);
	expect(api.suppliers[0].phone).toBe('+12025550123');
});

test('a late supplier save does not replace a material heading', async ({ page }) => {
	const api = new FakeApi(
		[],
		[],
		[],
		[leroyMerlin],
		{},
		[],
		[],
		[{ name: 'Douille E14', unit: 'piece' }]
	);

	await open(page, api, '/components/suppliers/1');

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
	await expect.poll(() => api.suppliers[0].note).toBe('Nouveau commerce');
	await expect(page.getByRole('heading', { name: 'Douille E14' })).toBeVisible();
});

test('clears an optional field on the page', async ({ page }) => {
	const api = new FakeApi([], [], [], [leroyMerlin]);

	await open(page, api, '/components/suppliers/1');

	const phone = page.locator('#supplier-phone');

	await expect(phone).toHaveValue('02 97 00 00 00');
	await phone.fill('');
	await phone.press('Tab');
	await expect.poll(() => api.suppliers[0].phone).toBeNull();
	expect(api.savedSuppliers.at(-1)).toEqual({ phone: null });
});

test('duplicates a supplier through the dialog, then opens the copy', async ({ page }) => {
	const api = new FakeApi([], [], [], [leroyMerlin]);

	await open(page, api);
	await rows(page).first().getByRole('button', { name: 'Dupliquer' }).click();

	const dialog = page.getByRole('dialog');

	await expect(dialog.locator('#supplier-name')).toHaveValue('Leroy Merlin (copie)');
	await expect(dialog.locator('#supplier-phone')).toHaveValue('02 97 00 00 00');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/components\/suppliers\/2$/);
	await expect(page.getByRole('heading', { name: 'Leroy Merlin (copie)' })).toBeVisible();
	expect(api.suppliers[1]).toMatchObject({ ...leroyMerlin, name: 'Leroy Merlin (copie)' });
});

test('says why a supplier request failed from its error code', async ({ page }) => {
	const api = new FakeApi([], [], [], [leroyMerlin, { name: 'Weldom' }]);

	await open(page, api);
	await page.getByRole('button', { name: 'Nouveau fournisseur' }).click();
	await page.getByRole('dialog').locator('#supplier-name').fill('Weldom');
	await page.getByRole('dialog').getByRole('button', { name: 'Créer' }).click();

	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	await expect(page.getByRole('dialog')).toBeVisible();
	expect(api.suppliers).toHaveLength(2);

	await page.goto('/components/suppliers/1');
	await page.locator('#supplier-name').fill('Weldom');
	await page.locator('#supplier-name').press('Tab');

	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	await expect(page.getByRole('heading', { name: 'Leroy Merlin' })).toBeVisible();

	await page.goto('/components/suppliers/9');
	await expect(page.getByText("Cet élément n'existe plus.")).toBeVisible();
});

/** A supplier selling a material and a filament, and another selling the material too. */
function sellingApi() {
	const api = new FakeApi(
		[],
		[],
		[],
		[{ name: 'Atelier Nord' }, { name: 'Comptoir Sud' }],
		{ filament_kind: [{ name: 'PLA Matte' }] },
		[],
		[],
		[{ name: 'Câble textile', unit: 'metre' }],
		[],
		[{ brand: 'Marque Alpha', kind: { name: 'PLA Matte' }, colour: 'Café', shade: '#6f4e37' }]
	);

	api.addOffer(1, { supplier_id: 1, brand: 'Filéo', lot_price: '12.90', quantity_per_lot: '10' });
	api.addOffer(1, { supplier_id: 2, lot_price: '14', quantity_per_lot: '10' });
	api.addOffer(1, { supplier_id: 1, lot_price: '16.99', quantity_per_lot: '1000' }, 'filaments');

	return api;
}

test('lists the offers of a supplier, each opening its item', async ({ page }) => {
	const api = sellingApi();

	await open(page, api, '/components/suppliers/1');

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

test('shows the supplier again when going back from one of its items', async ({ page }) => {
	const api = sellingApi();

	await open(page, api, '/components/suppliers/1');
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
	page
}) => {
	const api = sellingApi();

	await open(page, api);
	await rows(page)
		.filter({ hasText: 'Atelier Nord' })
		.getByRole('button', { name: 'Supprimer' })
		.click();

	const confirmation = page.getByRole('alertdialog');

	await expect(
		confirmation.getByRole('row').filter({ hasNot: page.getByRole('columnheader') })
	).toHaveText([
		'Offre Câble textile · Atelier Nord Supprimé',
		'Offre Marque Alpha PLA Matte Café · Atelier Nord Supprimé'
	]);
	await expect(
		confirmation.getByRole('link', { name: 'Câble textile · Atelier Nord' })
	).toHaveAttribute('href', '/components/materials/1');
	await expect(confirmation.getByLabel('Remplacer par')).toHaveCount(0);
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(rows(page).filter({ hasText: 'Atelier Nord' })).toHaveCount(0);
	expect(api.offers.map((offer) => offer.supplier_id)).toEqual([2]);

	await page.getByRole('tab', { name: 'Matériaux' }).click();
	await expect(rows(page).filter({ hasText: 'Câble textile' })).toContainText('1,40 €/m');
	await page.getByRole('tab', { name: 'Filaments' }).click();
	await expect(rows(page).filter({ hasText: 'Café' })).not.toContainText('€/kg');
});
