import Big from 'big.js';

import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';
import { exactly } from '#lib/format.js';
import { m } from '#lib/paraglide/messages.js';
import { getLocale } from '#lib/paraglide/runtime.js';

import {
	MICROMETRES_PER_MILLIMETRE,
	SECONDS_PER_HOUR,
	SECONDS_PER_MINUTE
} from '../machines/machines.js';

export type PrintedPiece = components['schemas']['PrintedPieceResponse'];
export type PrintedPieceVersion = components['schemas']['PrintedPieceVersionRecord'];
export type StoredFile = components['schemas']['FileRecord'];
export type PrintProfile = components['schemas']['PrintProfileRecord'];
export type PrintProfilePatch = components['schemas']['PrintProfilePatch'];
export type NewPrintProfile = components['schemas']['NewPrintProfile'];

/**
 * A print profile's fields as its row or dialog edits them, in the API's units: a nozzle diameter in µm, a time in
 * seconds and a mass in grams. An empty text, or no model, stands for a field left blank.
 */
export type ProfileForm = {
	machine_model_id: number | null;
	nozzle_diameter: string;
	printing_time: string;
	filament_mass: string;
	pieces_per_plate: string;
	quality: number;
};

/** The fields of a print profile its form edits. */
export const PROFILE_FIELDS = [
	'machine_model_id',
	'nozzle_diameter',
	'printing_time',
	'filament_mass',
	'pieces_per_plate',
	'quality'
] as const satisfies ReadonlyArray<keyof ProfileForm & keyof PrintProfilePatch>;

/** The units a profile's nozzle diameter, printing time and filament mass are entered in. */
export const profileUnits = {
	nozzle: () => [{ label: 'mm', factor: MICROMETRES_PER_MILLIMETRE }],
	time: () => [
		{ name: 'min', label: m.unit_minute(), factor: SECONDS_PER_MINUTE },
		{ name: 'h', label: m.unit_hour(), factor: SECONDS_PER_HOUR }
	],
	mass: () => [
		{ name: 'g', label: 'g', factor: 1 },
		{ name: 'kg', label: 'kg', factor: 1000 }
	]
};

/** A piece's reference and its version's description as its form edits them, an empty description standing for none. */
export type PieceForm = { reference: string; description: string };

/** A new piece as the creation dialog edits it, with the file of its first version when one is chosen. */
export type PieceDraft = PieceForm & { file: File | null };

/** Every printed piece, ordered by reference. */
export function listPieces() {
	return ApiError.unwrap(api.GET('/api/printed-pieces')).then((page) => page.records);
}

/** The reference of a piece and the description of its version `version` as its form shows them. */
export function pieceForm(reference: string, version: PrintedPieceVersion): PieceForm {
	return { reference, description: version.description ?? '' };
}

/** The description as the API takes it, a blank one cleared. */
export function pieceDescription(form: PieceForm) {
	return form.description.trim() === '' ? null : form.description;
}

/** A new profile's form: a 0.4 mm nozzle, one piece per plate and three stars, its model and figures to fill in. */
export function newProfileForm(): ProfileForm {
	return {
		machine_model_id: null,
		nozzle_diameter: '400',
		printing_time: '',
		filament_mass: '',
		pieces_per_plate: '1',
		quality: 3
	};
}

/** The profile's fields as its form edits them. */
export function profileForm(profile: PrintProfile): ProfileForm {
	return {
		machine_model_id: profile.machine_model_id,
		nozzle_diameter: profile.nozzle_diameter,
		printing_time: profile.printing_time,
		filament_mass: profile.filament_mass,
		pieces_per_plate: String(profile.pieces_per_plate),
		quality: profile.quality
	};
}

/** Whether the form has every field a profile needs. */
export function profileReady(form: ProfileForm) {
	return Boolean(
		form.machine_model_id &&
		form.nozzle_diameter &&
		form.printing_time &&
		form.filament_mass &&
		form.pieces_per_plate
	);
}

/** The `fields` of the form as the API takes them. */
export function profileBody(form: ProfileForm, fields: readonly (typeof PROFILE_FIELDS)[number][]) {
	const body: PrintProfilePatch = {};

	for (const field of fields) {
		if (field === 'machine_model_id' && form.machine_model_id) {
			body.machine_model_id = form.machine_model_id;
		}
		if (field === 'nozzle_diameter') body.nozzle_diameter = form.nozzle_diameter;
		if (field === 'printing_time') body.printing_time = form.printing_time;
		if (field === 'filament_mass') body.filament_mass = form.filament_mass;
		if (field === 'pieces_per_plate') body.pieces_per_plate = Number(form.pieces_per_plate);
		if (field === 'quality') body.quality = form.quality;
	}

	return body;
}

/** The print profiles of the version `version` of the piece `id`, by machine model and nozzle diameter. */
export function listProfiles(id: number, version: number) {
	return ApiError.unwrap(
		api.GET('/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}/profiles', {
			params: { path: { printed_piece_id: id, printed_piece_version_id: version } }
		})
	);
}

/** Adds the profile to the version `version` of the piece `id`; resolves to it as saved. */
export function addProfile(id: number, version: number, form: ProfileForm) {
	return ApiError.unwrap(
		api.POST(
			'/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}/profiles',
			{
				params: { path: { printed_piece_id: id, printed_piece_version_id: version } },
				body: profileBody(form, PROFILE_FIELDS) as NewPrintProfile
			}
		)
	);
}

/** Saves the fields of `patch` on the profile `profile` of the version `version` of the piece `id`. */
export function changeProfile(
	id: number,
	version: number,
	profile: number,
	patch: PrintProfilePatch
) {
	return ApiError.unwrap(
		api.PATCH(
			'/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}/profiles/{print_profile_id}',
			{
				params: {
					path: {
						printed_piece_id: id,
						printed_piece_version_id: version,
						print_profile_id: profile
					}
				},
				body: patch
			}
		)
	);
}

/** Deletes the profile `profile` of the version `version` of the piece `id` for good. */
export function deleteProfile(id: number, version: number, profile: number) {
	return ApiError.unwrap(
		api.DELETE(
			'/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}/profiles/{print_profile_id}',
			{
				params: {
					path: {
						printed_piece_id: id,
						printed_piece_version_id: version,
						print_profile_id: profile
					}
				}
			}
		)
	);
}

/** A printing time in seconds for display, rounded to the minute, such as « 1 h 24 » or « 45 min ». */
export function durationText(seconds: string) {
	const minutes = new Big(seconds).div(SECONDS_PER_MINUTE).round(0, Big.roundHalfUp).toNumber();
	const hours = Math.floor(minutes / 60);
	const rest = String(minutes % 60).padStart(2, '0');

	return hours ? `${hours} h ${rest}` : `${minutes} min`;
}

/** A filament mass in grams for display, such as « 70 g ». */
export function massText(grams: string) {
	return exactly(new Intl.NumberFormat(getLocale(), { style: 'unit', unit: 'gram' }), grams);
}

/** Stores the file; resolves to it as stored. */
export function uploadFile(file: File) {
	return ApiError.unwrap(api.POST('/api/files', fileForm(file)));
}

/** Stores `file` as the file of the version `version` of the piece `id`; resolves to the version as saved. */
export async function attachFile(id: number, version: number, file: File) {
	const stored = await uploadFile(file);

	return ApiError.unwrap(
		api.PATCH('/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}', {
			params: { path: { printed_piece_id: id, printed_piece_version_id: version } },
			body: { file_id: stored.id }
		})
	);
}

/** Replaces the content and name of the stored file `id` with `file`; resolves to it as replaced. */
export function replaceFile(id: number, file: File) {
	return ApiError.unwrap(
		api.PUT('/api/files/{file_id}/content', {
			params: { path: { file_id: id } },
			...fileForm(file)
		})
	);
}

/** The stored file `id`, without its content. */
export function readFile(id: number) {
	return ApiError.unwrap(api.GET('/api/files/{file_id}', { params: { path: { file_id: id } } }));
}

/** Where the content of the stored file `id` downloads from, under the name it was stored with. */
export function fileContent(id: number) {
	return `/api/files/${id}/content`;
}

/** The request options sending `file` as the multipart form the file routes take. */
function fileForm(file: File) {
	return {
		// The schema describes the binary field as a string.
		body: { file: file as unknown as string },
		bodySerializer: () => {
			const form = new FormData();

			form.append('file', file);

			return form;
		}
	};
}
