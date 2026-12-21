import Big from 'big.js';
import { resolve } from '$app/paths';
import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';
import { display } from '#lib/display.svelte.js';
import { euros, exactly } from '#lib/format.js';
import { m } from '#lib/paraglide/messages.js';
import { getLocale } from '#lib/paraglide/runtime.js';

import { fileContent, readFile, type StoredFile } from '../components/pieces.js';
import type { Environment } from '../machines/machines.js';
import { listEntries, listReferentials, type Entry } from '../settings/referentials.js';

export type ProductRecord = components['schemas']['ProductRecord'];
export type ProductVersion = components['schemas']['ProductVersionRecord'];
export type ProductVersionFile = components['schemas']['ProductVersionFileRecord'];
export type ProductVersionOption = components['schemas']['ProductVersionOptionRecord'];
export type ProductVariant = components['schemas']['ProductVariantRecord'];
export type ProductVariantValue = components['schemas']['ProductVariantValue'];
export type ProductVariantPatch = components['schemas']['ProductVariantPatch'];
export type SkuPreview = components['schemas']['SkuPreview'];
export type SkuPreviewRequest = components['schemas']['SkuPreviewRequest'];
export type RecipeLine = components['schemas']['RecipeLineRecord'];
export type RecipeLinePatch = components['schemas']['RecipeLinePatch'];
export type VersionFigures = components['schemas']['ProductVersionFigures'];
export type VariantFigures = components['schemas']['ProductVariantFigures'];
export type SuggestedPrice = components['schemas']['SuggestedPrice'];

export const variantStates = {
	active: { label: m.variant_active, variant: 'success' },
	archived: { label: m.variant_archived, variant: 'muted' }
} as const;

/** The sales channel's margin target as a label hint, once the settings have loaded. */
export function marginTarget(channel: 'direct' | 'reseller') {
	const target = display[`${channel}_target_margin`];
	if (target === undefined) return undefined;
	const format = new Intl.NumberFormat(getLocale(), {
		style: 'percent',
		maximumFractionDigits: 10
	});
	return m.figure_target({ target: exactly(format, target) });
}
type NewRecipeLine = components['schemas']['NewRecipeLine'];
type NewProductVersionOption = components['schemas']['NewProductVersionOption'];
type ProductVersionOptionPatch = components['schemas']['ProductVersionOptionPatch'];
type BuiltinReferential = components['schemas']['BuiltinReferential'];

/** A product with its current version, none until it has a version, and that version's variants. */
export type ListedProduct = ProductRecord & {
	figures?: VersionFigures;
	current_version: ProductVersion | null;
	variants: ProductVariant[];
};

/** An entry of a vocabulary, such as the collection Orbit. */
export type VocabularyEntry = { id: number; name: string };

/**
 * A product's fields as its form edits them: what names it, then its version's divider, labour time in seconds,
 * environment and description. An empty name or description stands for none, and no environment lets the API take
 * the only one for a new product.
 */
export type ProductForm = {
	category: string;
	collection: string;
	name: string;
	divider: string;
	labour_time: string;
	environment_id: number | null;
	description: string;
};

/** An attribute, such as Couleur, with its values in their order. */
export type Attribute = { id: number; name: string; values: Entry[] };

/**
 * A variant's price and its packed dimensions and weight, as its form edits them in €, µm and g; an empty text stands
 * for none.
 */
export type VariantForm = Record<'price' | 'length' | 'width' | 'height' | 'weight', string> & {
	invalidPrice?: boolean;
};

/** The public price or range including VAT, rounded only for display. */
export function publicPriceIncludingVat(price: string | VersionFigures['price'] | undefined) {
	if (!price || display.vat_rate === undefined) return '—';
	const factor = new Big(display.vat_rate).plus(1);
	const euro = euros();
	const amount = (ht: string) => exactly(euro, factor.times(ht));
	if (typeof price === 'string') return amount(price);
	const lowest = amount(price.lowest);
	const highest = amount(price.highest);
	return lowest === highest ? lowest : `${lowest} – ${highest}`;
}

/** The suggestion for a new variant's starting recipe and optional proposed price. */
export function previewSuggestedPrice(
	id: number,
	version: number,
	body: components['schemas']['StartingRecipe']
) {
	return ApiError.unwrap(
		api.POST('/api/products/{product_id}/versions/{product_version_id}/suggested-price-preview', {
			params: { path: { product_id: id, product_version_id: version } },
			body
		})
	);
}

/** An option of a version as a variant picks its value: its name and the values it uses, in their order. */
export type VariantOption = { id: number; name: string; values: Entry[] };

/** Every product, ordered by category, collection then name, each with its current version and its variants. */
export async function listProducts(): Promise<ListedProduct[]> {
	const [{ records }, figures] = await Promise.all([
		ApiError.unwrap(api.GET('/api/products')),
		ApiError.unwrap(api.GET('/api/products/current-version-figures'))
	]);

	return Promise.all(
		records.map(async (product) => {
			const version = product.current_version_id;
			const [current_version, variants] = version
				? await Promise.all([readVersion(product.id, version), listVariants(product.id, version)])
				: [null, []];

			return {
				...product,
				current_version,
				variants,
				figures: figures.find((item) => item.product_version_id === version)
			};
		})
	);
}

/** The version `version` of the product `id`. */
export function readVersion(id: number, version: number) {
	return ApiError.unwrap(
		api.GET('/api/products/{product_id}/versions/{product_version_id}', {
			params: { path: { product_id: id, product_version_id: version } }
		})
	);
}

/** The vocabularies a product's fields take their names from, each with its entries in order. */
export type Vocabularies = {
	categories: VocabularyEntry[];
	collections: VocabularyEntry[];
};

/** The product categories and collections. */
export async function listVocabularies(): Promise<Vocabularies> {
	const referentials = await ApiError.unwrap(api.GET('/api/referentials'));
	const entries = (builtin: BuiltinReferential) => {
		const referential = referentials.find((item) => 'builtin' in item && item.builtin === builtin);

		return referential
			? ApiError.unwrap(
					api.GET('/api/referentials/{referential_id}/entries', {
						params: { path: { referential_id: referential.id } }
					})
				)
			: Promise.resolve([]);
	};
	const [categories, collections] = await Promise.all([
		entries('product_category'),
		entries('collection')
	]);

	return { categories, collections };
}

/** The name of the entry `id` among `entries`; empty when it is none, such as once deleted. */
export function entryName(entries: readonly VocabularyEntry[], id: number | null | undefined) {
	return entries.find((entry) => entry.id === id)?.name ?? '';
}

/** A product's name: its category, its collection and its own name. */
export function productName({
	category,
	collection,
	name
}: Pick<ProductForm, 'category' | 'collection' | 'name'>) {
	return [category, collection, name.trim()].filter(Boolean).join(' ');
}

/** A price for sorting and searching, keeping missing prices distinct from zero. */
export function priceKey(price: string | null | undefined) {
	return price == null ? '' : new Big(price);
}

/** The form of a product whose category and collection are named `category` and `collection`, and of its version. */
export function productForm(
	product: ProductRecord,
	category: string,
	collection: string,
	version: ProductVersion | null
): ProductForm {
	return {
		category,
		collection,
		name: product.name ?? '',
		divider: version?.reseller_divider ?? '2.2',
		labour_time: version?.labour_time ?? '',
		environment_id: version?.environment_id ?? null,
		description: version?.description ?? ''
	};
}

/** Text as the API takes it, a blank one cleared. */
export function optional(text: string) {
	return text.trim() === '' ? null : text;
}

/** Every environment, ordered by name. */
export function listEnvironments(): Promise<Environment[]> {
	return ApiError.unwrap(api.GET('/api/environments')).then((page) => page.records);
}

/** The version's figures and those of each of its variants. */
export function readVersionFigures(product: number, version: number) {
	return ApiError.unwrap(
		api.GET('/api/products/{product_id}/versions/{product_version_id}/figures', {
			params: { path: { product_id: product, product_version_id: version } }
		})
	);
}

/**
 * Creates the product of the form with its first version, then resolves to it; when the version is refused, the
 * product is deleted again, so nothing exists until both are.
 */
export async function createProduct(form: ProductForm) {
	const product = await ApiError.unwrap(
		api.POST('/api/products', {
			body: {
				category: { name: form.category },
				collection: { name: form.collection },
				name: optional(form.name)
			}
		})
	);

	try {
		await ApiError.unwrap(
			api.POST('/api/products/{product_id}/versions', {
				params: { path: { product_id: product.id } },
				body: {
					reseller_divider: form.divider,
					labour_time: form.labour_time,
					...(form.environment_id === null ? {} : { environment_id: form.environment_id }),
					description: optional(form.description)
				}
			})
		);
	} catch (error) {
		await deleteProduct(product.id).catch(() => {});
		throw error;
	}

	return product;
}

/** Deletes the product `id` for good, with its versions and their files. */
export function deleteProduct(id: number) {
	return ApiError.unwrap(
		api.DELETE('/api/products/{product_id}', { params: { path: { product_id: id } } })
	);
}

/** The files of the version `version` of the product `id`, by name. */
export async function listVersionFiles(id: number, version: number): Promise<StoredFile[]> {
	const files = await ApiError.unwrap(
		api.GET('/api/products/{product_id}/versions/{product_version_id}/files', {
			params: { path: { product_id: id, product_version_id: version } }
		})
	);
	const stored = await Promise.all(files.map((file) => readFile(file.id)));

	return stored.toSorted((left, right) => left.name.localeCompare(right.name));
}

/** Links another library file in place of `previous` on the product version, keeping its purpose. */
export function relinkVersionFile(id: number, version: number, previous: number, fileId: number) {
	return ApiError.unwrap(
		api.PATCH('/api/products/{product_id}/versions/{product_version_id}/files/{file_id}', {
			params: { path: { product_id: id, product_version_id: version, file_id: previous } },
			body: { file_id: fileId }
		})
	);
}

/** Links the library file `fileId` as an attachment to the product version. */
export function addVersionFile(id: number, version: number, fileId: number) {
	return ApiError.unwrap(
		api.POST('/api/products/{product_id}/versions/{product_version_id}/files', {
			params: { path: { product_id: id, product_version_id: version } },
			body: { file_id: fileId }
		})
	);
}

/** Removes the file `file` from the version `version` of the product `id` for good. */
export function removeVersionFile(id: number, version: number, file: number) {
	return ApiError.unwrap(
		api.DELETE('/api/products/{product_id}/versions/{product_version_id}/files/{file_id}', {
			params: { path: { product_id: id, product_version_id: version, file_id: file } }
		})
	);
}

/** Links the library file `fileId` as the 3D model of the version `version` of the product `id`. */
export function attachModel(id: number, version: number, fileId: number) {
	return ApiError.unwrap(
		api.PATCH('/api/products/{product_id}/versions/{product_version_id}', {
			params: { path: { product_id: id, product_version_id: version } },
			body: { model_file_id: fileId }
		})
	);
}

/** The attributes, the referentials the user created, by name, each with its values. */
export async function listAttributes(): Promise<Attribute[]> {
	const referentials = await listReferentials();

	return Promise.all(
		referentials.flatMap((referential) =>
			'name' in referential
				? [listEntries(referential.id).then((values) => ({ ...referential, values }))]
				: []
		)
	);
}

/** The options of the version `version` of the product `id`, from the first added. */
export function listOptions(id: number, version: number) {
	return ApiError.unwrap(
		api.GET('/api/products/{product_id}/versions/{product_version_id}/options', {
			params: { path: { product_id: id, product_version_id: version } }
		})
	);
}

/** Adds an option to the version `version` of the product `id`. */
export function addOption(id: number, version: number, body: NewProductVersionOption) {
	return ApiError.unwrap(
		api.POST('/api/products/{product_id}/versions/{product_version_id}/options', {
			params: { path: { product_id: id, product_version_id: version } },
			body
		})
	);
}

/**
 * Changes the option `option` of the version `version` of the product `id`; the variants taking a value it stops
 * using are deleted.
 */
export function changeOption(
	id: number,
	version: number,
	option: number,
	body: ProductVersionOptionPatch
) {
	return ApiError.unwrap(
		api.PATCH(
			'/api/products/{product_id}/versions/{product_version_id}/options/{product_version_option_id}',
			{
				params: {
					path: { product_id: id, product_version_id: version, product_version_option_id: option }
				},
				body
			}
		)
	);
}

/** Deletes the option `option` of the version `version` of the product `id` for good, with the variants taking it. */
export function deleteOption(id: number, version: number, option: number) {
	return ApiError.unwrap(
		api.DELETE(
			'/api/products/{product_id}/versions/{product_version_id}/options/{product_version_option_id}',
			{
				params: {
					path: { product_id: id, product_version_id: version, product_version_option_id: option }
				}
			}
		)
	);
}

/** The options of a version that a variant takes a value of, those using values, with their attribute's values. */
export function variantOptions(
	records: ProductVersionOption[],
	attributes: Attribute[]
): VariantOption[] {
	return records.flatMap((record) => {
		const attribute = attributes.find((item) => item.id === record.referential_id);
		const values = attribute?.values.filter((value) => record.value_ids.includes(value.id)) ?? [];

		return values.length
			? [{ id: record.id, name: record.name ?? attribute?.name ?? '', values }]
			: [];
	});
}

/** The form of the variant. */
export function variantForm(variant?: ProductVariant): VariantForm {
	return {
		price: variant?.price ?? '',
		length: variant?.length ?? '',
		width: variant?.width ?? '',
		height: variant?.height ?? '',
		weight: variant?.weight ?? ''
	};
}

/** Where the variant's photo downloads from; empty without one. */
export function photoOf(variant: Pick<ProductVariant, 'photo_file_id'>) {
	return variant.photo_file_id ? fileContent(variant.photo_file_id) : '';
}

/** The names of the variant's values, in the order of its version's options. */
export function valueNames(variant: Pick<ProductVariant, 'values'>, attributes: Attribute[]) {
	const values = attributes.flatMap((attribute) => attribute.values);

	return variant.values.flatMap(
		({ value_id }) => values.find((value) => value.id === value_id)?.name ?? []
	);
}

/** The page of a variant of the product `id`. */
export function variantPage(
	id: number,
	variant: Pick<ProductVariant, 'id' | 'product_version_id'>
) {
	return resolve('/products/[id]/versions/[version]/variants/[variant]', {
		id: String(id),
		version: String(variant.product_version_id),
		variant: String(variant.id)
	});
}

/** The variants of the version `version` of the product `id`, only those taking the option or value given. */
export function listVariants(
	id: number,
	version: number,
	query?: { option: number; value?: number }
) {
	return ApiError.unwrap(
		api.GET('/api/products/{product_id}/versions/{product_version_id}/variants', {
			params: { path: { product_id: id, product_version_id: version }, query }
		})
	);
}

/**
 * The SKU the values `request` gives make for a variant of the version `version` of the product `id`, and whether the
 * variant could have it, leaving out the variant it excludes.
 */
export function previewVariantSku(id: number, version: number, request: SkuPreviewRequest) {
	return ApiError.unwrap(
		api.POST('/api/products/{product_id}/versions/{product_version_id}/variants/sku', {
			params: { path: { product_id: id, product_version_id: version } },
			body: request
		})
	);
}

/**
 * Adds a variant with these values to the version `version` of the product `id`, its recipe starting as copies of the
 * lines of the variant `recipeSource` when one is given, otherwise empty.
 */
export function addVariant(
	id: number,
	version: number,
	values: ProductVariantValue[],
	price: string | null,
	recipeSource: number | null = null
) {
	return ApiError.unwrap(
		api.POST('/api/products/{product_id}/versions/{product_version_id}/variants', {
			params: { path: { product_id: id, product_version_id: version } },
			body: { values, price, copy_recipe_from: recipeSource }
		})
	);
}

/**
 * Adds to the version `version` of the product `id` a copy of its variant `variant` with these values, taking its
 * photo and characteristics when `copied.characteristics` is set, and its recipe when `copied.recipe` is.
 */
export function copyVariant(
	id: number,
	version: number,
	variant: number,
	values: ProductVariantValue[],
	price: string | null,
	copied: { characteristics: boolean; recipe: boolean }
) {
	return ApiError.unwrap(
		api.POST(
			'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/copies',
			{
				...variantPath(id, version, variant),
				body: {
					values,
					copy_characteristics: copied.characteristics,
					price,
					copy_recipe: copied.recipe
				}
			}
		)
	);
}

/** The path of the variant `variant` of the version `version` of the product `id`. */
function variantPath(id: number, version: number, variant: number) {
	return {
		params: { path: { product_id: id, product_version_id: version, product_variant_id: variant } }
	};
}

/** The variant `variant` of the version `version` of the product `id`. */
export function readVariant(id: number, version: number, variant: number) {
	return ApiError.unwrap(
		api.GET(
			'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}',
			variantPath(id, version, variant)
		)
	);
}

/** Changes the variant `variant` of the version `version` of the product `id`; it keeps its SKU. */
export function changeVariant(
	id: number,
	version: number,
	variant: number,
	body: ProductVariantPatch
) {
	return ApiError.unwrap(
		api.PATCH(
			'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}',
			{ ...variantPath(id, version, variant), body }
		)
	);
}

/** Deletes the variant `variant` of the version `version` of the product `id` for good. */
export function deleteVariant(id: number, version: number, variant: number) {
	return ApiError.unwrap(
		api.DELETE(
			'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}',
			variantPath(id, version, variant)
		)
	);
}

/** Gives the variant `variant` of the version `version` of the product `id` the SKU its values make now. */
export function regenerateSku(id: number, version: number, variant: number) {
	return ApiError.unwrap(
		api.PUT(
			'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/sku',
			variantPath(id, version, variant)
		)
	);
}

/**
 * A recipe line as its row edits it: the printed piece or material it uses, none until one is picked, then for a
 * printed piece the version it is used in and the filament it is printed in, and how much of it the variant takes as
 * text, a count for a piece and a quantity in its unit for a material. An empty text or no choice stands for a field
 * left blank.
 */
export type RecipeLineForm = {
	kind: RecipeLine['kind'];
	elementId: number | null;
	pieceVersionId: number | null;
	filamentId: number | null;
	quantity: string;
};

/** A blank line, to pick its element first. */
export function newRecipeLineForm(): RecipeLineForm {
	return {
		kind: 'material',
		elementId: null,
		pieceVersionId: null,
		filamentId: null,
		quantity: ''
	};
}

/** The line's fields as its row edits them. */
export function recipeLineForm(line: RecipeLine): RecipeLineForm {
	return line.kind === 'printed_piece'
		? {
				kind: line.kind,
				elementId: line.printed_piece_id,
				pieceVersionId: line.printed_piece_version_id,
				filamentId: line.filament_id,
				quantity: String(line.count)
			}
		: {
				kind: line.kind,
				elementId: line.material_id,
				pieceVersionId: null,
				filamentId: null,
				quantity: line.quantity
			};
}

/** Whether the form has every field a line needs: its element, its quantity and, for a printed piece, its filament. */
export function recipeLineReady(form: RecipeLineForm) {
	return Boolean(form.elementId && form.quantity && (form.kind === 'material' || form.filamentId));
}

/** A ready form as the API adds it; a printed piece left without a version takes its current one. */
function recipeLineBody(form: RecipeLineForm): NewRecipeLine {
	return form.kind === 'printed_piece'
		? {
				kind: form.kind,
				printed_piece_id: form.elementId!,
				printed_piece_version_id: form.pieceVersionId,
				filament_id: form.filamentId!,
				count: Number(form.quantity)
			}
		: { kind: form.kind, material_id: form.elementId!, quantity: form.quantity };
}

/** What a complete draft line would cost in this version, without saving it. */
export async function previewRecipeCost(id: number, version: number, form: RecipeLineForm) {
	const line = recipeLineBody(form);
	if (line.kind === 'printed_piece' && !line.printed_piece_version_id) return;
	const body: components['schemas']['RecipeElement'] =
		line.kind === 'material'
			? line
			: { ...line, printed_piece_version_id: line.printed_piece_version_id! };
	return ApiError.unwrap(
		api.POST('/api/products/{product_id}/versions/{product_version_id}/recipe-cost-preview', {
			params: { path: { product_id: id, product_version_id: version } },
			body
		})
	);
}

/** The path of the recipe line `line` of the variant `variant` of the version `version` of the product `id`. */
function recipeLinePath(id: number, version: number, variant: number, line: number) {
	return {
		params: {
			path: {
				product_id: id,
				product_version_id: version,
				product_variant_id: variant,
				recipe_line_id: line
			}
		}
	};
}

/**
 * The lines of the recipe of the variant `variant` of the version `version` of the product `id`: its printed pieces,
 * then its other materials, then its packaging, each group in the order its lines were added.
 */
export function listRecipeLines(id: number, version: number, variant: number) {
	return ApiError.unwrap(
		api.GET(
			'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/recipe-lines',
			variantPath(id, version, variant)
		)
	);
}

/** Adds the ready form to the recipe of the variant `variant` of the version `version` of the product `id`. */
export function addRecipeLine(id: number, version: number, variant: number, form: RecipeLineForm) {
	return ApiError.unwrap(
		api.POST(
			'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/recipe-lines',
			{ ...variantPath(id, version, variant), body: recipeLineBody(form) }
		)
	);
}

/** Changes the fields of `patch` on the recipe line `line` of the variant `variant`, of the version `version` of the product `id`. */
export function changeRecipeLine(
	id: number,
	version: number,
	variant: number,
	line: number,
	patch: RecipeLinePatch
) {
	return ApiError.unwrap(
		api.PATCH(
			'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/recipe-lines/{recipe_line_id}',
			{ ...recipeLinePath(id, version, variant, line), body: patch }
		)
	);
}

/** Deletes the recipe line `line` of the variant `variant` of the version `version` of the product `id` for good. */
export function deleteRecipeLine(id: number, version: number, variant: number, line: number) {
	return ApiError.unwrap(
		api.DELETE(
			'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/recipe-lines/{recipe_line_id}',
			recipeLinePath(id, version, variant, line)
		)
	);
}
