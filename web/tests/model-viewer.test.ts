import { readFileSync } from 'node:fs';

import type { Locator, Page } from '@playwright/test';

import { created, upload, type Client } from './seed.js';
import { expect, test } from './services.js';

/** Opens the page of a piece whose only version holds the sample 3MF model. */
async function openPiece(page: Page, api: Client) {
	const fileId = await upload(api, 'socle-l.3mf', readFileSync('static/samples/sample.3mf'));
	const piece = created(
		await api.POST('/api/printed-pieces', {
			body: { reference: 'ORBIT-SOCLE-L', file_id: fileId }
		})
	);

	await page.goto(`/components/pieces/${piece.id}`);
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
	page,
	api
}) => {
	await openPiece(page, api);
	const thumbnail = page.getByRole('button', { name: 'Voir en 3D' });
	await expectRendered(thumbnail.locator('[data-status]'));
	const { dialog, viewer } = await openPreview(page);

	await expect(dialog.getByRole('img', { name: 'ORBIT-SOCLE-L · v1' })).toBeVisible();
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
	await expect(thumbnail).toBeVisible();
	await page.getByRole('button', { name: 'Agrandir le modèle' }).press('Enter');
	await expectRendered(viewer);
});

test('previews an STL model, and says a STEP model has no preview', async ({ page, api }) => {
	const environment = created(
		await api.POST('/api/environments', {
			body: {
				name: 'Atelier',
				electricity_price: '0.2',
				usage: '0.5',
				labour_rate: '20'
			}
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
			body: {
				reseller_divider: '2.2',
				labour_time: '1800',
				environment_id: environment.id
			}
		})
	);
	await page.goto(`/products/${product.id}`);

	const modelSection = page
		.locator('section')
		.filter({ has: page.getByRole('heading', { name: 'Modèle 3D' }) });
	const pickModel = async (
		button: 'Ajouter un modèle' | 'Remplacer',
		content: { name: string; mimeType: string; buffer: Buffer }
	) => {
		await modelSection.getByRole('button', { name: button }).click();

		const picker = page.getByRole('dialog', { name: 'Choisir un fichier' });
		const chooser = page.waitForEvent('filechooser');

		await picker.getByRole('button', { name: 'Importer un fichier' }).click();
		await (await chooser).setFiles(content);
		await picker.getByRole('button', { name: 'Sélectionner', exact: true }).click();
		await expect(picker).toBeHidden();
	};

	await pickModel('Ajouter un modèle', {
		name: 'lampe.stl',
		mimeType: 'model/stl',
		buffer: readFileSync('static/samples/sample.stl')
	});
	let { viewer } = await openPreview(page);
	await expectRendered(viewer);
	await page.keyboard.press('Escape');

	await pickModel('Remplacer', {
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

test('shows a failure message when WebGL is unavailable', async ({ page, api }) => {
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

	await openPiece(page, api);
	const { viewer } = await openPreview(page);

	await expect(viewer).toHaveAttribute('data-status', 'failed');
	await expect(viewer).toContainText("Le modèle n'a pas pu s'afficher.");
	await expect(viewer).not.toContainText('Chargement du modèle…');
});
