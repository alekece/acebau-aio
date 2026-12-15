import { readFileSync } from 'node:fs';

import type { Page } from '@playwright/test';

import { expect, test } from './coverage.js';
import { FakeApi } from './fake-api.js';

const LIST = '/components?tab=pieces';
const SAMPLE = readFileSync('static/samples/sample.3mf');
const VERSION_FILE = 'Déposez le fichier 3MF de cette version ici ou cliquez pour le choisir';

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

/** The current version of the `index`th piece the fake API stores. */
function current(api: FakeApi, index = 0) {
	return api.currentOf(api.pieces[index]);
}

/** Adds a version to the piece shown, blank or copied from the version `copied`, such as `v1`. */
async function addVersion(page: Page, copied = 'Version vierge') {
	await page.getByRole('button', { name: 'Nouvelle version' }).click();
	await page.getByRole('menuitem', { name: copied, exact: true }).click();
}

/** Deletes the version shown once confirmed. */
async function deleteVersion(page: Page) {
	await page.getByRole('button', { name: 'Supprimer la version' }).click();
	await page.getByRole('alertdialog').getByRole('button', { name: 'Supprimer' }).click();
}

function file(name: string, content: Buffer | string) {
	return { name, mimeType: 'model/3mf', buffer: Buffer.from(content) };
}

test('lists pieces by reference with their current version, and opens one', async ({ page }) => {
	const api = new FakeApi(
		[],
		[],
		[],
		[],
		{},
		[],
		[
			{ reference: 'ONDRA-SOCLE-M', files: [{ name: 'socle-v1.3mf', content: 'v1' }] },
			{ reference: 'ONDRA-ABAT-JOUR' }
		]
	);

	await open(page, api);

	await expect(rows(page)).toHaveCount(2);
	await expect(rows(page).first()).toContainText('ONDRA-ABAT-JOUR');
	await expect(rows(page).first()).toContainText('v1');
	await expect(rows(page).last()).toContainText('v1');

	await rows(page).last().getByRole('cell').nth(1).click();
	await expect(page).toHaveURL(/\/components\/pieces\/1$/);
	await expect(page.getByRole('heading', { name: 'ONDRA-SOCLE-M' })).toBeVisible();
	await expect(page.getByText('socle-v1.3mf')).toBeVisible();
});

test('creates a piece with a file, adds a version, goes back to v1, downloads and previews it', async ({
	page
}) => {
	const api = new FakeApi();

	await open(page, api);
	await expect(rows(page)).toContainText(["Aucune pièce pour l'instant"]);

	await page.getByRole('button', { name: 'Nouvelle pièce' }).click();

	const dialog = page.getByRole('dialog');

	await dialog.locator('#piece-reference').fill('ONDRA-SOCLE-M');
	await dialog.locator('#piece-file').setInputFiles(file('socle-v1.3mf', SAMPLE));
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/components\/pieces\/1$/);
	await expect(page.getByRole('heading', { name: 'ONDRA-SOCLE-M' })).toHaveClass(/font-mono/);
	await expect(page.getByText('socle-v1.3mf')).toBeVisible();
	expect(api.pieces[0].reference).toBe('ONDRA-SOCLE-M');
	expect(current(api).number).toBe(1);

	await addVersion(page);
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v2');
	await page.getByLabel(VERSION_FILE, { exact: true }).setInputFiles(file('socle-v2.3mf', 'v2'));
	await expect(page.getByText('socle-v2.3mf')).toBeVisible();
	expect(current(api)).toMatchObject({ number: 2, description: null });

	await page.getByRole('combobox', { name: 'Version' }).click();
	await page.getByRole('option', { name: 'v1' }).click();
	await expect(page.getByText('socle-v1.3mf')).toBeVisible();
	await expect.poll(() => current(api).number).toBe(1);

	// A download bypasses the faked routes: the link is checked to serve the file of v1 as an attachment.
	const download = page.getByRole('link', { name: 'Télécharger' });

	await expect(download).toHaveAttribute('download');

	const downloaded = await page.evaluate(
		async (url) => {
			const response = await fetch(url ?? '');

			return {
				disposition: response.headers.get('content-disposition'),
				bytes: [...new Uint8Array(await response.arrayBuffer())]
			};
		},
		await download.getAttribute('href')
	);

	expect(downloaded.disposition).toBe('attachment; filename="socle-v1.3mf"');
	expect(Buffer.from(downloaded.bytes).equals(SAMPLE)).toBe(true);

	await page.getByRole('button', { name: 'Voir en 3D' }).click();
	await expect(dialog.getByRole('img', { name: 'ONDRA-SOCLE-M · v1' })).toBeVisible();
	await expect(dialog.locator('[data-status]')).toHaveAttribute('data-status', 'ready');
});

test('creates a piece without a file, then gives its version a file and replaces it', async ({
	page
}) => {
	const api = new FakeApi();

	await open(page, api);
	await page.getByRole('button', { name: 'Nouvelle pièce' }).click();
	await page.locator('#piece-reference').fill('ONDRA-ABAT-JOUR');
	await page.locator('#piece-description').fill('Abat-jour en PLA translucide.');
	await page.getByRole('dialog').getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/components\/pieces\/1$/);
	expect(current(api)).toMatchObject({
		number: 1,
		description: 'Abat-jour en PLA translucide.',
		file_id: null
	});
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v1');

	await page.getByLabel(VERSION_FILE, { exact: true }).setInputFiles(file('abat-jour.3mf', 'v1'));
	await expect(page.getByText('abat-jour.3mf')).toBeVisible();

	const chooser = page.waitForEvent('filechooser');

	await page.getByRole('button', { name: 'Remplacer' }).and(page.locator('button')).click();
	await (await chooser).setFiles(file('abat-jour-corrige.3mf', 'v1 corrigée'));
	await expect(page.getByText('abat-jour-corrige.3mf')).toBeVisible();
	expect(api.pieces[0].versions).toHaveLength(1);
	expect(api.files.get(current(api).file_id!)?.content.toString()).toBe('v1 corrigée');
});

test('stores no file for a refused piece, then one as v1 of the piece created', async ({
	page
}) => {
	const api = new FakeApi([], [], [], [], {}, [], [{ reference: 'ONDRA-SOCLE-M' }]);

	await open(page, api);
	await page.getByRole('button', { name: 'Nouvelle pièce' }).click();

	const dialog = page.getByRole('dialog');

	await dialog.locator('#piece-reference').fill('ONDRA-SOCLE-M');
	await dialog.locator('#piece-file').setInputFiles(file('socle-l.3mf', 'v1'));
	await dialog.getByRole('button', { name: 'Créer' }).click();
	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	expect(api.files.size).toBe(0);

	await dialog.locator('#piece-reference').fill('ONDRA-SOCLE-L');
	await expect(dialog.getByRole('button', { name: 'Créer' })).toBeEnabled();
	await dialog.getByRole('button', { name: 'Créer' }).click();
	await expect(page).toHaveURL(/\/components\/pieces\/2$/);
	await expect(page.getByText('socle-l.3mf')).toBeVisible();
	expect(api.files.size).toBe(1);
	expect(api.pieces[1].reference).toBe('ONDRA-SOCLE-L');
	expect(current(api, 1)).toMatchObject({ number: 1, file_id: [...api.files.keys()][0] });
});

test('duplicates a piece with its description and without its file', async ({ page }) => {
	const api = new FakeApi(
		[],
		[],
		[],
		[],
		{},
		[],
		[
			{
				reference: 'ONDRA-SOCLE-M',
				description: 'Base lestée de la lampe Ondra.',
				files: [{ name: 'socle-v1.3mf', content: 'v1' }]
			}
		]
	);

	await open(page, api);
	await rows(page).first().getByRole('button', { name: 'Dupliquer' }).click();

	const dialog = page.getByRole('dialog');

	await expect(dialog.locator('#piece-reference')).toHaveValue('ONDRA-SOCLE-M (copie)');
	await expect(dialog.locator('#piece-description')).toHaveValue('Base lestée de la lampe Ondra.');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/components\/pieces\/2$/);
	expect(api.pieces[1].reference).toBe('ONDRA-SOCLE-M (copie)');
	expect(api.pieces[1].versions).toEqual([
		{
			id: 2,
			printed_piece_id: 2,
			number: 1,
			description: 'Base lestée de la lampe Ondra.',
			file_id: null
		}
	]);
	await expect(page.getByLabel(VERSION_FILE, { exact: true })).toBeAttached();
});

test('copies a version, then deletes versions down to the piece', async ({ page }) => {
	const api = new FakeApi(
		[],
		[],
		[],
		[],
		{},
		[],
		[
			{
				reference: 'ONDRA-SOCLE-M',
				description: "À imprimer à l'envers.",
				files: [
					{ name: 'socle-v1.3mf', content: 'v1' },
					{ name: 'socle-v2.3mf', content: 'v2' }
				]
			}
		]
	);

	await open(page, api, '/components/pieces/1');
	await expect(page.getByText('socle-v2.3mf')).toBeVisible();

	await addVersion(page, 'v1');
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v3');
	await expect(page.getByText('socle-v1.3mf')).toBeVisible();
	await expect(page.locator('#piece-description')).toHaveValue("À imprimer à l'envers.");

	const first = api.pieces[0].versions[0];
	const chooser = page.waitForEvent('filechooser');

	await page.getByRole('button', { name: 'Remplacer' }).and(page.locator('button')).click();
	await (await chooser).setFiles(file('socle-v3.3mf', 'v3'));
	await expect(page.getByText('socle-v3.3mf')).toBeVisible();
	expect(api.files.get(first.file_id!)?.content.toString()).toBe('v1');

	await deleteVersion(page);
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v2');
	expect(api.pieces[0].versions.map((version) => version.number)).toEqual([1, 2]);

	await deleteVersion(page);
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v1');
	await page.getByRole('combobox', { name: 'Version' }).click();
	await expect(page.getByRole('option', { name: 'v3' })).toBeDisabled();
	await expect(page.getByRole('option', { name: 'v2' })).toBeDisabled();
	await page.keyboard.press('Escape');

	await page.getByRole('button', { name: 'Supprimer la version' }).click();
	await expect(page.getByRole('alertdialog')).toContainText(
		"C'est la dernière version de la pièce : la pièce est supprimée avec elle."
	);
	await page.getByRole('alertdialog').getByRole('button', { name: 'Supprimer' }).click();
	await expect(page).toHaveURL(/\/components$/);
	await expect(rows(page)).toContainText(["Aucune pièce pour l'instant"]);
	expect(api.files.size).toBe(0);
});

test('keeps a description typed while a file uploads, then saves it', async ({ page }) => {
	const api = new FakeApi([], [], [], [], {}, [], [{ reference: 'ONDRA-ABAT-JOUR' }]);
	let release = () => {};
	const held = new Promise<void>((resolve) => (release = resolve));

	await open(page, api, '/components/pieces/1');
	// Holds the request giving the version its file until the description is typed.
	await page.route('**/api/printed-pieces/1/versions/1', async (route) => {
		if ((route.request().postDataJSON() as { file_id?: number }).file_id) await held;
		await route.fallback();
	});

	await page.getByLabel(VERSION_FILE, { exact: true }).setInputFiles(file('abat-jour.3mf', 'v1'));
	await page.locator('#piece-description').fill('Abat-jour translucide.');
	release();
	await expect(page.getByText('abat-jour.3mf')).toBeVisible();
	await expect(page.locator('#piece-description')).toHaveValue('Abat-jour translucide.');

	await page.locator('#piece-description').press('Tab');
	await expect.poll(() => current(api).description).toBe('Abat-jour translucide.');
});

test('copies a version with its profiles', async ({ page }) => {
	const api = new FakeApi([], [], [], [], {}, [], [{ reference: 'ONDRA-SOCLE-M' }]);

	await open(page, api, '/components/pieces/1');
	await page.getByRole('button', { name: 'Nouveau profil' }).click();
	await page.getByRole('combobox', { name: 'Modèle' }).click();
	await page.getByRole('option', { name: 'Bambu Lab P1S' }).click();
	await page.locator('#profile-new-nozzle').fill('0.4');
	await page.locator('#profile-new-time').fill('92');
	await page.locator('#profile-new-grams').fill('76');
	await page.locator('#profile-new-plate').fill('1');
	await page.getByRole('button', { name: 'Valider la ligne' }).click();

	await addVersion(page);
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v2');
	await expect(
		page
			.locator('#profiles')
			.getByText('Aucun profil : aucune machine ne sait encore imprimer cette pièce')
	).toBeVisible();

	await addVersion(page, 'v1');
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v3');
	await expect(page.locator('#profile-0-time')).toHaveValue('92');
});

test('saves the reference and the version description when left, and shows a refusal', async ({
	page
}) => {
	const api = new FakeApi(
		[],
		[],
		[],
		[],
		{},
		[],
		[{ reference: 'ONDRA-SOCLE-M' }, { reference: 'ONDRA-SOCLE-L' }]
	);

	await open(page, api, '/components/pieces/1');

	const reference = page.locator('#piece-reference');

	await reference.fill('ONDRA-SOCLE-S');
	await reference.press('Tab');
	await expect.poll(() => api.pieces[0].reference).toBe('ONDRA-SOCLE-S');
	await expect(page.getByRole('heading', { name: 'ONDRA-SOCLE-S' })).toBeVisible();

	await page.locator('#piece-description').fill("À imprimer à l'envers.");
	await page.locator('#piece-description').press('Tab');
	await expect.poll(() => current(api).description).toBe("À imprimer à l'envers.");

	await reference.fill('ONDRA-SOCLE-L');
	await reference.press('Tab');
	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	expect(api.pieces[0].reference).toBe('ONDRA-SOCLE-S');

	await reference.fill('');
	await reference.press('Tab');
	await expect(
		page.getByText('Une valeur est manquante ou invalide ; corrigez-la puis réessayez.')
	).toBeVisible();
	expect(api.pieces[0].reference).toBe('ONDRA-SOCLE-S');
});

test('deletes a piece with its versions and their files once confirmed', async ({ page }) => {
	const api = new FakeApi(
		[],
		[],
		[],
		[],
		{},
		[],
		[
			{
				reference: 'ONDRA-SOCLE-M',
				files: [
					{ name: 'socle-v1.3mf', content: 'v1' },
					{ name: 'socle-v2.3mf', content: 'v2' }
				]
			}
		]
	);

	await open(page, api);
	await rows(page).first().getByRole('button', { name: 'Supprimer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('Supprimer ONDRA-SOCLE-M ?');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(rows(page)).toContainText(["Aucune pièce pour l'instant"]);
	expect(api.pieces).toHaveLength(0);
	expect(api.files.size).toBe(0);
});
