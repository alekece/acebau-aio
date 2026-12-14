import { readFileSync } from 'node:fs';

import type { Locator, Page } from '@playwright/test';

import { expect, test } from './coverage.js';
import { FakeApi } from './fake-api.js';

/** Opens the page of a piece whose only version holds the sample 3MF model. */
async function openPiece(page: Page) {
	const content = readFileSync('static/samples/sample.3mf');
	const api = new FakeApi(
		[],
		[],
		[],
		[],
		{},
		[],
		[{ reference: 'ONDRA-SOCLE-L', files: [{ name: 'socle-l.3mf', content }] }]
	);

	await api.install(page);
	await page.goto('/components/pieces/1');
}

async function openPreview(page: Page) {
	await page.getByRole('button', { name: 'Voir en 3D' }).click();
	const dialog = page.getByRole('dialog');
	const viewer = dialog.locator('[data-status]');
	return { dialog, viewer };
}

/** Whether the viewer's canvas draws with WebGL and has shown the model. */
async function expectRendered(viewer: Locator) {
	await expect(viewer).toHaveAttribute('data-status', 'ready');
	const webgl = await viewer
		.locator('canvas')
		.evaluate((canvas: HTMLCanvasElement) => canvas.getContext('webgl2') !== null);
	expect(webgl).toBe(true);
}

test('previews a 3MF model in 3D, moves it with the pointer and closes back to the page', async ({
	page
}) => {
	await openPiece(page);
	const { dialog, viewer } = await openPreview(page);

	await expect(dialog.getByRole('img', { name: 'ONDRA-SOCLE-L · v1' })).toBeVisible();
	await expectRendered(viewer);

	const canvas = viewer.locator('canvas');
	const before = await canvas.screenshot();
	const box = (await canvas.boundingBox())!;
	await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
	await page.mouse.down();
	await page.mouse.move(box.x + box.width / 2 + 120, box.y + box.height / 2 + 40, { steps: 5 });
	await page.mouse.up();
	expect((await canvas.screenshot()).equals(before)).toBe(false);

	await page.keyboard.press('Escape');
	await expect(dialog).toBeHidden();
	await expect(page.getByRole('button', { name: 'Voir en 3D' })).toBeVisible();
});

test('previews an STL model, and says a STEP model has no preview', async ({ page }) => {
	const api = new FakeApi(
		[],
		[],
		[],
		[],
		{},
		[],
		[],
		[],
		[{ category: 'Lampe', collection: 'Ondra', prices: ['120'] }]
	);

	await api.install(page);
	await page.goto('/products/1');
	const input = page.locator('input[type="file"][accept*=".stl"]').first();

	await input.setInputFiles({
		name: 'lampe.stl',
		mimeType: 'model/stl',
		buffer: readFileSync('static/samples/sample.stl')
	});
	let { viewer } = await openPreview(page);
	await expectRendered(viewer);
	await page.keyboard.press('Escape');

	await input.setInputFiles({
		name: 'lampe.step',
		mimeType: 'model/step',
		buffer: Buffer.from('')
	});
	({ viewer } = await openPreview(page));
	await expect(
		page.getByText("Ce type de fichier n'a pas d'aperçu 3D : téléchargez-le pour l'ouvrir.", {
			exact: true
		})
	).toHaveCount(1);
	await expect(viewer).toHaveCount(0);
});

test('shows a failure message when WebGL is unavailable', async ({ page }) => {
	await page.addInitScript(() => {
		const getContext = Object.getOwnPropertyDescriptor(HTMLCanvasElement.prototype, 'getContext')!
			.value as typeof HTMLCanvasElement.prototype.getContext;
		HTMLCanvasElement.prototype.getContext = function (
			this: HTMLCanvasElement,
			type: string,
			...args: unknown[]
		) {
			if (type === 'webgl' || type === 'webgl2' || type === 'experimental-webgl') return null;
			return getContext.call(this, type, ...args);
		} as typeof HTMLCanvasElement.prototype.getContext;
	});

	await openPiece(page);
	const { viewer } = await openPreview(page);

	await expect(viewer).toHaveAttribute('data-status', 'failed');
	await expect(viewer).toContainText("Le modèle n'a pas pu s'afficher.");
	await expect(viewer).not.toContainText('Chargement du modèle…');
});
