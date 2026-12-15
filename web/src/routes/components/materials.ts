import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';
import { exactly } from '#lib/format.js';
import { m } from '#lib/paraglide/messages.js';
import { getLocale } from '#lib/paraglide/runtime.js';

import { listEntries, listReferentials } from '../settings/referentials.js';
import { units } from './example.svelte.js';

export type Material = components['schemas']['MaterialResponse'];
export type NewMaterial = components['schemas']['NewMaterial'];
export type MaterialPatch = components['schemas']['MaterialPatch'];
export type MaterialKind = components['schemas']['MaterialKind'];
export type MaterialUnit = components['schemas']['MaterialUnit'];
export type MaterialOffer = components['schemas']['OfferResponse'];
export type NewOffer = components['schemas']['NewOffer'];
export type OfferPatch = components['schemas']['OfferPatch'];

/** A material's fields as its form edits them, an empty note or category standing for none. */
export type MaterialForm = Required<Pick<NewMaterial, 'name' | 'unit' | 'kind'>> & {
	note: string;
	category: string;
};

export const MATERIAL_FIELDS = [
	'name',
	'unit',
	'kind',
	'note',
	'category'
] as const satisfies ReadonlyArray<keyof MaterialForm>;

/** What a material is used for, as the kind select shows it. */
export const kinds: Record<MaterialKind, () => string> = {
	component: m.material_kind_component,
	packaging: m.material_kind_packaging
};

/** Every material, ordered by name. */
export function listMaterials() {
	return ApiError.unwrap(api.GET('/api/materials')).then((page) => page.records);
}

/** The offers of the material `id`, from the oldest. */
export function listMaterialOffers(id: number) {
	return ApiError.unwrap(
		api.GET('/api/materials/{material_id}/offers', { params: { path: { material_id: id } } })
	);
}

/** The units a quantity of a material counted in `unit` can be entered in, each worth its factor of `unit`. */
export function quantityUnits(unit: MaterialUnit) {
	const entries = units[unit].entries();

	return entries.map((entry) => ({ ...entry, factor: entry.factor / entries[0].factor }));
}

/** A price per unit of a material counted in `unit`, such as « 1,25 €/m », or a dash without a price. */
export function unitPriceText(price: string | null, unit: MaterialUnit) {
	if (price === null) return '—';

	const euro = new Intl.NumberFormat(getLocale(), {
		style: 'currency',
		currency: 'EUR',
		maximumFractionDigits: 3
	});

	return `${exactly(euro, price)}${units[unit].per()}`;
}

/** The material categories, in their order. */
export async function listMaterialCategories() {
	const referentials = await listReferentials();
	const categories = referentials.find(
		(referential) => 'builtin' in referential && referential.builtin === 'material_category'
	)!;

	return listEntries(categories.id);
}

/** The fields of a material as its form shows them, with the name of its category. */
export function materialForm(
	material: components['schemas']['Material'],
	category = ''
): MaterialForm {
	return {
		name: material.name,
		unit: material.unit,
		kind: material.kind,
		note: material.note ?? '',
		category
	};
}

/** The fields of a form as the API takes them, a blank note and category cleared. */
export function materialBody(form: MaterialForm): NewMaterial {
	return {
		...form,
		note: form.note.trim() === '' ? null : form.note,
		category: form.category === '' ? null : { name: form.category }
	};
}
