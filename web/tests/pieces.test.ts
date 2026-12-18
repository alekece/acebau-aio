import { readFileSync } from 'node:fs';

import type { Page } from '@playwright/test';

import { expect, test } from './coverage.js';
import { FakeApi, type PieceSeed } from './fake-api.js';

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

/** Deletes the current version, the version `replacement` becoming current in its place. */
async function deleteVersion(page: Page, replacement: string) {
	const confirmation = page.getByRole('alertdialog');

	await page.getByRole('button', { name: 'Supprimer la version' }).click();
	await expect(confirmation.getByRole('button', { name: 'Supprimer' })).toBeDisabled();
	await confirmation.getByRole('combobox', { name: 'Version qui devient courante' }).click();
	await page.getByRole('option', { name: replacement, exact: true }).click();
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
}

/** A fake API with two machine models and `pieces`. */
function profiledApi(pieces: PieceSeed[]) {
	const model = { power_consumption: '110', average_lifetime: '78840000', maintenance_cost: null };

	return new FakeApi(
		[],
		[
			{ ...model, brand: 'Printix', name: 'P1' },
			{ ...model, brand: 'Kubo', name: 'K2' }
		],
		[],
		[],
		{},
		[],
		pieces
	);
}

/** The rows of the profiles table, the new one included. */
function profileRows(page: Page) {
	return page
		.locator('#profiles')
		.getByRole('row')
		.filter({ has: page.getByRole('combobox') });
}

/** Adds a profile to the version shown, its nozzle 0.4 mm unless `nozzle` says otherwise. */
async function addProfile(
	page: Page,
	profile: { model: string; nozzle?: string; time: string; grams: string; stars: number }
) {
	await page.getByRole('button', { name: 'Nouveau profil' }).click();

	const row = profileRows(page).last();

	await expect(row.getByRole('button', { name: 'Valider la ligne' })).toBeDisabled();
	await row.getByRole('combobox', { name: 'Modèle' }).click();
	await page.getByRole('option', { name: profile.model }).click();
	if (profile.nozzle) await page.locator('#profile-new-nozzle').fill(profile.nozzle);
	await page.locator('#profile-new-time').fill(profile.time);
	await page.locator('#profile-new-grams').fill(profile.grams);
	await row.getByLabel(`Qualité ${profile.stars} sur 5`).click();
	await row.getByRole('button', { name: 'Valider la ligne' }).click();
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

test('copies a version, then deletes versions down to the piece, a replacement becoming current', async ({
	page
}) => {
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

	const picker = page.getByRole('combobox', { name: 'Version', exact: true });

	await open(page, api, '/components/pieces/1');
	await expect(page.getByText('socle-v2.3mf')).toBeVisible();

	await addVersion(page, 'v1');
	await expect(picker).toHaveText('v3');
	await expect(page.getByText('socle-v1.3mf')).toBeVisible();
	await expect(page.locator('#piece-description')).toHaveValue("À imprimer à l'envers.");

	const first = api.pieces[0].versions[0];
	const chooser = page.waitForEvent('filechooser');

	await page.getByRole('button', { name: 'Remplacer' }).and(page.locator('button')).click();
	await (await chooser).setFiles(file('socle-v3.3mf', 'v3'));
	await expect(page.getByText('socle-v3.3mf')).toBeVisible();
	expect(api.files.get(first.file_id!)?.content.toString()).toBe('v1');

	await deleteVersion(page, 'v1');
	await expect(picker).toHaveText('v1');
	expect(api.pieces[0].versions.map((version) => version.number)).toEqual([1, 2]);

	await deleteVersion(page, 'v2');
	await expect(picker).toHaveText('v2');
	await picker.click();
	await expect(page.getByRole('option', { name: 'v3' })).toBeDisabled();
	await expect(page.getByRole('option', { name: 'v1' })).toBeDisabled();
	await page.keyboard.press('Escape');

	await page.getByRole('button', { name: 'Supprimer la version' }).click();
	await expect(page.getByRole('alertdialog')).toContainText(
		"C'est la dernière version de la pièce : la pièce est supprimée avec elle."
	);
	await page.getByRole('alertdialog').getByRole('button', { name: 'Supprimer' }).click();
	await expect(page).toHaveURL(/\/components$/);
	await expect(rows(page)).toContainText(["Aucune pièce pour l'instant"]);
	expect([...api.files.values()].map((file) => file.content.toString()).sort()).toEqual([
		'v1',
		'v2',
		'v3'
	]);
});

test('refuses to delete a version whose recipe lines the replacement already has, naming the piece', async ({
	page
}) => {
	const api = new FakeApi(
		[],
		[],
		[],
		[],
		{ filament_kind: [{ name: 'PLA' }] },
		[{ name: 'Taille', shape: 'code', entries: [{ name: 'M' }] }],
		[{ reference: 'ONDRA-SOCLE-M' }],
		[],
		[
			{
				category: 'Lampe',
				collection: 'Ondra',
				options: [{ attribute: 'Taille', values: ['M'] }],
				variants: [['M']]
			}
		],
		[{ brand: 'Filix', kind: { name: 'PLA' }, colour: 'Sable', shade: '#d8c3a5' }]
	);

	await open(page, api, '/components/pieces/1');
	await addVersion(page);
	api.addRecipeLine(1, {
		kind: 'printed_piece',
		printed_piece_id: 1,
		printed_piece_version_id: 1,
		filament_id: 1,
		count: 1
	});
	api.addRecipeLine(1, {
		kind: 'printed_piece',
		printed_piece_id: 1,
		printed_piece_version_id: 2,
		filament_id: 1,
		count: 1
	});
	await page.reload();
	await deleteVersion(page, 'v1');

	await expect(page.getByRole('region', { name: 'Notifications' })).toContainText(
		'Les éléments listés existent déjà pour le remplaçant'
	);
	await expect(page.getByRole('region', { name: 'Notifications' })).toContainText('ONDRA-SOCLE-M');
	expect(api.pieces[0].versions).toHaveLength(2);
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

test('keeps a profile typed while a file uploads, then saves it', async ({ page }) => {
	const api = profiledApi([{ reference: 'TEST-SOCLE-M' }]);
	let release = () => {};
	const held = new Promise<void>((resolve) => (release = resolve));

	await open(page, api, '/components/pieces/1');
	await addProfile(page, { model: 'Printix P1', time: '84', grams: '70', stars: 5 });
	await expect.poll(() => api.printProfiles).toHaveLength(1);
	// Holds the request giving the version its file until the profile is typed.
	await page.route('**/api/printed-pieces/1/versions/1', async (route) => {
		if ((route.request().postDataJSON() as { file_id?: number }).file_id) await held;
		await route.fallback();
	});

	await page.getByLabel(VERSION_FILE, { exact: true }).setInputFiles(file('socle.3mf', 'v1'));
	await page.locator('#profile-0-grams').fill('75');
	release();
	await expect(page.getByText('socle.3mf')).toBeVisible();
	await expect(page.locator('#profile-0-grams')).toHaveValue('75');

	await page.locator('#profile-0-grams').press('Tab');
	await expect.poll(() => api.savedProfiles.at(-1)).toEqual({ filament_mass: '75' });
});

test('adds, edits and removes the profiles of a version, and copies them with it', async ({
	page
}) => {
	const api = profiledApi([{ reference: 'TEST-SOCLE-M' }]);

	await open(page, api, '/components/pieces/1');
	await addProfile(page, { model: 'Printix P1', time: '84', grams: '70', stars: 5 });
	await expect.poll(() => api.printProfiles).toHaveLength(1);
	expect(api.printProfiles[0]).toMatchObject({
		printed_piece_version_id: 1,
		machine_model_id: 1,
		nozzle_diameter: '400',
		printing_time: '5040',
		filament_mass: '70',
		pieces_per_plate: 1,
		quality: 5
	});

	await addProfile(page, { model: 'Kubo K2', nozzle: '0.6', time: '62', grams: '74', stars: 4 });
	await expect.poll(() => api.printProfiles).toHaveLength(2);
	expect(api.printProfiles[1]).toMatchObject({ nozzle_diameter: '600', printing_time: '3720' });

	await page.locator('#profile-1-grams').fill('75');
	await page.locator('#profile-1-grams').press('Tab');
	await expect.poll(() => api.savedProfiles.at(-1)).toEqual({ filament_mass: '75' });

	await addVersion(page, 'v1');
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v2');
	await expect(page.locator('#profile-0-time')).toHaveValue('84');
	await expect(page.locator('#profile-1-grams')).toHaveValue('75');

	await profileRows(page).nth(1).getByRole('button', { name: 'Retirer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('Supprimer le profil Kubo K2 0,6 mm ?');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(profileRows(page)).toHaveCount(1);
	expect(api.printProfiles.map((profile) => profile.printed_piece_version_id)).toEqual([1, 1, 2]);

	await addVersion(page);
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v3');
	await expect(
		page
			.locator('#profiles')
			.getByText('Aucun profil : aucune machine ne sait encore imprimer cette pièce')
	).toBeVisible();
});

test('lists the profiles of each piece and adds the first one from its warning', async ({
	page
}) => {
	const api = profiledApi([{ reference: 'TEST-SOCLE-M' }, { reference: 'TEST-TIGE' }]);
	const profile = { nozzle_diameter: '400', pieces_per_plate: 1, printed_piece_version_id: 1 };

	api.printProfiles.push(
		{
			...profile,
			id: 1,
			machine_model_id: 1,
			printing_time: '5040',
			filament_mass: '70',
			quality: 5
		},
		{
			...profile,
			id: 2,
			machine_model_id: 2,
			printing_time: '3720',
			filament_mass: '74',
			quality: 4
		}
	);

	await open(page, api);
	await expect(rows(page).first().getByRole('cell')).toContainText(['v1', '2', '1 h 24', '70 g']);
	await expect(rows(page).last().getByRole('cell')).toContainText(['v1', '0', '—', '—']);

	await rows(page).last().getByRole('button', { name: "Aucun profil d'impression" }).click();

	const dialog = page.getByRole('dialog');

	await expect(dialog.getByRole('button', { name: 'Créer' })).toBeDisabled();
	await dialog.locator('#profile-model').click();
	await page.getByRole('option', { name: 'Printix P1' }).click();
	await dialog.locator('#profile-time').fill('45');
	await dialog.locator('#profile-grams').fill('12');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(dialog).toBeHidden();
	await expect(rows(page).last().getByRole('cell')).toContainText(['v1', '1', '45 min', '12 g']);
	expect(api.printProfiles[2]).toMatchObject({
		printed_piece_version_id: 2,
		machine_model_id: 1,
		nozzle_diameter: '400',
		printing_time: '2700',
		filament_mass: '12',
		quality: 3
	});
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

test('deletes a piece and its versions once confirmed, keeping their files', async ({ page }) => {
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
	expect([...api.files.values()].map((file) => file.content.toString()).sort()).toEqual([
		'v1',
		'v2'
	]);
});
