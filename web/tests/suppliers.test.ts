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
	await expect(page.getByText("Données d'exemple pour valider le style.")).toHaveCount(0);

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
	await expect(
		page.getByText('Saisissez une adresse e-mail au format nom@exemple.fr.')
	).toBeVisible();
	await expect(
		page.getByText('Une valeur est manquante ou invalide ; corrigez-la puis réessayez.')
	).toBeVisible();
	expect(api.suppliers[0].email).toBeNull();

	await email.fill('contact@leroymerlin.fr');
	await email.press('Tab');
	await expect.poll(() => api.suppliers[0].email).toBe('contact@leroymerlin.fr');
	await expect(page.getByText('Saisissez une adresse e-mail')).toHaveCount(0);

	await page.locator('#supplier-note').fill('Magasin de Lanester');
	await page.locator('#supplier-note').press('Tab');
	await expect.poll(() => api.suppliers[0].note).toBe('Magasin de Lanester');
	expect(api.savedSuppliers.at(-1)).toEqual({ note: 'Magasin de Lanester' });

	await page.reload();
	await expect(page.locator('#supplier-email')).toHaveValue('contact@leroymerlin.fr');
	await expect(page.locator('#supplier-phone')).toHaveValue('02 97 00 00 00');

	await page.getByRole('link', { name: 'Fournisseurs' }).click();

	const row = rows(page).filter({ hasText: 'Leroy Merlin' });

	await expect(row).toContainText('02 97 00 00 00');
	await row.getByRole('button', { name: 'Supprimer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('Le fournisseur est supprimé définitivement.');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(row).toHaveCount(0);
	expect(api.suppliers).toHaveLength(0);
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
