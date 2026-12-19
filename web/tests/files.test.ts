import type { Page } from '@playwright/test';

import type { components } from '../src/lib/api/schema.js';
import { created, upload } from './seed.js';
import { expect, test } from './services.js';

function rows(page: Page) {
	return page
		.getByRole('table')
		.getByRole('row')
		.filter({ hasNot: page.getByRole('columnheader') });
}

test('opens the file library from the sidebar and imports a file', async ({ page }) => {
	await page.goto('/products');
	await page.getByRole('link', { name: 'Bibliothèque de fichiers' }).click();

	await expect(page).toHaveURL(/\/files$/);
	await expect(page.getByText('Aucun fichier trouvé')).toBeVisible();
	await expect(page.getByText(/0\s*o au total/)).toBeVisible();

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
			body: { reference: 'ONDRA-SOCLE', file_id: model }
		})
	);

	await page.goto('/files');
	await expect(rows(page)).toHaveCount(4);

	await page.getByRole('button', { name: 'Non utilisés' }).click();
	await expect(rows(page)).toHaveCount(3);
	await expect(page.getByText('3 fichiers affichés')).toBeVisible();

	await page.getByRole('button', { name: 'Doublons' }).click();
	await expect(rows(page)).toHaveCount(1);
	await expect(rows(page).first()).toContainText('socle-copie.3mf');

	await page.getByRole('button', { name: 'Non utilisés' }).click();
	await expect(rows(page)).toHaveCount(2);
	await expect(rows(page).first()).toContainText('socle-copie.3mf');
	await expect(rows(page).nth(1)).toContainText('socle.3mf');

	await page.getByRole('button', { name: 'Doublons' }).click();
	await page.getByRole('combobox', { name: 'Type de fichier' }).click();
	await page.getByRole('option', { name: 'Image' }).click();
	await expect(rows(page)).toHaveCount(1);
	await expect(rows(page).first()).toContainText('photo.png');

	await page.getByRole('combobox', { name: 'Type de fichier' }).click();
	await page.getByRole('option', { name: 'Tous les types' }).click();
	await page.getByPlaceholder('Rechercher…').fill('notice');
	await expect(rows(page)).toHaveCount(1);
	await expect(rows(page).first()).toContainText('notice.pdf');
});

test('edits name and type on the file page and lists its uses', async ({ page, api }) => {
	const model = await upload(api, 'socle.3mf', 'model-bytes');
	const piece = created(
		await api.POST('/api/printed-pieces', {
			body: { reference: 'ONDRA-SOCLE', file_id: model }
		})
	);

	await page.goto('/files');
	await rows(page).first().getByRole('button', { name: 'Voir socle.3mf' }).click();

	await expect(page).toHaveURL(new RegExp(`/files/${model}$`));
	await expect(page.getByRole('heading', { name: 'socle.3mf' })).toBeVisible();
	await expect(rows(page)).toHaveCount(1);
	await expect(rows(page).first()).toContainText('ONDRA-SOCLE v1');
	await expect(rows(page).first()).toContainText('Modèle 3D de pièce');

	await page.locator('#file-name').fill('socle-v2.3mf');
	await page.locator('#file-name').press('Tab');
	await expect(page.getByRole('heading', { name: 'socle-v2.3mf' })).toBeVisible();

	await page.locator('#file-kind').click();
	await page.getByRole('option', { name: 'Fichier' }).click();

	await page.reload();
	await expect(page.locator('#file-name')).toHaveValue('socle-v2.3mf');
	await expect(page.locator('#file-kind')).toContainText('Fichier');

	await rows(page).first().getByRole('link', { name: 'ONDRA-SOCLE v1' }).click();
	await expect(page).toHaveURL(new RegExp(`/components/pieces/${piece.id}$`));
});

test('confirms deletion with the file uses and detaches them', async ({ page, api }) => {
	const model = await upload(api, 'socle.3mf', 'shared-bytes');
	await upload(api, 'socle-copie.3mf', 'shared-bytes');
	const piece = created(
		await api.POST('/api/printed-pieces', {
			body: { reference: 'ONDRA-SOCLE', file_id: model }
		})
	);

	await page.goto('/files');

	const row = rows(page).filter({ hasText: 'socle.3mf' });
	await row.getByRole('button', { name: 'Supprimer' }).click();

	const confirmation = page.getByRole('alertdialog');
	await expect(confirmation).toContainText('socle.3mf');
	await expect(confirmation).toContainText('ONDRA-SOCLE v1');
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
