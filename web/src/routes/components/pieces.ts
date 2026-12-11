import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';

export type PrintedPiece = components['schemas']['PrintedPieceRecord'];
export type PrintedPieceVersion = components['schemas']['PrintedPieceVersion'];
export type StoredFile = components['schemas']['FileRecord'];

/** A piece's fields as its form edits them, an empty description standing for none. */
export type PieceForm = { reference: string; description: string };

/** A new piece as the creation dialog edits it, with the file of its first version when one is chosen. */
export type PieceDraft = PieceForm & { file: File | null };

/** Every printed piece, ordered by reference. */
export function listPieces() {
	return ApiError.unwrap(api.GET('/api/printed-pieces')).then((page) => page.records);
}

/** The fields of a piece as its form shows them. */
export function pieceForm(piece: Pick<PrintedPiece, 'reference' | 'description'>): PieceForm {
	return { reference: piece.reference, description: piece.description ?? '' };
}

/** The description as the API takes it, a blank one cleared. */
export function pieceDescription(form: PieceForm) {
	return form.description.trim() === '' ? null : form.description;
}

/** Stores the file; resolves to it as stored. */
export function uploadFile(file: File) {
	return ApiError.unwrap(api.POST('/api/files', fileForm(file)));
}

/** Stores `file` and adds it to the piece `id` as its next version, which becomes current; resolves to the version. */
export async function addVersion(id: number, file: File) {
	const stored = await uploadFile(file);

	return ApiError.unwrap(
		api.POST('/api/printed-pieces/{id}/versions', {
			params: { path: { id } },
			body: { file_id: stored.id }
		})
	);
}

/** Replaces the content and name of the stored file `id` with `file`; resolves to it as replaced. */
export function replaceFile(id: number, file: File) {
	return ApiError.unwrap(
		api.PUT('/api/files/{id}/content', { params: { path: { id } }, ...fileForm(file) })
	);
}

/** The stored file `id`, without its content. */
export function readFile(id: number) {
	return ApiError.unwrap(api.GET('/api/files/{id}', { params: { path: { id } } }));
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
