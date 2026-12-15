import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';

export type Settings = components['schemas']['Settings'];
export type SettingsPatch = components['schemas']['SettingsPatch'];
export type ShownCost = Settings['shown_cost'];

/** The parts a SKU pattern can use, in braces. */
export const skuParts = ['collection', 'category', 'name', 'options'] as const;

export type SkuPart = (typeof skuParts)[number];

/** The pattern SKUs follow unless another is set. */
export const DEFAULT_SKU_PATTERN = '{collection}-{category}-{name}-{options}';

/** A variant of the catalogue, to show what a pattern makes. */
export type SampleVariant = {
	productId: number;
	versionId: number;
	variantId: number;
	sku: string;
};

export function readSettings() {
	return ApiError.unwrap(api.GET('/api/settings'));
}

export function changeSettings(patch: SettingsPatch) {
	return ApiError.unwrap(api.PATCH('/api/settings', { body: patch }));
}

/** The first active variant of the first product on sale, none while the catalogue has no such variant. */
export async function findSampleVariant(): Promise<SampleVariant | undefined> {
	const { records } = await ApiError.unwrap(api.GET('/api/products'));

	for (const product of records) {
		if (product.current_version_id === undefined || product.current_version_id === null) continue;

		const variants = await ApiError.unwrap(
			api.GET('/api/products/{product_id}/versions/{product_version_id}/variants', {
				params: {
					path: { product_id: product.id, product_version_id: product.current_version_id }
				}
			})
		);
		const variant = variants.find((item) => !item.archived);

		if (variant)
			return {
				productId: product.id,
				versionId: product.current_version_id,
				variantId: variant.id,
				sku: variant.sku
			};
	}
}

/** The SKU `pattern` makes for `variant`, empty when it makes none. */
export async function previewSku(variant: SampleVariant, pattern: string) {
	const made = await ApiError.unwrap(
		api.GET(
			'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/sku',
			{
				params: {
					path: {
						product_id: variant.productId,
						product_version_id: variant.versionId,
						product_variant_id: variant.variantId
					},
					query: { pattern }
				}
			}
		)
	);

	if (made.status === 'current') return variant.sku;

	return made.status === 'none' ? '' : made.sku;
}
