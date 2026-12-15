import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';

export type PrintedPiece = components['schemas']['PrintedPieceResponse'];
export type PrintedPieceVersion = components['schemas']['PrintedPieceVersionRecord'];
export type StoredFile = components['schemas']['FileRecord'];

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
