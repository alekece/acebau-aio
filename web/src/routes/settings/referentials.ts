import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';

export type Referential = components['schemas']['ReferentialResponse'];
export type BuiltinReferential = components['schemas']['BuiltinReferential'];
export type NewReferential = components['schemas']['NewReferential'];
export type Entry = components['schemas']['ReferentialEntryResponse'];
export type NewEntry = components['schemas']['NewReferentialEntryRequest'];
export type EntryPatch = components['schemas']['ReferentialEntryPatch'];
/** An item using an entry or an attribute, such as a product of a collection. */
export type EntryUse = components['schemas']['ReferentialEntryUse'];

/** A built-in referential, which the interface names. */
export type Builtin = Extract<Referential, { builtin: unknown }>;
/** The shapes a referential the user creates can take. */
export type UserShape = Exclude<NewReferential['shape'], 'plain'>;

/** A referential the user created, such as Couleur. */
export type UserReferential = Extract<Referential, { name: unknown }> & { shape: UserShape };

/** Every referential, the built-in ones first, each with how many entries it holds. */
export function listReferentials() {
	return ApiError.unwrap(api.GET('/api/referentials'));
}

export function addReferential(body: NewReferential) {
	return ApiError.unwrap(api.POST('/api/referentials', { body }));
}

export function renameReferential(id: number, name: string) {
	const request = api.PATCH('/api/referentials/{referential_id}', {
		params: { path: { referential_id: id } },
		body: { name }
	});

	return ApiError.unwrap(request);
}

export function deleteReferential(id: number) {
	return ApiError.unwrap(
		api.DELETE('/api/referentials/{referential_id}', { params: { path: { referential_id: id } } })
	);
}

/** The entries of a referential, in their order. */
export function listEntries(id: number) {
	return ApiError.unwrap(
		api.GET('/api/referentials/{referential_id}/entries', {
			params: { path: { referential_id: id } }
		})
	);
}

/** The entries of the built-in referential `builtin`, in their order. */
export async function listBuiltinEntries(builtin: BuiltinReferential) {
	const referentials = await listReferentials();
	const referential = referentials.find((item) => 'builtin' in item && item.builtin === builtin)!;

	return listEntries(referential.id);
}

export function addEntry(id: number, body: NewEntry) {
	const request = api.POST('/api/referentials/{referential_id}/entries', {
		params: { path: { referential_id: id } },
		body
	});

	return ApiError.unwrap(request);
}

export function changeEntry(id: number, entryId: number, body: EntryPatch) {
	const request = api.PATCH('/api/referentials/{referential_id}/entries/{referential_entry_id}', {
		params: { path: { referential_id: id, referential_entry_id: entryId } },
		body
	});

	return ApiError.unwrap(request);
}

/** The items using an entry, by kind then name. */
export function entryUses(id: number, entryId: number) {
	const request = api.GET(
		'/api/referentials/{referential_id}/entries/{referential_entry_id}/uses',
		{
			params: { path: { referential_id: id, referential_entry_id: entryId } }
		}
	);

	return ApiError.unwrap(request);
}

/** The names of the items using an attribute: the options of product versions and the variants taking its values. */
export function referentialUses(id: number) {
	const request = api.GET('/api/referentials/{referential_id}/uses', {
		params: { path: { referential_id: id } }
	});

	return ApiError.unwrap(request).then((uses) => uses.map((use) => use.name));
}

/** Deletes an entry; the items using a term move to the term `replacementId`, required when some do. */
export function deleteEntry(id: number, entryId: number, replacementId?: number) {
	const request = api.DELETE('/api/referentials/{referential_id}/entries/{referential_entry_id}', {
		params: {
			path: { referential_id: id, referential_entry_id: entryId },
			query: { replacement_id: replacementId }
		}
	});

	return ApiError.unwrap(request);
}

/** A shade, `#rrggbb`, as the colour input shows it: `rgb(r g b)`. */
export function shadeToRgb(shade: string) {
	const [red, green, blue] = [1, 3, 5].map((at) => parseInt(shade.slice(at, at + 2), 16));

	return `rgb(${red} ${green} ${blue})`;
}

/** A colour as the colour input gives it, `rgb(r g b)`, as the shade the API stores: `#rrggbb`. */
export function rgbToShade(rgb: string) {
	const channels = rgb.match(/\d+/g)?.slice(0, 3).map(Number) ?? [0, 0, 0];

	return `#${channels.map((channel) => channel.toString(16).padStart(2, '0')).join('')}`;
}
