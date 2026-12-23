import Big from 'big.js';

import { resolve } from '$app/paths';
import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';
import { exactly } from '#lib/format.js';
import { m } from '#lib/paraglide/messages.js';
import { getLocale } from '#lib/paraglide/runtime.js';

export type FileRecord = components['schemas']['FileRecord'];
export type FileDetail = components['schemas']['FileDetail'];
export type LibraryEntry = components['schemas']['LibraryEntry'];
export type FileField = components['schemas']['FileField'];
export type FileType = components['schemas']['FileType'];
export type FilePatch = components['schemas']['FilePatch'];
export type FileUse = components['schemas']['FileUse'];

/** The document parser's default PDF preview size limit, in bytes. */
export const PDF_PREVIEW_LIMIT = 16 * 1024 * 1024;

export function encodeOriginal(file: File) {
	return new Promise<components['schemas']['JsonFile']>((resolve, reject) => {
		const reader = new FileReader();
		reader.onload = () =>
			resolve({ name: file.name, content: (reader.result as string).split(',')[1] });
		reader.onerror = reject;
		reader.readAsDataURL(file);
	});
}

export const FILE_TYPES: readonly FileType[] = ['model', 'image', 'file'];

/** The formats a field's file system picker offers, as a file input accepts them. */
export const FILE_FIELD_ACCEPT: Record<FileField, string | undefined> = {
	printed_model: '.3mf',
	assembled_model: '.3mf,.step,.stp,.stl',
	photo: 'image/*',
	attachment: undefined
};

/** The library classification a file imported for a field receives. */
export const FILE_FIELD_TYPE: Record<FileField, FileType> = {
	printed_model: 'model',
	assembled_model: 'model',
	photo: 'image',
	attachment: 'file'
};

const IMAGE_EXTENSIONS = new Set([
	'png',
	'jpg',
	'jpeg',
	'gif',
	'webp',
	'svg',
	'bmp',
	'tif',
	'tiff',
	'avif',
	'heic'
]);

const typeLabels: Record<FileType, () => string> = {
	model: m.file_library_type_model,
	image: m.file_library_type_image,
	file: m.file_library_type_file
};

const useLabels: Record<FileUse['kind'], () => string> = {
	printed_piece_model: m.file_library_use_piece,
	product_model: m.file_library_use_model,
	product_attachment: m.file_library_use_attachment,
	variant_photo: m.file_library_use_photo
};

/** The translated label of a file's library classification. */
export function fileTypeLabel(type: FileType) {
	return typeLabels[type]();
}

/** What a file use is, such as the 3D model of a product. */
export function fileUseLabel(kind: FileUse['kind']) {
	return useLabels[kind]();
}

/** The address of the page of the entity holding a file. */
export function fileUseHref(use: FileUse) {
	switch (use.kind) {
		case 'printed_piece_model':
			return resolve('/components/[kind]/[index]', {
				kind: 'pieces',
				index: String(use.printed_piece_id)
			});
		case 'product_model':
		case 'product_attachment':
			return resolve('/products/[id]', { id: String(use.product_id) });
		case 'variant_photo':
			return resolve('/products/[id]/versions/[version]/variants/[variant]', {
				id: String(use.product_id),
				version: String(use.product_version_id),
				variant: String(use.product_variant_id)
			});
	}
}

/** A stable key identifying one use row in a list or table. */
export function fileUseKey(use: FileUse) {
	switch (use.kind) {
		case 'printed_piece_model':
			return `${use.kind}:${use.printed_piece_version_id}`;
		case 'product_model':
		case 'product_attachment':
			return `${use.kind}:${use.product_version_id}`;
		case 'variant_photo':
			return `${use.kind}:${use.product_variant_id}`;
	}
}

/** Whether an upload's original extension is a displayable image format. */
export function isImageExtension(extension: string | null | undefined) {
	return Boolean(extension && IMAGE_EXTENSIONS.has(extension.toLowerCase()));
}

/** Where the content of the stored file `id` downloads from, under its library name. */
export function fileContent(id: number) {
	return `/api/files/${id}/content`;
}

/** The preview URL of a library file when it is an available image, otherwise empty. */
export function previewOf(
	file: Pick<FileRecord, 'id' | 'extension'> & { missing_content: boolean }
) {
	return !file.missing_content && isImageExtension(file.extension) ? fileContent(file.id) : '';
}

/** Formats an exact byte count in B, kB or MB in the interface's language. */
export function formatFileSize(size: string | Big) {
	const bytes = size instanceof Big ? size : new Big(size);
	const [divisor, unit] = bytes.gte(1_000_000)
		? [1_000_000, 'megabyte']
		: bytes.gte(1_000)
			? [1_000, 'kilobyte']
			: [1, 'byte'];

	return exactly(
		new Intl.NumberFormat(getLocale(), {
			style: 'unit',
			unit,
			maximumFractionDigits: 2
		}),
		bytes.div(divisor)
	);
}

/** Formats an RFC 3339 timestamp as a short localized date. */
export function formatDate(iso: string) {
	return new Intl.DateTimeFormat(getLocale(), { dateStyle: 'short' }).format(new Date(iso));
}

/** Whether a file matches the name search and optional type filter. */
export function matchesFile(
	file: Pick<FileRecord, 'name' | 'file_type'>,
	query: string,
	type: FileType | ''
) {
	const search = query.trim().toLowerCase();

	return (
		(!search || file.name.toLowerCase().includes(search)) && (!type || file.file_type === type)
	);
}

/** Every file in the library, or those available and compatible with `field`, with use counts and content/duplicate status. */
export function listFiles(field?: FileField) {
	return ApiError.unwrap(
		api.GET('/api/files', field ? { params: { query: { field } } } : undefined)
	);
}

/** Reads one file's metadata and content availability. */
export function getFile(id: number) {
	return ApiError.unwrap(api.GET('/api/files/{file_id}', { params: { path: { file_id: id } } }));
}

/** Lists every entity holding the file `id` and what it uses it as. */
export function listFileUses(id: number) {
	return ApiError.unwrap(
		api.GET('/api/files/{file_id}/uses', { params: { path: { file_id: id } } })
	);
}

/** Changes a file's name or library classification. */
export function patchFile(id: number, patch: FilePatch) {
	return ApiError.unwrap(
		api.PATCH('/api/files/{file_id}', {
			params: { path: { file_id: id } },
			body: patch
		})
	);
}

/** Deletes a file from the library and detaches it from every entity using it. */
export function deleteFile(id: number) {
	return ApiError.unwrap(api.DELETE('/api/files/{file_id}', { params: { path: { file_id: id } } }));
}

/** Uploads `file` to the library, with an optional classification supplied by the importing field. */
export function importFile(file: File, fileType?: FileType) {
	return ApiError.unwrap(
		api.POST('/api/files', {
			params: fileType ? { query: { file_type: fileType } } : undefined,
			...fileUpload(file)
		})
	);
}

export function fileUpload(file: File) {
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
