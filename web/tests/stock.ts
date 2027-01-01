import type { Page, TestInfo } from '@playwright/test';

import { created, proof, upload, type Client } from './seed.js';
import { expect } from './services.js';

export async function workshop(api: Client, name: string) {
	return created(
		await api.POST('/api/environments', {
			body: { name, electricity_price: '0.2', usage: '0.5', labour_rate: '20' }
		})
	);
}

export async function filament(api: Client, brand: string, colour: string, shade: string) {
	return created(
		await api.POST('/api/filaments', {
			body: { brand, kind: { name: 'PLA Meta' }, colour, shade }
		})
	);
}

export async function choose(page: Page, name: string, value: string) {
	await page.getByRole('combobox', { name, exact: true }).click();
	await page.getByRole('option', { name: value, exact: true }).click();
	await expect(page.getByRole('listbox')).toHaveCount(0);
}

export async function capture(page: Page, info: TestInfo, state: string) {
	await expect(page.locator('html')).toHaveJSProperty('scrollWidth', page.viewportSize()!.width);
	if (info.project.use.screenshot === 'on')
		await page.screenshot({
			path: info.outputPath(state + '.png'),
			fullPage: true,
			animations: 'disabled'
		});
}

export async function recipe(api: Client, environment_id: number) {
	const colour = await filament(api, 'Solène', 'Lilas', '#afa7cc');
	const piece = created(
		await api.POST('/api/printed-pieces', { body: { reference: 'Socle Alba' } })
	);
	const product = created(
		await api.POST('/api/products', {
			body: { category: { name: 'Lampe' }, collection: { name: 'Alba' } }
		})
	);
	const version = created(
		await api.POST('/api/products/{product_id}/versions', {
			params: { path: { product_id: product.id } },
			body: { environment_id, labour_time: '1200' }
		})
	);
	const path = { product_id: product.id, product_version_id: version.id };
	const material = created(
		await api.POST('/api/referentials', { body: { name: 'Finition', shape: 'code' } })
	);
	const values = [];
	for (const name of ['Café', 'Blé']) {
		const value = created(
			await api.POST('/api/referentials/{referential_id}/entries', {
				params: { path: { referential_id: material.id } },
				body: { name }
			})
		);
		values.push(value.id);
	}
	const option = created(
		await api.POST('/api/products/{product_id}/versions/{product_version_id}/options', {
			params: { path },
			body: { referential_id: material.id, value_ids: values }
		})
	);
	const variants = [];
	const photo_file_id = await upload(api, 'Alba.png', proof);
	for (const value_id of values) {
		const variant = created(
			await api.POST('/api/products/{product_id}/versions/{product_version_id}/variants', {
				params: { path },
				body: { values: [{ option_id: option.id, value_id }], photo_file_id }
			})
		);
		variants.push(variant);
		created(
			await api.POST(
				'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/recipe-lines',
				{
					params: { path: { ...path, product_variant_id: variant.id } },
					body: {
						kind: 'printed_piece',
						printed_piece_id: piece.id,
						printed_piece_version_id: piece.current_version.id,
						filament_id: colour.id,
						count: 1
					}
				}
			)
		);
	}
	return { product, variants, colour, piece };
}
