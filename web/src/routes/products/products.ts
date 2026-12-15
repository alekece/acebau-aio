import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';

import { readFile, uploadFile, type StoredFile } from '../components/pieces.js';
import { listEntries, listReferentials, type Entry } from '../settings/referentials.js';

export type ProductRecord = components['schemas']['ProductRecord'];
export type ProductVersion = components['schemas']['ProductVersionRecord'];
export type ProductVersionFile = components['schemas']['ProductVersionFileRecord'];
export type ProductVersionOption = components['schemas']['ProductVersionOptionRecord'];
type NewProductVersionOption = components['schemas']['NewProductVersionOption'];
type ProductVersionOptionPatch = components['schemas']['ProductVersionOptionPatch'];
type BuiltinReferential = components['schemas']['BuiltinReferential'];

/** A product with its version on sale, none until it has a version. */
export type ListedProduct = ProductRecord & { current_version: ProductVersion | null };

/** An entry of a vocabulary, such as the collection Ondra. */
export type VocabularyEntry = { id: number; name: string };

/**
 * A product's fields as its form edits them: what names it, then its version's price, divider and description, an
 * empty name or description standing for none.
 */
export type ProductForm = {
	category: string;
	collection: string;
	name: string;
	price: string;
	divider: string;
	description: string;
};

/** An attribute, such as Couleur, with its values in their order. */
export type Attribute = { id: number; name: string; values: Entry[] };

/** A file of a version with its type, none once that type was deleted. */
export type VersionFile = StoredFile & { typeId: number | null };

/** Every product, ordered by category, collection then name, each with its version on sale. */
export async function listProducts(): Promise<ListedProduct[]> {
	const { records } = await ApiError.unwrap(api.GET('/api/products'));

	return Promise.all(
		records.map(async (product) => ({
			...product,
			current_version: product.current_version_id
				? await readVersion(product.id, product.current_version_id)
				: null
		}))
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

/** The vocabularies a product's fields and files take their names from, each with its entries in order. */
export type Vocabularies = {
	categories: VocabularyEntry[];
	collections: VocabularyEntry[];
	fileTypes: VocabularyEntry[];
};

/** The product categories, the collections and the file types. */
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
	const [categories, collections, fileTypes] = await Promise.all([
		entries('product_category'),
		entries('collection'),
		entries('file_type')
	]);

	return { categories, collections, fileTypes };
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
		price: version?.price ?? '',
		divider: version?.reseller_divider ?? '2.2',
		description: version?.description ?? ''
	};
}

/** Text as the API takes it, a blank one cleared. */
export function optional(text: string) {
	return text.trim() === '' ? null : text;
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
					price: form.price,
					reseller_divider: form.divider,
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
export async function listVersionFiles(id: number, version: number): Promise<VersionFile[]> {
	const files = await ApiError.unwrap(
		api.GET('/api/products/{product_id}/versions/{product_version_id}/files', {
			params: { path: { product_id: id, product_version_id: version } }
		})
	);
	const stored = await Promise.all(files.map((file) => readFile(file.id)));

	return stored
		.map((file, index) => ({ ...file, typeId: files[index].file_type_id ?? null }))
		.toSorted((left, right) => left.name.localeCompare(right.name));
}

/** Stores `file` and adds it to the version `version` of the product `id` with the type named `type`. */
export async function addVersionFile(id: number, version: number, file: File, type: string) {
	const stored = await uploadFile(file);

	return ApiError.unwrap(
		api.POST('/api/products/{product_id}/versions/{product_version_id}/files', {
			params: { path: { product_id: id, product_version_id: version } },
			body: { file_id: stored.id, file_type: { name: type } }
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

/** Stores `file` as the 3D model of the version `version` of the product `id`. */
export async function attachModel(id: number, version: number, file: File) {
	const stored = await uploadFile(file);

	return ApiError.unwrap(
		api.PATCH('/api/products/{product_id}/versions/{product_version_id}', {
			params: { path: { product_id: id, product_version_id: version } },
			body: { model_file_id: stored.id }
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

/** The options of the version `version` of the product `id`, those without an attribute first. */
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
