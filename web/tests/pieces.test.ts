import { readFileSync } from 'node:fs';

import type { Page } from '@playwright/test';

import { fakePieceDeletionImpact } from './fake-api.js';
import { created, upload, type Client } from './seed.js';
import { expect, test } from './services.js';

const LIST = '/components?tab=pieces';
const SAMPLE = readFileSync('static/samples/sample.3mf');

type PieceSeed = {
	reference: string;
	description?: string;
	files?: { name: string; content: Buffer | string }[];
};

async function addPieces(api: Client, list: PieceSeed[]) {
	for (const seed of list) {
		const [first, ...rest] = seed.files ?? [];
		const firstFileId = first ? await upload(api, first.name, first.content) : undefined;
		const piece = created(
			await api.POST('/api/printed-pieces', {
				body: {
					reference: seed.reference,
					...(seed.description ? { description: seed.description } : {}),
					...(firstFileId ? { file_id: firstFileId } : {})
				}
			})
		);

		for (const next of rest) {
			const version = created(
				await api.POST('/api/printed-pieces/{printed_piece_id}/versions', {
					params: { path: { printed_piece_id: piece.id } },
					body: {}
				})
			);
			const fileId = await upload(api, next.name, next.content);

			created(
				await api.PATCH(
					'/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}',
					{
						params: { path: { printed_piece_id: piece.id, printed_piece_version_id: version.id } },
						body: { file_id: fileId }
					}
				)
			);
		}
	}
}

async function piece(api: Client, id: number) {
	return created(
		await api.GET('/api/printed-pieces/{printed_piece_id}', {
			params: { path: { printed_piece_id: id } }
		})
	);
}

async function pieces(api: Client) {
	return created(await api.GET('/api/printed-pieces')).records;
}

async function pieceVersions(api: Client, id: number) {
	return created(
		await api.GET('/api/printed-pieces/{printed_piece_id}/versions', {
			params: { path: { printed_piece_id: id } }
		})
	);
}

async function current(api: Client, id = 1) {
	return (await piece(api, id)).current_version;
}

async function profiles(api: Client, pieceId: number, versionId: number) {
	return created(
		await api.GET(
			'/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}/profiles',
			{ params: { path: { printed_piece_id: pieceId, printed_piece_version_id: versionId } } }
		)
	);
}

async function fileText(api: Client, id: number) {
	return created(
		await api.GET('/api/files/{file_id}/content', {
			params: { path: { file_id: id } },
			parseAs: 'text'
		})
	);
}

/** The bodies the page sends from now on to create or change a print profile, in order. */
function savedProfiles(page: Page) {
	const bodies: unknown[] = [];

	page.on('request', (request) => {
		if (
			['POST', 'PATCH'].includes(request.method()) &&
			/^\/api\/printed-pieces\/\d+\/versions\/\d+\/profiles(\/\d+)?$/.test(
				new URL(request.url()).pathname
			)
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

/** Adds a version to the piece shown, starting from the parts of the version shown in `copied`; blank without. */
async function addVersion(page: Page, copied: { details?: boolean; profiles?: boolean } = {}) {
	await page.getByRole('button', { name: 'Nouvelle version' }).click();

	const dialog = page.getByRole('dialog', { name: 'Nouvelle version' });

	if (!copied.details)
		await dialog.getByLabel('Reprendre la description et le fichier 3MF').click();
	if (!copied.profiles) await dialog.getByLabel('Copier les profils').click();
	await dialog.getByRole('button', { name: 'Créer' }).click();
	await expect(dialog).toBeHidden();
}

/** Deletes the current version, the version `replacement` becoming current in its place. */
async function deleteVersion(page: Page, replacement: string, preselected?: string) {
	const confirmation = page.getByRole('alertdialog');
	const picker = confirmation.getByRole('combobox', {
		name: 'Version qui devient courante et reprend les lignes de recette'
	});

	await page.getByRole('button', { name: 'Supprimer la version' }).click();
	if (preselected) await expect(picker).toHaveText(preselected);
	if (replacement !== preselected) {
		await picker.click();
		await page.getByRole('option', { name: replacement, exact: true }).click();
	}
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
}

/** Seeds two machine models and `list` of pieces. */
async function seedProfiled(api: Client, list: PieceSeed[]) {
	const model = { power_consumption: '110', average_lifetime: '78840000', maintenance_cost: null };

	created(
		await api.POST('/api/machine-models', { body: { ...model, brand: 'Prinvix', name: 'P100' } })
	);
	created(
		await api.POST('/api/machine-models', { body: { ...model, brand: 'Kubrix', name: 'K20' } })
	);
	await addPieces(api, list);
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

	const row = profileRows(page).first();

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

/** Opens the picker via `trigger`, imports `content` and links it. */
async function importAndPick(
	page: Page,
	trigger: ReturnType<Page['getByRole']>,
	content: ReturnType<typeof file>
) {
	await trigger.click();

	const dialog = page.getByRole('dialog', { name: 'Choisir un fichier' });
	const chooser = page.waitForEvent('filechooser');

	await dialog.getByRole('button', { name: 'Importer un fichier' }).click();
	await (await chooser).setFiles(content);
	await dialog.getByRole('button', { name: 'Sélectionner', exact: true }).click();
	await expect(dialog).toBeHidden();
}

test('lists pieces by reference with their current version, and opens one', async ({
	page,
	api
}) => {
	await addPieces(api, [
		{ reference: 'ORBIT-SOCLE-M', files: [{ name: 'socle-v1.3mf', content: 'v1' }] },
		{ reference: 'ORBIT-ABAT-JOUR' }
	]);

	await page.goto(LIST);

	await expect(rows(page)).toHaveCount(2);
	await expect(rows(page).first()).toContainText('ORBIT-ABAT-JOUR');
	await expect(rows(page).first()).toContainText('v1');
	await expect(rows(page).last()).toContainText('v1');

	await rows(page).last().getByRole('cell').nth(1).click();
	await expect(page).toHaveURL(/\/components\/pieces\/1$/);
	await expect(page.getByRole('heading', { name: 'ORBIT-SOCLE-M' })).toBeVisible();
	await expect(page.getByText('socle-v1.3mf')).toBeVisible();
});

test('creates a piece, picks its file, adds a version, goes back to v1, downloads and previews it', async ({
	page,
	api
}) => {
	await page.goto(LIST);
	await expect(rows(page)).toContainText(["Aucune pièce pour l'instant"]);

	await page.getByRole('button', { name: 'Nouvelle pièce' }).click();

	const dialog = page.getByRole('dialog');

	await expect(dialog.locator('#piece-file')).toHaveCount(0);
	await dialog.locator('#piece-reference').fill('ORBIT-SOCLE-M');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/components\/pieces\/1$/);
	await expect(page.getByRole('heading', { name: 'ORBIT-SOCLE-M' })).toHaveClass(/font-mono/);
	await expect(page.getByText('Aucun modèle 3D')).toBeVisible();
	await importAndPick(
		page,
		page.getByRole('button', { name: 'Ajouter un modèle' }),
		file('socle-v1.3mf', SAMPLE)
	);
	await expect(page.getByText('socle-v1.3mf')).toBeVisible();
	expect((await piece(api, 1)).reference).toBe('ORBIT-SOCLE-M');
	expect((await current(api)).number).toBe(1);

	await addVersion(page);
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v2');
	await importAndPick(
		page,
		page.getByRole('button', { name: 'Ajouter un modèle' }),
		file('socle-v2.3mf', 'v2')
	);
	await expect(page.getByText('socle-v2.3mf')).toBeVisible();
	expect(await current(api)).toMatchObject({ number: 2, description: null });

	await page.getByRole('combobox', { name: 'Version' }).click();
	await page.getByRole('option', { name: 'v1' }).click();
	await expect(page.getByText('socle-v1.3mf')).toBeVisible();
	await expect.poll(async () => (await current(api)).number).toBe(1);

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

	expect(downloaded.disposition).toMatch(/^attachment; filename="socle-v1\.3mf"/);
	expect(Buffer.from(downloaded.bytes).equals(SAMPLE)).toBe(true);

	await page.getByRole('button', { name: 'Voir en 3D' }).click();
	await expect(dialog.getByRole('img', { name: 'ORBIT-SOCLE-M · v1' })).toBeVisible();
	await expect(dialog.locator('[data-status]')).toHaveAttribute('data-status', 'ready');
});

test('creates a piece without a file, then gives its version a file and replaces it', async ({
	page,
	api
}) => {
	await page.goto(LIST);
	await page.getByRole('button', { name: 'Nouvelle pièce' }).click();
	await page.locator('#piece-reference').fill('ORBIT-ABAT-JOUR');
	await page.locator('#piece-description').fill('Abat-jour en PLA translucide.');
	await page.getByRole('dialog').getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/components\/pieces\/1$/);
	expect(await current(api)).toMatchObject({
		number: 1,
		description: 'Abat-jour en PLA translucide.',
		file_id: null
	});
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v1');

	await importAndPick(
		page,
		page.getByRole('button', { name: 'Ajouter un modèle' }),
		file('abat-jour.3mf', 'v1')
	);
	await expect(page.getByText('abat-jour.3mf')).toBeVisible();

	await importAndPick(
		page,
		page.getByRole('button', { name: 'Remplacer' }),
		file('abat-jour-corrige.3mf', 'v1 corrigée')
	);
	await expect(page.getByText('abat-jour-corrige.3mf')).toBeVisible();
	expect(await pieceVersions(api, 1)).toHaveLength(1);
	expect(await fileText(api, (await current(api)).file_id!)).toBe('v1 corrigée');
});

test('refuses a duplicate reference on creation, then creates the piece with another', async ({
	page,
	api
}) => {
	await addPieces(api, [{ reference: 'ORBIT-SOCLE-M' }]);

	await page.goto(LIST);
	await page.getByRole('button', { name: 'Nouvelle pièce' }).click();

	const dialog = page.getByRole('dialog');

	await dialog.locator('#piece-reference').fill('ORBIT-SOCLE-M');
	await dialog.getByRole('button', { name: 'Créer' }).click();
	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();

	await dialog.locator('#piece-reference').fill('ORBIT-SOCLE-L');
	await expect(dialog.getByRole('button', { name: 'Créer' })).toBeEnabled();
	await dialog.getByRole('button', { name: 'Créer' }).click();
	await expect(page).toHaveURL(/\/components\/pieces\/\d+$/);

	const createdId = Number(new URL(page.url()).pathname.split('/').at(-1));

	expect((await piece(api, createdId)).reference).toBe('ORBIT-SOCLE-L');
	expect(await current(api, createdId)).toMatchObject({ number: 1, file_id: null });
});

test('duplicates only the selected profiles and 3MF file of the current piece version', async ({
	page,
	api
}) => {
	const reference = 'ORBIT-SOCLE-M';
	const description = 'Base lestée de la lampe Orbit.';
	await seedProfiled(api, [
		{
			reference,
			description: 'Ancienne description.',
			files: [
				{ name: 'socle-v1.3mf', content: SAMPLE },
				{ name: 'socle-v2.3mf', content: SAMPLE }
			]
		}
	]);

	const source = await current(api);
	const path = { printed_piece_id: 1, printed_piece_version_id: source.id };
	created(
		await api.PATCH('/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}', {
			params: { path },
			body: { description }
		})
	);
	const profile = {
		machine_model_id: 1,
		nozzle_diameter: '400',
		pieces_per_plate: 2,
		printing_time: '5040',
		filament_mass: '70',
		quality: 5
	};
	for (const version of await pieceVersions(api, 1)) {
		created(
			await api.POST(
				'/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}/profiles',
				{
					params: { path: { ...path, printed_piece_version_id: version.id } },
					body: { ...profile, machine_model_id: version.id === source.id ? 1 : 2 }
				}
			)
		);
	}

	const dialog = page.getByRole('dialog');
	const profilesOption = dialog.getByRole('checkbox', { name: 'Copier les profils' });
	const fileOption = dialog.getByRole('checkbox', { name: 'Reprendre le fichier 3MF' });

	for (const [copyProfiles, copyFile] of [
		[false, false],
		[true, false],
		[false, true],
		[true, true]
	]) {
		await page.goto(LIST);
		await rows(page)
			.filter({ has: page.getByRole('link', { name: reference, exact: true }) })
			.getByRole('button', { name: 'Dupliquer' })
			.click();

		await expect(dialog.locator('#piece-reference')).toHaveValue(`${reference} (copie)`);
		await expect(dialog.locator('#piece-description')).toHaveValue(description);
		await expect(profilesOption).not.toBeChecked();
		await expect(fileOption).not.toBeChecked();

		const copyReference = `${reference}-${Number(copyProfiles)}${Number(copyFile)}`;
		await dialog.locator('#piece-reference').fill(copyReference);
		if (copyProfiles) await profilesOption.click();
		if (copyFile) await fileOption.click();
		await dialog.getByRole('button', { name: 'Créer' }).click();

		await expect(page).toHaveURL(/\/components\/pieces\/\d+$/);
		const copy = (await pieces(api)).find((candidate) => candidate.reference === copyReference)!;
		expect(await pieceVersions(api, copy.id)).toEqual([
			{
				id: copy.current_version.id,
				printed_piece_id: copy.id,
				number: 1,
				description,
				file_id: copyFile ? source.file_id : null
			}
		]);
		expect(await profiles(api, copy.id, copy.current_version.id)).toMatchObject(
			copyProfiles ? [profile] : []
		);
		if (copyFile) {
			await expect(page.getByText('socle-v2.3mf')).toBeVisible();
		} else {
			await expect(page.getByText('Aucun modèle 3D')).toBeVisible();
		}
	}
});

test('duplicates a piece without offering to copy a missing 3MF file', async ({ page, api }) => {
	const reference = 'ORBIT-TIGE';
	await addPieces(api, [{ reference }]);
	const dialog = page.getByRole('dialog');

	await page.goto(LIST);
	await rows(page)
		.filter({ has: page.getByRole('link', { name: reference, exact: true }) })
		.getByRole('button', { name: 'Dupliquer' })
		.click();
	await expect(dialog.getByRole('checkbox', { name: 'Copier les profils' })).toBeVisible();
	await expect(dialog.getByRole('checkbox', { name: 'Reprendre le fichier 3MF' })).toBeHidden();
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/components\/pieces\/\d+$/);
	const copy = (await pieces(api)).find(
		(candidate) => candidate.reference === `${reference} (copie)`
	)!;
	expect(copy.current_version.file_id).toBeNull();
	await expect(page.getByText('Aucun modèle 3D')).toBeVisible();
});

test('copies a version, then deletes versions down to the piece, a replacement becoming current', async ({
	page,
	api
}) => {
	await addPieces(api, [
		{
			reference: 'ORBIT-SOCLE-M',
			description: "À imprimer à l'envers.",
			files: [
				{ name: 'socle-v1.3mf', content: 'v1' },
				{ name: 'socle-v2.3mf', content: 'v2' }
			]
		}
	]);

	const picker = page.getByRole('combobox', { name: 'Version', exact: true });

	await page.goto('/components/pieces/1');
	await expect(page.getByText('socle-v2.3mf')).toBeVisible();

	await picker.click();
	await page.getByRole('option', { name: 'v1', exact: true }).click();
	await expect(page.getByText('socle-v1.3mf')).toBeVisible();
	await addVersion(page, { details: true, profiles: true });
	await expect(picker).toHaveText('v3');
	await expect(page.getByText('socle-v1.3mf')).toBeVisible();
	await expect(page.locator('#piece-description')).toHaveValue("À imprimer à l'envers.");

	const [first, second, third] = await pieceVersions(api, 1);
	expect(third.file_id).toBe(first.file_id);

	await importAndPick(
		page,
		page.getByRole('button', { name: 'Remplacer' }),
		file('socle-v3.3mf', 'v3')
	);
	await expect(page.getByText('socle-v3.3mf')).toBeVisible();
	const corrected = (await current(api)).file_id!;

	expect(corrected).not.toBe(first.file_id);
	expect(await fileText(api, first.file_id!)).toBe('v1');

	await deleteVersion(page, 'v1', 'v2');
	await expect(picker).toHaveText('v1');
	await expect(page.getByRole('alertdialog')).toBeHidden();
	expect((await pieceVersions(api, 1)).map((version) => version.number)).toEqual([1, 2]);

	await deleteVersion(page, 'v2', 'v2');
	await expect(picker).toHaveText('v2');
	await expect(page.getByRole('alertdialog')).toBeHidden();
	await picker.click();
	await expect(page.getByRole('option', { name: 'v3' })).toBeDisabled();
	await expect(page.getByRole('option', { name: 'v1' })).toBeDisabled();
	await page.keyboard.press('Escape');

	await page.getByRole('button', { name: 'Supprimer la version' }).click();
	const lastConfirmation = page.getByRole('alertdialog');

	await expect(lastConfirmation.getByRole('link', { name: 'ORBIT-SOCLE-M' })).toHaveAttribute(
		'href',
		'/components/pieces/1'
	);
	await expect(lastConfirmation.getByRole('combobox')).toHaveCount(0);
	await lastConfirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(page).toHaveURL(/\/components$/);
	await expect(rows(page)).toContainText(["Aucune pièce pour l'instant"]);
	expect(await fileText(api, first.file_id!)).toBe('v1');
	expect(await fileText(api, second.file_id!)).toBe('v2');
	expect(await fileText(api, corrected)).toBe('v3');
});

test('refuses to delete a version whose recipe lines the replacement already has, naming the piece', async ({
	page,
	api
}) => {
	const environment = created(
		await api.POST('/api/environments', {
			body: { name: 'Atelier', electricity_price: '0.2', usage: '0.5', labour_rate: '20' }
		})
	);
	const size = created(
		await api.POST('/api/referentials', { body: { name: 'Taille', shape: 'code' } })
	);
	const medium = created(
		await api.POST('/api/referentials/{referential_id}/entries', {
			params: { path: { referential_id: size.id } },
			body: { name: 'M' }
		})
	);
	await addPieces(api, [{ reference: 'ORBIT-SOCLE-M' }]);
	const filament = created(
		await api.POST('/api/filaments', {
			body: { brand: 'Filix', kind: { name: 'PLA' }, colour: 'Sable', shade: '#d8c3a5' }
		})
	);
	const product = created(
		await api.POST('/api/products', {
			body: { category: { name: 'Lampe' }, collection: { name: 'Orbit' } }
		})
	);
	const productVersion = created(
		await api.POST('/api/products/{product_id}/versions', {
			params: { path: { product_id: product.id } },
			body: {
				reseller_divider: '2.2',
				labour_time: '1800',
				environment_id: environment.id
			}
		})
	);
	const option = created(
		await api.POST('/api/products/{product_id}/versions/{product_version_id}/options', {
			params: { path: { product_id: product.id, product_version_id: productVersion.id } },
			body: { referential_id: size.id, value_ids: [medium.id] }
		})
	);
	const variant = created(
		await api.POST('/api/products/{product_id}/versions/{product_version_id}/variants', {
			params: { path: { product_id: product.id, product_version_id: productVersion.id } },
			body: { values: [{ option_id: option.id, value_id: medium.id }] }
		})
	);

	await page.goto('/components/pieces/1');
	await addVersion(page);
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v2');

	const recipePath = {
		params: {
			path: {
				product_id: product.id,
				product_version_id: productVersion.id,
				product_variant_id: variant.id
			}
		}
	};

	created(
		await api.POST(
			'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/recipe-lines',
			{
				...recipePath,
				body: {
					kind: 'printed_piece',
					printed_piece_id: 1,
					printed_piece_version_id: 1,
					filament_id: filament.id,
					count: 1
				}
			}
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
					filament_id: filament.id,
					count: 1
				}
			}
		)
	);
	await page.reload();
	await deleteVersion(page, 'v1', 'v1');

	const confirmation = page.getByRole('alertdialog');
	const line = confirmation.getByRole('row').filter({ hasText: 'ORBIT-SOCLE-M' });

	await expect(confirmation).toContainText(
		'Les éléments en rouge existent déjà chez le remplaçant'
	);
	await expect(line.getByRole('link')).toHaveClass(/text-destructive/);
	expect(await pieceVersions(api, 1)).toHaveLength(2);
});

test('keeps a description typed while a file uploads, then saves it', async ({ page, api }) => {
	await addPieces(api, [{ reference: 'ORBIT-ABAT-JOUR' }]);
	let release = () => {};
	const held = new Promise<void>((resolve) => (release = resolve));

	await page.goto('/components/pieces/1');
	// Holds the request giving the version its file until the description is typed.
	await page.route('**/api/printed-pieces/1/versions/1', async (route) => {
		if ((route.request().postDataJSON() as { file_id?: number }).file_id) await held;
		await route.fallback();
	});

	await importAndPick(
		page,
		page.getByRole('button', { name: 'Ajouter un modèle' }),
		file('abat-jour.3mf', 'v1')
	);
	await page.locator('#piece-description').fill('Abat-jour translucide.');
	release();
	await expect(page.getByText('abat-jour.3mf')).toBeVisible();
	await expect(page.locator('#piece-description')).toHaveValue('Abat-jour translucide.');

	await page.locator('#piece-description').press('Tab');
	await expect.poll(async () => (await current(api)).description).toBe('Abat-jour translucide.');
});

test('keeps a profile typed while a file uploads, then saves it', async ({ page, api }) => {
	await seedProfiled(api, [{ reference: 'TEST-SOCLE-M' }]);
	const saved = savedProfiles(page);
	let release = () => {};
	const held = new Promise<void>((resolve) => (release = resolve));

	await page.goto('/components/pieces/1');
	await addProfile(page, { model: 'Prinvix P100', time: '84', grams: '70', stars: 5 });
	await expect.poll(async () => (await profiles(api, 1, 1)).length).toBe(1);
	// Holds the request giving the version its file until the profile is typed.
	await page.route('**/api/printed-pieces/1/versions/1', async (route) => {
		if ((route.request().postDataJSON() as { file_id?: number }).file_id) await held;
		await route.fallback();
	});

	await importAndPick(
		page,
		page.getByRole('button', { name: 'Ajouter un modèle' }),
		file('socle.3mf', 'v1')
	);
	await page.locator('#profile-0-grams').fill('75');
	release();
	await expect(page.getByText('socle.3mf')).toBeVisible();
	await expect(page.locator('#profile-0-grams')).toHaveValue('75');

	await page.locator('#profile-0-grams').press('Tab');
	await expect.poll(() => saved.at(-1)).toEqual({ filament_mass: '75' });
});

test('adds, edits and removes the profiles of a version, and copies them with it', async ({
	page,
	api
}) => {
	await seedProfiled(api, [
		{
			reference: 'TEST-SOCLE-M',
			description: 'Base lestée de la lampe Orbit.',
			files: [{ name: 'socle-v1.3mf', content: 'v1' }]
		}
	]);
	const saved = savedProfiles(page);

	await page.goto('/components/pieces/1');
	await addProfile(page, { model: 'Prinvix P100', time: '84', grams: '70', stars: 5 });
	await expect.poll(async () => (await profiles(api, 1, 1)).length).toBe(1);
	expect((await profiles(api, 1, 1))[0]).toMatchObject({
		printed_piece_version_id: 1,
		machine_model_id: 1,
		nozzle_diameter: '400',
		printing_time: '5040',
		filament_mass: '70',
		pieces_per_plate: 1,
		quality: 5
	});

	await addProfile(page, { model: 'Kubrix K20', nozzle: '0.6', time: '62', grams: '74', stars: 4 });
	await expect.poll(async () => (await profiles(api, 1, 1)).length).toBe(2);
	expect((await profiles(api, 1, 1))[1]).toMatchObject({
		nozzle_diameter: '600',
		printing_time: '3720'
	});

	const first = profileRows(page).first();
	const secondStar = first.getByLabel('Qualité 2 sur 5');
	await secondStar.hover();
	await expect(first.locator('svg.fill-warning')).toHaveCount(2);
	await page.locator('#piece-reference').hover();
	await expect(first.locator('svg.fill-warning')).toHaveCount(5);
	expect((await profiles(api, 1, 1))[0].quality).toBe(5);

	const search = page.locator('#profiles').getByRole('searchbox');
	await search.fill('Kubrix');
	await expect(profileRows(page)).toHaveCount(1);

	await page.locator('#profile-1-grams').fill('75');
	await page.locator('#profile-1-grams').press('Tab');
	await expect.poll(() => saved.at(-1)).toEqual({ filament_mass: '75' });
	await search.clear();

	await addVersion(page, { details: true, profiles: true });
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v2');
	await expect(page.locator('#profile-0-time')).toHaveValue('84');
	await expect(page.locator('#profile-1-grams')).toHaveValue('75');
	await expect(page.locator('#piece-description')).toHaveValue('Base lestée de la lampe Orbit.');
	await expect(page.getByText('socle-v1.3mf')).toBeVisible();

	await profileRows(page).nth(1).getByRole('button', { name: 'Retirer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('Supprimer le profil Kubrix K20 0,6 mm ?');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(profileRows(page)).toHaveCount(1);
	expect(await profiles(api, 1, 1)).toHaveLength(2);
	expect(await profiles(api, 1, 2)).toHaveLength(1);

	await addVersion(page, { profiles: true });
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v3');
	await expect(page.locator('#profile-0-time')).toHaveValue('84');
	await expect(page.locator('#piece-description')).toHaveValue('');
	await expect(page.getByText('Aucun modèle 3D')).toBeVisible();
	await expect(page.getByText('socle-v1.3mf')).toHaveCount(0);
	expect(await current(api)).toMatchObject({ description: null, file_id: null });
	expect(await profiles(api, 1, 3)).toHaveLength(1);

	await addVersion(page);
	await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v4');
	await expect(
		page
			.locator('#profiles')
			.getByText('Aucun profil : aucune machine ne sait encore imprimer cette pièce')
	).toBeVisible();
});

test('lists the profiles of each piece and adds the first one from its warning', async ({
	page,
	api
}) => {
	await seedProfiled(api, [{ reference: 'TEST-SOCLE-M' }, { reference: 'TEST-TIGE' }]);
	const profile = { nozzle_diameter: '400', pieces_per_plate: 1 };

	created(
		await api.POST(
			'/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}/profiles',
			{
				params: { path: { printed_piece_id: 1, printed_piece_version_id: 1 } },
				body: {
					...profile,
					machine_model_id: 1,
					printing_time: '5040',
					filament_mass: '70',
					quality: 5
				}
			}
		)
	);
	created(
		await api.POST(
			'/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}/profiles',
			{
				params: { path: { printed_piece_id: 1, printed_piece_version_id: 1 } },
				body: {
					...profile,
					machine_model_id: 2,
					printing_time: '3720',
					filament_mass: '74',
					quality: 4
				}
			}
		)
	);

	await page.goto(LIST);
	await expect(rows(page).first().getByRole('cell')).toContainText(['v1', '2', '1 h 24', '70 g']);
	await expect(rows(page).last().getByRole('cell')).toContainText(['v1', '0', '—', '—']);

	await rows(page).last().getByRole('button', { name: "Aucun profil d'impression" }).click();

	const dialog = page.getByRole('dialog');

	await expect(dialog.getByRole('button', { name: 'Créer' })).toBeDisabled();
	await dialog.locator('#profile-model').click();
	await page.getByRole('option', { name: 'Prinvix P100' }).click();
	await dialog.locator('#profile-time').fill('45');
	await dialog.locator('#profile-grams').fill('12');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(dialog).toBeHidden();
	await expect(rows(page).last().getByRole('cell')).toContainText(['v1', '1', '45 min', '12 g']);
	expect((await profiles(api, 2, 2))[0]).toMatchObject({
		printed_piece_version_id: 2,
		machine_model_id: 1,
		nozzle_diameter: '400',
		printing_time: '2700',
		filament_mass: '12',
		quality: 3
	});
});

test('saves the reference and the version description when left, and shows a refusal', async ({
	page,
	api
}) => {
	await addPieces(api, [{ reference: 'ORBIT-SOCLE-M' }, { reference: 'ORBIT-SOCLE-L' }]);

	await page.goto('/components/pieces/1');

	const reference = page.locator('#piece-reference');

	await reference.fill('ORBIT-SOCLE-S');
	await reference.press('Tab');
	await expect.poll(async () => (await piece(api, 1)).reference).toBe('ORBIT-SOCLE-S');
	await expect(page.getByRole('heading', { name: 'ORBIT-SOCLE-S' })).toBeVisible();

	await page.locator('#piece-description').fill("À imprimer à l'envers.");
	await page.locator('#piece-description').press('Tab');
	await expect.poll(async () => (await current(api)).description).toBe("À imprimer à l'envers.");

	await reference.fill('ORBIT-SOCLE-L');
	await reference.press('Tab');
	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	expect((await piece(api, 1)).reference).toBe('ORBIT-SOCLE-S');

	await reference.fill('');
	await reference.press('Tab');
	await expect(
		page.getByText('Une valeur est manquante ou invalide ; corrigez-la puis réessayez.')
	).toBeVisible();
	expect((await piece(api, 1)).reference).toBe('ORBIT-SOCLE-S');
});

test('deletes a piece and its versions but keeps their files downloadable', async ({
	page,
	api
}) => {
	await addPieces(api, [
		{
			reference: 'ORBIT-SOCLE-M',
			files: [
				{ name: 'socle-v1.3mf', content: 'v1' },
				{ name: 'socle-v2.3mf', content: 'v2' }
			]
		}
	]);
	const fileIds = (await pieceVersions(api, 1)).map((version) => version.file_id!);

	await page.goto(LIST);
	await fakePieceDeletionImpact(page, 1, [
		{
			effect: 'deleted',
			id: 1,
			kind: 'printed_piece_version',
			label: 'v1',
			parents: [{ id: 1, kind: 'printed_piece' }],
			takes: [
				{
					id: 1,
					kind: 'print_profile',
					label: 'Kubo K20 · 0,4 mm',
					parents: [
						{ id: 1, kind: 'printed_piece' },
						{ id: 1, kind: 'printed_piece_version' }
					]
				}
			]
		}
	]);
	await rows(page).first().getByRole('button', { name: 'Supprimer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('Supprimer ORBIT-SOCLE-M ?');
	await expect(confirmation.getByRole('link', { name: 'v1' })).toHaveAttribute(
		'href',
		'/components/pieces/1?version=1'
	);
	await expect(confirmation.getByRole('combobox')).toHaveCount(0);
	await confirmation.getByRole('button', { name: 'Voir ce que v1 emporte' }).click();
	await expect(confirmation.getByRole('link', { name: 'Kubo K20 · 0,4 mm' })).toHaveAttribute(
		'href',
		'/components/pieces/1?version=1'
	);

	// Opening v1 from the dialog shows v1 in a new tab even while v2 is current.
	const [opened] = await Promise.all([
		page.context().waitForEvent('page'),
		confirmation.getByRole('link', { name: 'v1' }).click()
	]);

	await expect(opened.getByRole('combobox', { name: 'Version', exact: true })).toHaveText('v1');
	await expect(opened.getByText('socle-v1.3mf')).toBeVisible();
	await opened.close();

	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(rows(page)).toContainText(["Aucune pièce pour l'instant"]);
	expect(await pieces(api)).toHaveLength(0);
	expect(await Promise.all(fileIds.map((id) => fileText(api, id)))).toEqual(['v1', 'v2']);
});

test('opening a linked piece version makes it current so deleting it promotes the chosen replacement', async ({
	page,
	api
}) => {
	await addPieces(api, [
		{
			reference: 'ORBIT-SOCLE-M',
			files: [
				{ name: 'socle-v1.3mf', content: 'v1' },
				{ name: 'socle-v2.3mf', content: 'v2' },
				{ name: 'socle-v3.3mf', content: 'v3' }
			]
		}
	]);

	await page.goto('/components/pieces/1?version=1');
	const picker = page.getByRole('combobox', { name: 'Version', exact: true });

	await expect(picker).toHaveText('v1');
	await expect(page.getByText('socle-v1.3mf')).toBeVisible();

	await deleteVersion(page, 'v2', 'v3');
	await expect(picker).toHaveText('v2');
	await expect(page.getByRole('alertdialog')).toBeHidden();
	expect((await current(api)).number).toBe(2);
	expect((await pieceVersions(api, 1)).map((version) => version.number)).toEqual([2, 3]);
});
