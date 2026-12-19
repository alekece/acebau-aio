import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';
import { pricePerText } from '#lib/format.js';
import { m } from '#lib/paraglide/messages.js';

import {
	changeEntry,
	listBuiltinEntries,
	listEntries,
	listReferentials,
	rgbToShade,
	type Entry,
	type UserReferential
} from '../settings/referentials.js';

export type Filament = components['schemas']['FilamentResponse'];
export type NewFilament = components['schemas']['NewFilament'];
export type FilamentPatch = components['schemas']['FilamentPatch'];

/** A value of a colour attribute; one typed anew has no identifier until a filament saved with it adds it. */
export type ColourValue = { id?: number; referentialId: number; name: string; shade: string };

/**
 * A filament's fields as its form edits them, its kind by name, an empty kind, colour or note standing for none.
 * Its colour is a value of the colour attribute `attribute`, the first colour attribute when null, and its shade
 * that value's.
 */
export type FilamentForm = Pick<NewFilament, 'brand'> & {
	kind: string;
	attribute: number | null;
	colour: string;
	shade: string;
	note: string;
};

export const FILAMENT_FIELDS = [
	'brand',
	'kind',
	'colour',
	'shade',
	'note'
] as const satisfies ReadonlyArray<keyof FilamentForm>;

export type FilamentField = (typeof FILAMENT_FIELDS)[number];

/** The brands filaments already use, the kinds, and the colour attributes with their values, for the fields to pick from. */
export type FilamentChoices = {
	brands: string[];
	kinds: string[];
	attributes: UserReferential[];
	colours: ColourValue[];
};

/** The shade a new filament starts with, until one is picked. */
const DEFAULT_SHADE = rgbToShade('rgb(200 200 200)');

/** Every filament, ordered by brand, kind and colour. */
export function listFilaments() {
	return ApiError.unwrap(api.GET('/api/filaments')).then((page) => page.records);
}

/** The filament kinds, in their order. */
export function listFilamentKinds() {
	return listBuiltinEntries('filament_kind');
}

/** The values of the colour attributes `attributes`, each attribute's in their order. */
async function listColours(attributes: UserReferential[]): Promise<ColourValue[]> {
	const values = await Promise.all(attributes.map((attribute) => listEntries(attribute.id)));

	return attributes.flatMap((attribute, index) =>
		values[index].map((value) => ({
			id: value.id,
			referentialId: attribute.id,
			name: value.name,
			shade: value.shade ?? DEFAULT_SHADE
		}))
	);
}

/** What a filament's fields pick from: the brands filaments already use, the kinds `kinds` and the colour attributes. */
export async function listFilamentChoices(
	kinds: Entry[] | Promise<Entry[]>
): Promise<FilamentChoices> {
	const [entries, brands, referentials] = await Promise.all([
		kinds,
		ApiError.unwrap(api.GET('/api/filaments/brands')),
		listReferentials()
	]);
	const attributes = referentials.filter(
		(referential): referential is UserReferential =>
			'name' in referential && referential.shape === 'colour'
	);

	return {
		brands: brands.map((brand) => brand.name),
		kinds: entries.map((kind) => kind.name),
		attributes,
		colours: await listColours(attributes)
	};
}

/** The colour attribute the form's colour is a value of, if any. */
export function colourAttribute(form: FilamentForm, choices: FilamentChoices) {
	return form.attribute ?? choices.attributes.at(0)?.id ?? null;
}

/** The value the form's colour names among `choices`, unless it is typed anew and unknown to them. */
export function colourValue(form: FilamentForm, choices: FilamentChoices) {
	const attribute = colourAttribute(form, choices);

	return choices.colours.find(
		(colour) => colour.referentialId === attribute && colour.name === form.colour
	);
}

/** Gives the colour value of the form the form's shade when it is saved with another one. */
export async function saveColourShade(form: FilamentForm, choices: FilamentChoices) {
	const value = colourValue(form, choices);

	if (value?.id === undefined || value.shade === form.shade) return;

	await changeEntry(value.referentialId, value.id, { shade: form.shade });
	value.shade = form.shade;
}

/** Records the identifier of the colour value `filament` saved with, which a colour typed anew lacked. */
export function rememberColour(form: FilamentForm, choices: FilamentChoices, filament: Filament) {
	const value = colourValue(form, choices);

	if (value && filament.colour_id !== undefined && filament.colour_id !== null) {
		value.id = filament.colour_id;
	}
}

/** A filament's name, such as « Extrudo PLA Matte Café », from its brand, its kind's name and its colour. */
export function filamentName({
	brand,
	kind,
	colour
}: Pick<FilamentForm, 'brand' | 'kind'> & { colour?: string | null }) {
	return [brand, kind, colour].filter(Boolean).join(' ');
}

/** A price per kilogram of filament, such as « 14,39 €/kg », or a dash without a price. */
export function kilogramPriceText(price: string | null) {
	return pricePerText(price, m.per_kilogram());
}

/** The fields of a filament as its form shows them, with the name of its kind and its colour among `choices`. */
export function filamentForm(
	filament: components['schemas']['Filament'] = { brand: '' },
	kind = '',
	choices?: FilamentChoices
): FilamentForm {
	return {
		brand: filament.brand,
		kind,
		attribute:
			choices?.colours.find((colour) => colour.id === filament.colour_id)?.referentialId ?? null,
		colour: filament.colour ?? '',
		shade: filament.shade ?? DEFAULT_SHADE,
		note: filament.note ?? ''
	};
}

/**
 * The fields of a form as the API takes them: the kind by its name, the colour by its value or, typed anew, by its
 * name in its attribute with the form's shade, and a blank note cleared.
 */
export function filamentBody(form: FilamentForm, choices: FilamentChoices): NewFilament {
	const value = colourValue(form, choices);
	const colour: NewFilament['colour'] =
		value?.id === undefined
			? {
					new: {
						// The fields offer no colour typed anew without a colour attribute.
						referential_id: colourAttribute(form, choices)!,
						name: form.colour,
						shade: form.shade
					}
				}
			: { id: value.id };

	return {
		brand: form.brand,
		kind: { name: form.kind },
		colour,
		note: form.note.trim() === '' ? null : form.note
	};
}
