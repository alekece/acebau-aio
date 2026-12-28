import type { Page } from '@playwright/test';

import type { components } from '../src/lib/api/schema.js';
import { created, upload, type Client } from './seed.js';
import { expect, test } from './services.js';
import { servicesStack } from './services-setup.js';
import { inDatabase } from './stack.js';

function rows(page: Page) {
	return page
		.getByRole('table')
		.getByRole('row')
		.filter({ hasNot: page.getByRole('columnheader') });
}

test('opens the file library from the sidebar and imports a file', async ({ page }) => {
	await page.goto('/products');
	await page.getByRole('link', { name: 'Fichiers', exact: true }).click();

	await expect(page).toHaveURL(/\/files$/);
	const empty = page.getByText('Aucun fichier trouvé').locator('..');
	await expect(empty).toBeVisible();
	await expect(empty).toHaveCSS('border-top-style', 'solid');
	await expect(empty).toHaveCSS('border-top-width', '1px');
	await expect(page.getByText(/au total$/)).toHaveCount(0);

	const chooserPromise = page.waitForEvent('filechooser');
	await page.getByRole('button', { name: 'Importer un fichier' }).click();
	const chooser = await chooserPromise;
	await chooser.setFiles({
		name: 'socle.3mf',
		mimeType: 'application/octet-stream',
		buffer: Buffer.from('a'.repeat(2_000))
	});

	await expect(page.getByText('socle.3mf importé.')).toBeVisible();
	await expect(rows(page)).toHaveCount(1);
	await expect(rows(page).first()).toContainText('socle.3mf');
	await expect(rows(page).first()).toContainText('Modèle 3D');
	await expect(rows(page).first()).toContainText(/2\sko/);
	await expect(page.getByText(/2\sko au total/)).toBeVisible();
});

async function filterUsage(page: Page, label: string) {
	await page.getByRole('combobox', { name: 'Utilisation' }).click();
	await page.getByRole('option', { name: label, exact: true }).click();
}

test('filters by name, type, unused and duplicates, and sums all uploads', async ({
	page,
	api
}) => {
	const model = await upload(api, 'socle.3mf', 'same-content-bytes');
	await upload(api, 'socle-copie.3mf', 'same-content-bytes');
	await upload(api, 'photo.png', 'png-bytes');
	await upload(api, 'notice.pdf', 'pdf-bytes');

	created(
		await api.POST('/api/printed-pieces', {
			body: { reference: 'ORBIT-SOCLE', file_id: model }
		})
	);

	await page.goto('/files');
	await expect(rows(page)).toHaveCount(4);
	await page.getByRole('button', { name: 'Filtres' }).click();

	await filterUsage(page, 'Utilisés');
	await expect(rows(page)).toHaveCount(1);
	await expect(rows(page).first()).toContainText('socle.3mf');
	await filterUsage(page, 'Non utilisés');
	await expect(rows(page)).toHaveCount(3);
	await expect(page.getByText('3 fichiers', { exact: true })).toBeVisible();

	await filterUsage(page, 'Doublons non utilisés');
	await expect(rows(page)).toHaveCount(1);
	await expect(rows(page).first()).toContainText('socle-copie.3mf');

	await filterUsage(page, 'Doublons');
	await expect(rows(page)).toHaveCount(2);
	await expect(rows(page).first()).toContainText('socle-copie.3mf');
	await expect(rows(page).nth(1)).toContainText('socle.3mf');

	await filterUsage(page, 'Tous les fichiers');
	await page.getByRole('combobox', { name: 'Type de fichier' }).click();
	await page.getByRole('option', { name: 'Image' }).click();
	await expect(rows(page)).toHaveCount(1);
	await expect(rows(page).first()).toContainText('photo.png');

	await page.getByRole('combobox', { name: 'Type de fichier' }).click();
	await page.getByRole('option', { name: 'Tous les types' }).click();
	await page.keyboard.press('Escape');
	await page.getByPlaceholder('Rechercher…').fill('notice');
	await expect(rows(page)).toHaveCount(1);
	await expect(rows(page).first()).toContainText('notice.pdf');

	await page.getByPlaceholder('Rechercher…').fill('sans-résultat');
	await expect(page.getByText('Aucun fichier trouvé')).toBeVisible();
	await expect(page.getByText(/au total$/)).toBeVisible();
});

const desktop = { width: 1440, height: 900 };
const narrow = { width: 390, height: 844 };
const category =
	'Luminaires suspendus, appliques murales et lampes de lecture pour ateliers partagés';
const ordinary = 'preuve-atelier.jpg';
const protectedNames = ['preuve-finance-original.jpg', 'preuve-finance-revision.jpg'];
const protection = 'Ce fichier est conservé avec le document financier.';

async function seedProtectedFiles(api: Client, workerIndex: number) {
	await upload(api, ordinary, 'a'.repeat(1_000));
	await upload(api, 'preuve-notice.pdf', 'b'.repeat(1_000));
	await upload(api, 'autre-photo.jpg', 'c'.repeat(1_000));
	await upload(api, 'archive.pdf', 'f'.repeat(1_000));
	await upload(api, 'z-guide.pdf', 'g'.repeat(1_000));
	const original = await upload(api, protectedNames[0], 'd'.repeat(1_000));
	const revision = await upload(api, protectedNames[1], 'e'.repeat(1_000));

	// The Finance upload route is not available yet. Seed both versions in the worker's own database.
	inDatabase(servicesStack, 'psql', [
		`--dbname=acebau_test_${workerIndex}`,
		'--set=ON_ERROR_STOP=1',
		`--command=UPDATE files SET protected = true WHERE id IN (${original}, ${revision});
			INSERT INTO financial_documents (file_id, purpose, record_id)
			VALUES (${original}, 'filing_receipt', 1), (${revision}, 'filing_receipt', 1);`
	]);
}

async function seedProduct(api: Client) {
	const environment = created(
		await api.POST('/api/environments', {
			body: { name: 'Atelier', electricity_price: '0.2', usage: '0.5', labour_rate: '20' }
		})
	);
	const product = created(
		await api.POST('/api/products', {
			body: { category: { name: category }, collection: { name: 'Orbit' } }
		})
	);
	const version = created(
		await api.POST('/api/products/{product_id}/versions', {
			params: { path: { product_id: product.id } },
			body: { labour_time: '1800', environment_id: environment.id }
		})
	);
	const variant = created(
		await api.POST('/api/products/{product_id}/versions/{product_version_id}/variants', {
			params: { path: { product_id: product.id, product_version_id: version.id } },
			body: { values: [] }
		})
	);

	return { product, version, variant };
}

function controlsFor(page: Page) {
	const filters = page.getByRole('button', { name: 'Filtres' });
	const filterPanel = page.getByRole('dialog', { name: 'Filtres' });
	const label = 'Afficher aussi les fichiers protégés';
	const checkbox = page.getByRole('checkbox', { name: label });
	const tooltip = page.locator('[data-slot=tooltip-content]:not([data-state=closed])', {
		hasText: protection
	});
	return { filters, filterPanel, label, checkbox, tooltip };
}

for (const viewport of [desktop, narrow]) {
	test(`shows protected files and their lock at ${viewport.width}px`, async ({
		page,
		api
	}, testInfo) => {
		await seedProtectedFiles(api, testInfo.workerIndex);
		const { filters, filterPanel, label, checkbox, tooltip } = controlsFor(page);
		async function capture(name: string) {
			if (testInfo.project.use.screenshot === 'on') {
				await page.screenshot({
					path: testInfo.outputPath(name + '-' + page.viewportSize()!.width + '.png'),
					animations: 'disabled'
				});
			}
		}
		await page.setViewportSize(viewport);
		if (viewport === desktop) {
			await page.goto('/products');
			const footerLinks = page.locator('[data-sidebar="footer"]').getByRole('link');
			await expect(footerLinks).toHaveText(['Fichiers', 'Paramètres']);
			// The long category is present on the products screen.
			await footerLinks.first().click();
		} else {
			await page.goto('/files');
		}
		await expect(rows(page)).toHaveCount(7);
		await expect(page.getByText(/7\sko au total/)).toBeVisible();
		await expect(filters).toHaveAccessibleName('Filtres');
		await filters.click();
		await expect(checkbox).toBeChecked();
		await expect(filterPanel).toBeInViewport({ ratio: 1 });
		await expect(
			filterPanel.getByText(label, { exact: true }).evaluate((element) => {
				const range = document.createRange();
				range.selectNodeContents(element);
				return range.getClientRects().length;
			})
		).resolves.toBe(1);
		await capture('files-filter');

		await checkbox.press('Space');
		await expect(checkbox).not.toBeChecked();
		await expect(filters).toHaveAccessibleName('Filtres 1');
		await expect(rows(page)).toHaveCount(5);
		await page.getByRole('button', { name: 'Réinitialiser' }).click();
		await expect(checkbox).toBeChecked();
		await expect(filters).toHaveAccessibleName('Filtres');
		await expect(rows(page)).toHaveCount(7);
		await page.keyboard.press('Escape');

		await page.getByPlaceholder('Rechercher…').fill('preuve');
		await filters.click();
		await page.getByRole('combobox', { name: 'Type de fichier' }).click();
		await page.getByRole('option', { name: 'Image', exact: true }).click();
		await checkbox.uncheck();
		await expect(rows(page)).toHaveCount(1);
		await expect(rows(page).first()).toContainText(ordinary);
		await checkbox.check();
		await expect(page.getByText('3 fichiers', { exact: true })).toBeVisible();
		await expect(rows(page)).toHaveCount(3);
		await page.keyboard.press('Escape');

		for (const name of protectedNames) {
			const row = rows(page).filter({ hasText: name });
			const lock = row.getByRole('img', { name: protection });
			await expect(row.getByRole('button', { name: protection })).toHaveCount(0);
			await expect(row.getByRole('button', { name: 'Supprimer' })).toHaveCount(0);
			const previous =
				viewport === desktop
					? row.getByRole('link', { name: 'Télécharger' })
					: row.getByRole('button', { name: 'Voir ' + name });
			await previous.focus();
			await page.keyboard.press('Tab');
			await expect(lock).toBeFocused();
			await expect(tooltip).toBeVisible();
			await expect(lock).toHaveAccessibleDescription(protection);
			if (name === protectedNames[0]) await capture('files-lock-focus');
			await lock.press('Enter');
			await lock.press('Space');
			await expect(page).toHaveURL(/\/files$/);
			await previous.focus();
			await expect(tooltip).toBeHidden();
			await page.getByRole('heading', { name: 'Bibliothèque de fichiers' }).hover();
			await lock.hover();
			await expect(tooltip).toBeVisible();
			await expect(lock).toHaveCSS('cursor', 'default');
			await expect(lock).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
			await expect(row).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)');
			if (name === protectedNames[0]) await capture('files-lock');
			await lock.click();
			await expect(page).toHaveURL(/\/files$/);
			await expect(rows(page)).toHaveCount(3);
		}

		if (viewport === narrow) {
			const row = rows(page).filter({ hasText: protectedNames[0] });
			await row.getByRole('button', { name: 'Actions' }).click();
			await expect(page.getByRole('menu')).toBeVisible();
			await expect(page.getByRole('menuitem', { name: 'Supprimer' })).toHaveCount(0);
			const download = page.waitForEvent('download');
			await page.getByRole('menuitem', { name: 'Télécharger' }).click();
			expect((await download).suggestedFilename()).toBe(protectedNames[0]);
		}
	});

	test(`keeps product category filters in view at ${viewport.width}px`, async ({
		page,
		api
	}, testInfo) => {
		await seedProduct(api);
		const { filters, filterPanel } = controlsFor(page);
		await page.setViewportSize(viewport);
		await page.goto('/products');
		await expect(page.getByRole('row').filter({ hasText: category })).toBeVisible();
		await filters.click();
		await expect(filterPanel).toBeInViewport({ ratio: 1 });
		await page.getByRole('combobox', { name: 'Catégorie', exact: true }).click();
		const option = page.getByRole('option', { name: category });
		await expect(option).toBeInViewport({ ratio: 1 });
		if (testInfo.project.use.screenshot === 'on') {
			await page.screenshot({
				path: testInfo.outputPath('products-category-filter-' + viewport.width + '.png'),
				animations: 'disabled'
			});
		}
		await option.click();
		await expect(filters).toHaveAccessibleName('Filtres 1');
	});
}

test('resets the page when hiding protected files', async ({ page, api }, testInfo) => {
	await seedProtectedFiles(api, testInfo.workerIndex);
	const { filters, checkbox } = controlsFor(page);
	await page.goto('/files');
	await page.getByRole('combobox', { name: 'Lignes par page' }).click();
	await page.getByRole('option', { name: '5 par page', exact: true }).click();
	await page.getByRole('button', { name: 'Page suivante' }).click();
	await expect(rows(page)).toHaveCount(2);
	await filters.click();
	await checkbox.uncheck();
	await expect(rows(page)).toHaveCount(5);
	await checkbox.check();
	await expect(rows(page)).toHaveCount(5);
	await checkbox.uncheck();
	await expect(rows(page)).toHaveCount(5);
});

test('keeps protected files out of both workshop pickers', async ({ page, api }, testInfo) => {
	await seedProtectedFiles(api, testInfo.workerIndex);
	const { product, version, variant } = await seedProduct(api);
	const { filters, checkbox } = controlsFor(page);
	await page.goto('/files');
	await filters.click();
	await expect(checkbox).toBeChecked();
	// Visit both pickers after using the library with protection included.
	await checkbox.check();
	await page.goto(`/products/${product.id}`);
	await page.getByRole('button', { name: 'Ajouter un fichier' }).click();
	const picker = page.getByRole('dialog', { name: 'Choisir un fichier' });
	const pickerRows = picker.locator('tbody tr');
	await picker.getByPlaceholder('Rechercher…').fill('preuve');
	await picker.getByRole('combobox', { name: 'Type de fichier' }).click();
	await page.getByRole('option', { name: 'Image', exact: true }).click();
	await expect(pickerRows).toHaveCount(1);
	await expect(pickerRows.first()).toContainText(ordinary);

	await page.goto(`/products/${product.id}/versions/${version.id}/variants/${variant.id}`);
	await page.getByRole('button', { name: 'Choisir une photo' }).click();
	await picker.getByPlaceholder('Rechercher…').fill('preuve');
	await expect(pickerRows).toHaveCount(1);
	await expect(pickerRows.first()).toContainText(ordinary);
});

test('restores protected files on returning to the library', async ({ page, api }, testInfo) => {
	await seedProtectedFiles(api, testInfo.workerIndex);
	const { filters, checkbox, tooltip } = controlsFor(page);
	await page.goto('/files');
	await filters.click();
	await checkbox.uncheck();
	await expect(rows(page)).toHaveCount(5);
	// Returning to the library restores the default filter and its protected rows.
	await page.goto('/files');
	await page.getByRole('combobox', { name: 'Lignes par page' }).click();
	await page.getByRole('option', { name: '10 par page', exact: true }).click();
	await filters.click();
	await expect(checkbox).toBeChecked();
	await checkbox.uncheck();
	await expect(rows(page)).toHaveCount(5);
	await checkbox.check();
	await expect(rows(page)).toHaveCount(7);
	await page.keyboard.press('Escape');
	const lock = rows(page)
		.filter({ hasText: protectedNames[0] })
		.getByRole('img', { name: protection });
	await rows(page)
		.filter({ hasText: protectedNames[0] })
		.getByRole('link', { name: 'Télécharger' })
		.focus();
	await page.keyboard.press('Tab');
	await expect(lock).toBeFocused();
	await expect(tooltip).toBeVisible();
	await expect(lock).toHaveAccessibleDescription(protection);
});

test('edits name and type on the file page and lists its uses', async ({ page, api }) => {
	const model = await upload(api, 'socle.3mf', 'model-bytes');
	const piece = created(
		await api.POST('/api/printed-pieces', {
			body: { reference: 'ORBIT-SOCLE', file_id: model }
		})
	);

	await page.goto('/files');
	await rows(page).first().getByRole('button', { name: 'Voir socle.3mf' }).click();

	await expect(page).toHaveURL(new RegExp(`/files/${model}$`));
	await expect(page.getByRole('heading', { name: 'socle.3mf' })).toBeVisible();
	await expect(rows(page)).toHaveCount(1);
	await expect(rows(page).first()).toContainText('ORBIT-SOCLE v1');
	await expect(rows(page).first()).toContainText('Modèle 3D de pièce');

	await page.locator('#file-name').fill('socle-v2.3mf');
	await page.locator('#file-name').press('Tab');
	await expect(page.getByRole('heading', { name: 'socle-v2.3mf' })).toBeVisible();

	await page.locator('#file-kind').click();
	const saved = page.waitForResponse(
		(response) =>
			response.request().method() === 'PATCH' && response.url().endsWith(`/api/files/${model}`)
	);
	await page.getByRole('option', { name: 'Fichier' }).click();
	expect((await saved).ok()).toBe(true);

	await page.reload();
	await expect(page.locator('#file-name')).toHaveValue('socle-v2.3mf');
	await expect(page.locator('#file-kind')).toContainText('Fichier');

	await rows(page).first().getByRole('link', { name: 'ORBIT-SOCLE v1' }).click();
	await expect(page).toHaveURL(new RegExp(`/components/pieces/${piece.id}$`));
});

test('can reselect the stored file type after a failed change', async ({ page, api }) => {
	const id = await upload(api, 'socle.3mf', 'model-bytes');

	await page.goto(`/files/${id}`);
	const type = page.getByRole('combobox', { name: 'Type' });
	await expect(type).toHaveText('Modèle 3D');
	await page.route(`**/api/files/${id}`, (route) =>
		route.request().method() === 'PATCH'
			? route.fulfill({ status: 503, json: { code: 'unavailable' } })
			: route.fallback()
	);

	await type.click();
	await page.getByRole('option', { name: 'Fichier', exact: true }).click();
	await expect(
		page.getByText("L'API ne peut pas répondre pour l'instant ; réessayez plus tard.")
	).toBeVisible();

	await type.click();
	await page.getByRole('option', { name: 'Modèle 3D' }).click();
	await expect(type).toHaveText('Modèle 3D');
});

test('saves the original file type when reselected during a pending change', async ({
	page,
	api
}) => {
	const id = await upload(api, 'socle.3mf', 'model-bytes');
	const endpoint = `/api/files/${id}`;
	let release = () => {};
	const held = new Promise<void>((resolve) => (release = resolve));

	await page.goto(`/files/${id}`);
	const type = page.getByRole('combobox', { name: 'Type', exact: true });
	await expect(type).toHaveText('Modèle 3D');
	await page.route(
		`**${endpoint}`,
		async (route) => {
			await held;
			await route.continue();
		},
		{ times: 1 }
	);
	const started = page.waitForRequest(
		(request) => request.method() === 'PATCH' && request.url().endsWith(endpoint)
	);

	await type.click();
	await page.getByRole('option', { name: 'Fichier', exact: true }).click();
	await started;
	await type.click();
	await page.getByRole('option', { name: 'Modèle 3D' }).click();
	release();

	await expect(page.getByLabel('Enregistré', { exact: true })).toBeVisible();
	await expect(type).toHaveText('Modèle 3D');
	const saved = created(
		await api.GET('/api/files/{file_id}', { params: { path: { file_id: id } } })
	);
	expect(saved.file_type).toBe('model');
});

test('confirms deletion with the file uses and detaches them', async ({ page, api }) => {
	const model = await upload(api, 'socle.3mf', 'shared-bytes');
	await upload(api, 'socle-copie.3mf', 'shared-bytes');
	const piece = created(
		await api.POST('/api/printed-pieces', {
			body: { reference: 'ORBIT-SOCLE', file_id: model }
		})
	);

	await page.goto('/files');

	const row = rows(page).filter({ hasText: 'socle.3mf' });
	await row.getByRole('button', { name: 'Supprimer' }).click();

	const confirmation = page.getByRole('alertdialog');
	await expect(confirmation).toContainText('socle.3mf');
	await expect(confirmation).toContainText('ORBIT-SOCLE v1');
	await expect(confirmation).toContainText('Modèle 3D de pièce');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(rows(page)).toHaveCount(1);
	await expect(rows(page).first()).toContainText('socle-copie.3mf');

	const updated = created(
		await api.GET('/api/printed-pieces/{printed_piece_id}', {
			params: { path: { printed_piece_id: piece.id } }
		})
	);
	expect(updated.current_version.file_id).toBeNull();
});

test('can reopen file deletion after a failed uses request', async ({ page, api }) => {
	const id = await upload(api, 'notice.pdf', 'pdf-bytes');

	await page.goto('/files');
	await page.route(
		`**/api/files/${id}/uses`,
		(route) => route.fulfill({ status: 503, json: { code: 'unavailable' } }),
		{ times: 1 }
	);
	const remove = rows(page).getByRole('button', { name: 'Supprimer' });
	const confirmation = page.getByRole('alertdialog');

	await remove.click();
	await expect(
		page.getByText("L'API ne peut pas répondre pour l'instant ; réessayez plus tard.")
	).toBeVisible();
	await expect(confirmation).toBeHidden();

	await remove.click();
	await expect(confirmation).toContainText('notice.pdf');
	await expect(confirmation).toContainText('Aucune utilisation');
	await expect(confirmation.getByRole('button', { name: 'Supprimer' })).toBeEnabled();
});

test('marks a file with missing content and disables editing on its page', async ({
	page,
	api
}) => {
	const id = await upload(api, 'broken.3mf', 'bytes');

	await page.route('**/api/files', async (route) => {
		if (route.request().method() !== 'GET') return route.fallback();
		const response = await route.fetch();
		const body = (await response.json()) as components['schemas']['LibraryEntry'][];
		body[0].missing_content = true;
		return route.fulfill({ response, json: body });
	});
	await page.route(`**/api/files/${id}`, async (route) => {
		if (route.request().method() !== 'GET') return route.fallback();
		const response = await route.fetch();
		const body = (await response.json()) as components['schemas']['FileDetail'];
		body.missing_content = true;
		return route.fulfill({ response, json: body });
	});

	await page.goto('/files');
	const row = rows(page).first();
	await expect(row).toContainText('—');
	await row.getByRole('button', { name: 'Contenu manquant' }).click();

	await expect(page).toHaveURL(new RegExp(`/files/${id}$`));
	await expect(page.getByText('Contenu manquant')).toBeVisible();
	await expect(page.locator('#file-name')).toBeDisabled();
	await expect(page.locator('#file-kind')).toBeDisabled();
});

test('picks an existing 3MF across pieces, detects duplicates and detaches on library deletion', async ({
	page,
	api
}) => {
	// Step 1: attach a 3MF file to a printed piece version, then delete the piece.
	const piece = created(await api.POST('/api/printed-pieces', { body: { reference: 'SOCLE-A' } }));

	await page.goto(`/components/pieces/${piece.id}`);
	await page.getByRole('button', { name: 'Ajouter un modèle' }).click();

	const picker = page.getByRole('dialog', { name: 'Choisir un fichier' });
	const chooser = page.waitForEvent('filechooser');

	await picker.getByRole('button', { name: 'Importer un fichier' }).click();
	await (
		await chooser
	).setFiles({
		name: 'socle.3mf',
		mimeType: 'application/octet-stream',
		buffer: Buffer.from('shared-3mf-bytes')
	});
	await expect(picker.getByRole('checkbox', { name: 'Sélectionner socle.3mf' })).toBeChecked();
	await picker.getByRole('button', { name: 'Sélectionner', exact: true }).click();
	await expect(picker).toBeHidden();
	await expect(page.getByText('socle.3mf')).toBeVisible();

	await api.DELETE('/api/printed-pieces/{printed_piece_id}', {
		params: { path: { printed_piece_id: piece.id } }
	});

	await page.goto('/files');
	await page.getByRole('button', { name: 'Filtres' }).click();
	await filterUsage(page, 'Non utilisés');
	await page.keyboard.press('Escape');
	await expect(rows(page)).toHaveCount(1);
	await expect(rows(page).first()).toContainText('socle.3mf');

	// Step 2: create another piece (without a 3MF field in the dialog) and pick the same file.
	await page.goto('/components?tab=pieces');
	await page.getByRole('button', { name: 'Nouvelle pièce' }).click();
	await expect(page.getByRole('dialog').locator('#piece-file')).toHaveCount(0);
	await page.getByRole('dialog').locator('#piece-reference').fill('SOCLE-B');
	await page.getByRole('dialog').getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/components\/pieces\/\d+$/);
	await page.getByRole('button', { name: 'Ajouter un modèle' }).click();
	await picker.getByRole('row', { name: /socle\.3mf/ }).click();
	await picker.getByRole('button', { name: 'Sélectionner', exact: true }).click();
	await expect(picker).toBeHidden();
	await expect(page.getByText('socle.3mf')).toBeVisible();

	await page.goto('/files');
	await expect(rows(page).first()).toContainText('1');

	// Step 3: upload that file a second time, verify duplicates filter, then delete the first.
	const secondUpload = page.waitForEvent('filechooser');

	await page.getByRole('button', { name: 'Importer un fichier' }).click();
	await (
		await secondUpload
	).setFiles({
		name: 'socle-copie.3mf',
		mimeType: 'application/octet-stream',
		buffer: Buffer.from('shared-3mf-bytes')
	});
	await page.getByRole('button', { name: 'Filtres' }).click();
	await filterUsage(page, 'Doublons');
	await page.keyboard.press('Escape');
	await expect(rows(page)).toHaveCount(2);

	const original = rows(page).filter({ hasText: /^.*socle\.3mf/ });

	await original.getByRole('button', { name: 'Supprimer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('SOCLE-B v1');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(confirmation).toBeHidden();

	await page.goto('/components/pieces/2');
	await expect(page.getByText('Aucun modèle 3D')).toBeVisible();
});

test('picker filters by format, search and type, pins imports first, and supports multi-select for product files', async ({
	page,
	api
}) => {
	await upload(api, 'alpha.3mf', '3mf');
	await upload(api, 'beta.step', 'step');
	await upload(api, 'gamma.png', 'png');
	await upload(api, 'delta.pdf', 'pdf');

	const env = created(
		await api.POST('/api/environments', {
			body: { name: 'Atelier', electricity_price: '0.2', usage: '0.5', labour_rate: '20' }
		})
	);
	const product = created(
		await api.POST('/api/products', {
			body: { category: { name: 'Lampe' }, collection: { name: 'Orbit' } }
		})
	);

	created(
		await api.POST('/api/products/{product_id}/versions', {
			params: { path: { product_id: product.id } },
			body: { labour_time: '1800', environment_id: env.id }
		})
	);

	await page.goto(`/products/${product.id}`);

	const modelSection = page
		.locator('section')
		.filter({ has: page.getByRole('heading', { name: 'Modèle 3D' }) });
	const filesSection = page
		.locator('section')
		.filter({ has: page.getByRole('heading', { name: 'Fichiers' }) });
	const picker = page.getByRole('dialog', { name: 'Choisir un fichier' });
	const pickerRows = picker.locator('tbody tr');

	// Model picker shows only compatible 3D models (3MF + STEP, not PNG/PDF) and is single-select.
	await modelSection.getByRole('button', { name: 'Ajouter un modèle' }).click();
	await expect(pickerRows).toHaveCount(2);
	await picker.getByPlaceholder('Rechercher…').fill('beta');
	await expect(pickerRows).toHaveCount(1);
	await expect(pickerRows.first()).toContainText('beta.step');
	await picker.getByPlaceholder('Rechercher…').fill('');

	// Importing a file puts it first in the table, checked, even when its name sorts last.
	const chooser = page.waitForEvent('filechooser');

	await picker.getByRole('button', { name: 'Importer un fichier' }).click();
	await (
		await chooser
	).setFiles({
		name: 'zzz-model.stl',
		mimeType: 'application/octet-stream',
		buffer: Buffer.from('stl')
	});
	await expect(pickerRows.first()).toContainText('zzz-model.stl');
	await expect(picker.getByRole('checkbox', { name: 'Sélectionner zzz-model.stl' })).toBeChecked();

	// A file that does not fit the field joins the library and says so, leaving the table unchanged.
	const misfit = page.waitForEvent('filechooser');

	await picker.getByRole('button', { name: 'Importer un fichier' }).click();
	await (
		await misfit
	).setFiles({ name: 'notice.pdf', mimeType: 'application/pdf', buffer: Buffer.from('pdf') });
	await expect(
		page.getByText('notice.pdf a été ajouté à la bibliothèque mais ne convient pas à ce champ.')
	).toBeVisible();
	await expect(pickerRows).toHaveCount(3);
	await picker.getByRole('button', { name: 'Sélectionner', exact: true }).click();
	await expect(modelSection).toContainText('zzz-model.stl');

	// Product files picker supports type filter and selecting several files at once.
	await filesSection.getByRole('button', { name: 'Ajouter un fichier' }).click();
	await expect(pickerRows).toHaveCount(6);
	await picker.getByRole('combobox', { name: 'Type de fichier' }).click();
	await page.getByRole('option', { name: 'Image' }).click();
	await expect(pickerRows).toHaveCount(1);
	await expect(pickerRows.first()).toContainText('gamma.png');
	await picker.getByRole('row', { name: /gamma\.png/ }).click();

	await picker.getByRole('combobox', { name: 'Type de fichier' }).click();
	await page.getByRole('option', { name: 'Tous les types' }).click();
	await picker.getByRole('row', { name: /delta\.pdf/ }).click();
	await picker.getByRole('button', { name: 'Sélectionner', exact: true }).click();

	await expect(filesSection).toContainText('gamma.png');
	await expect(filesSection).toContainText('delta.pdf');

	// Already-attached files are excluded when reopening the picker.
	await filesSection.getByRole('button', { name: 'Ajouter un fichier' }).click();
	await expect(pickerRows).toHaveCount(4);
	await expect(picker).not.toContainText('gamma.png');
	await expect(picker).not.toContainText('delta.pdf');
});

async function importPieceModel(page: Page, pieceId: number) {
	await page.goto(`/components/pieces/${pieceId}`);
	const add = page.getByRole('button', { name: 'Ajouter un modèle' });
	await add.click();
	const picker = page.getByRole('dialog', { name: 'Choisir un fichier' });
	await expect(picker.getByText('Aucun fichier trouvé')).toBeVisible();
	const chooser = page.waitForEvent('filechooser');
	await picker.getByRole('button', { name: 'Importer un fichier' }).click();
	await (
		await chooser
	).setFiles({
		name: 'socle.3mf',
		mimeType: 'application/octet-stream',
		buffer: Buffer.from('model')
	});
	return { add, picker };
}

test('reports a failed library refresh after import without selecting or declaring a misfit', async ({
	page,
	api
}) => {
	const piece = created(await api.POST('/api/printed-pieces', { body: { reference: 'SOCLE-A' } }));
	let lists = 0;
	await page.route(
		(url) => url.pathname === '/api/files' && url.searchParams.has('field'),
		(route) => {
			if (route.request().method() !== 'GET' || ++lists !== 2) return route.continue();
			return route.fulfill({ status: 503, json: { code: 'unavailable' } });
		}
	);

	const { picker } = await importPieceModel(page, piece.id);

	await expect(
		page.getByText("L'API ne peut pas répondre pour l'instant ; réessayez plus tard.")
	).toBeVisible();
	await expect(page.getByText(/socle\.3mf a été ajouté à la bibliothèque/)).toHaveCount(0);
	await expect(picker.getByRole('button', { name: 'Sélectionner', exact: true })).toBeDisabled();
});

for (const order of ['older first', 'newer first'] as const) {
	test(`ignores an import refresh after reopening the picker, ${order}`, async ({ page, api }) => {
		const piece = created(
			await api.POST('/api/printed-pieces', { body: { reference: 'SOCLE-A' } })
		);
		let lists = 0;
		const refresh = Promise.withResolvers<void>();
		const started = Promise.withResolvers<void>();
		const opening = Promise.withResolvers<void>();
		const reopened = Promise.withResolvers<void>();
		await page.addInitScript(() => {
			new MutationObserver(() => {
				if (document.body?.textContent?.includes('socle.3mf a été ajouté à la bibliothèque'))
					document.documentElement.dataset.misfit = 'true';
			}).observe(document, { childList: true, subtree: true, characterData: true });
		});
		await page.route(
			(url) => url.pathname === '/api/files' && url.searchParams.has('field'),
			async (route) => {
				if (route.request().method() !== 'GET') return route.continue();
				const list = ++lists;
				if (list === 3 && order === 'older first') {
					reopened.resolve();
					await opening.promise;
					return route.continue();
				}
				if (list !== 2) return route.continue();
				const response = await route.fetch();
				started.resolve();
				await refresh.promise;
				await route.fulfill({ response });
			}
		);

		const { add, picker } = await importPieceModel(page, piece.id);
		await started.promise;
		try {
			await picker.getByRole('button', { name: 'Annuler' }).click();
			await expect(picker).toBeHidden();
			await add.click();
			const imported = picker.getByRole('checkbox', { name: 'Sélectionner socle.3mf' });
			if (order === 'older first') await reopened.promise;
			else await expect(imported).toBeVisible();
			const response = page.waitForResponse(
				(response) =>
					response.url().includes('/api/files?field=') && response.request().method() === 'GET'
			);
			refresh.resolve();
			await (await response).finished();
			// Let the browser process the completed request and update the picker.
			await page.evaluate(
				() => new Promise<void>((resolve) => requestAnimationFrame(() => resolve()))
			);
			opening.resolve();
			await expect(imported).toBeVisible();
			await expect(imported).not.toBeChecked();
			await expect(
				picker.getByRole('button', { name: 'Sélectionner', exact: true })
			).toBeDisabled();
			await expect(page.locator('html')).not.toHaveAttribute('data-misfit');
		} finally {
			refresh.resolve();
			opening.resolve();
		}
	});
}

test('ignores an upload completed after reopening the picker', async ({ page, api }) => {
	const piece = created(await api.POST('/api/printed-pieces', { body: { reference: 'SOCLE-A' } }));
	const stored = Promise.withResolvers<void>();
	const upload = Promise.withResolvers<void>();
	await page.route(
		(url) => url.pathname === '/api/files',
		async (route) => {
			if (route.request().method() !== 'POST') return route.continue();
			const response = await route.fetch();
			stored.resolve();
			await upload.promise;
			await route.fulfill({ response });
		}
	);

	const { add, picker } = await importPieceModel(page, piece.id);
	await stored.promise;
	try {
		await picker.getByRole('button', { name: 'Annuler' }).click();
		await expect(picker).toBeHidden();
		await add.click();
		const imported = picker.getByRole('checkbox', { name: 'Sélectionner socle.3mf' });
		await expect(imported).toBeVisible();
		const response = page.waitForResponse(
			(response) => response.url().includes('/api/files?') && response.request().method() === 'POST'
		);
		upload.resolve();
		await (await response).finished();
		await page.evaluate(
			() => new Promise<void>((resolve) => requestAnimationFrame(() => resolve()))
		);
		await expect(imported).not.toBeChecked();
		await expect(picker.getByRole('button', { name: 'Sélectionner', exact: true })).toBeDisabled();
	} finally {
		upload.resolve();
	}
});

test('shows successful attachments when a later attachment fails', async ({ page, api }) => {
	await upload(api, 'alpha.png', 'png-bytes');
	const rejected = await upload(api, 'beta.pdf', 'pdf-bytes');
	const environment = created(
		await api.POST('/api/environments', {
			body: { name: 'Atelier', electricity_price: '0.2', usage: '0.5', labour_rate: '20' }
		})
	);
	const product = created(
		await api.POST('/api/products', {
			body: { category: { name: 'Lampe' }, collection: { name: 'Orbit' } }
		})
	);
	const version = created(
		await api.POST('/api/products/{product_id}/versions', {
			params: { path: { product_id: product.id } },
			body: { labour_time: '1800', environment_id: environment.id }
		})
	);

	await page.goto(`/products/${product.id}`);
	await page.route(`**/api/products/${product.id}/versions/${version.id}/files`, (route) => {
		const request = route.request();
		if (request.method() !== 'POST') return route.fallback();
		const body = request.postDataJSON() as components['schemas']['NewProductVersionFile'];
		return body.file_id === rejected
			? route.fulfill({ status: 503, json: { code: 'unavailable' } })
			: route.fallback();
	});

	const files = page
		.locator('section')
		.filter({ has: page.getByRole('heading', { name: 'Fichiers' }) });
	const add = files.getByRole('button', { name: 'Ajouter un fichier' });
	const picker = page.getByRole('dialog', { name: 'Choisir un fichier' });
	await add.click();
	await picker.getByRole('row', { name: /alpha\.png/ }).click();
	await picker.getByRole('row', { name: /beta\.pdf/ }).click();
	await picker.getByRole('button', { name: 'Sélectionner', exact: true }).click();

	await expect(files).toContainText('alpha.png');
	await expect(files).not.toContainText('beta.pdf');

	await add.click();
	await expect(picker.locator('tbody tr')).toHaveCount(1);
	await expect(picker).toContainText('beta.pdf');
	await expect(picker).not.toContainText('alpha.png');
});
