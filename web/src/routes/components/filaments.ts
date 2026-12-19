import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';
import { pricePerText } from '#lib/format.js';
import { m } from '#lib/paraglide/messages.js';

import { listBuiltinEntries, rgbToShade, type Entry } from '../settings/referentials.js';

export type Filament = components['schemas']['FilamentResponse'];
export type NewFilament = components['schemas']['NewFilament'];
export type FilamentPatch = components['schemas']['FilamentPatch'];
export type FilamentColour = components['schemas']['FilamentColour'];

/** A filament's fields as its form edits them, its kind by name, an empty kind or note standing for none. */
export type FilamentForm = Required<Pick<NewFilament, 'brand' | 'colour' | 'shade'>> & {
	kind: string;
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

/** The brands, kinds and colours filaments already use, for their fields to pick from. */
export type FilamentChoices = { brands: string[]; kinds: string[]; colours: FilamentColour[] };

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

/** What a filament's fields pick from: the brands and colours filaments already use, and the kinds `kinds`. */
export async function listFilamentChoices(
	kinds: Entry[] | Promise<Entry[]>
): Promise<FilamentChoices> {
	const [entries, brands, colours] = await Promise.all([
		kinds,
		ApiError.unwrap(api.GET('/api/filaments/brands')),
		ApiError.unwrap(api.GET('/api/filaments/colours'))
	]);

	return {
		brands: brands.map((brand) => brand.name),
		kinds: entries.map((kind) => kind.name),
		colours
	};
}

/** A filament's name, such as « Extrudo PLA Matte Café », from its brand, its kind's name and its colour. */
export function filamentName({
	brand,
	kind,
	colour
}: Pick<FilamentForm, 'brand' | 'kind' | 'colour'>) {
	return [brand, kind, colour].filter(Boolean).join(' ');
}

/** A price per kilogram of filament, such as « 14,39 €/kg », or a dash without a price. */
export function kilogramPriceText(price: string | null) {
	return pricePerText(price, m.per_kilogram());
}

/** The fields of a filament as its form shows them, with the name of its kind. */
export function filamentForm(
	filament: components['schemas']['Filament'] = { brand: '', colour: '', shade: DEFAULT_SHADE },
	kind = ''
): FilamentForm {
	return {
		brand: filament.brand,
		kind,
		colour: filament.colour,
		shade: filament.shade,
		note: filament.note ?? ''
	};
}

/** The fields of a form as the API takes them, the kind by its name and a blank note cleared. */
export function filamentBody(form: FilamentForm): NewFilament {
	return {
		...form,
		kind: { name: form.kind },
		note: form.note.trim() === '' ? null : form.note
	};
}
