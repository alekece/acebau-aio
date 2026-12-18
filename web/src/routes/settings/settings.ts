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

type ProductVariantValue = components['schemas']['ProductVariantValue'];

/** A variant of the catalogue, to show what a pattern makes. */
export type SampleVariant = {
	productId: number;
	versionId: number;
	variantId: number;
	values: ProductVariantValue[];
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
				values: variant.values
			};
	}
}

/** The SKU `pattern` makes for `variant`, empty when it makes none. */
export async function previewSku(variant: SampleVariant, pattern: string) {
	const preview = await ApiError.unwrap(
		api.POST('/api/products/{product_id}/versions/{product_version_id}/variants/sku', {
			params: { path: { product_id: variant.productId, product_version_id: variant.versionId } },
			body: { values: variant.values, pattern, excluded_variant_id: variant.variantId }
		})
	);

	return preview.status === 'none' ? '' : preview.sku;
}
