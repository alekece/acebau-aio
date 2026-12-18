import { resolve } from '$app/paths';
import { m } from '#lib/paraglide/messages.js';
import { getLocale } from '#lib/paraglide/runtime.js';

/** Prototype data of the file library; nothing is saved and a reload restores it. */
export type LibraryFile = {
	id: number;
	name: string;
	size: number;
	added: Date;
	content: string | null;
	preview?: string;
	mime?: string;
	kind: string;
};

export type FileUse = {
	id: 'piece' | 'model' | 'attachment' | 'photo';
	entity: string;
	/** The page of the entity using the file. */
	href: string;
	file: number | null;
};

export const models = ['3MF', 'STEP', 'STP', 'STL'];
export const images = ['AVIF', 'GIF', 'HEIC', 'JPEG', 'JPG', 'PNG', 'SVG', 'WEBP'];

/** What a use is, such as the 3D model of a product. */
export const useLabels = {
	piece: m.file_library_use_piece,
	model: m.file_library_use_model,
	attachment: m.file_library_use_attachment,
	photo: m.file_library_use_photo
};

/** The file types a field's file system picker shows, as a file input accepts them. */
export const accepts: Record<FileUse['id'], string | undefined> = {
	piece: '.3mf',
	model: '.3mf,.step,.stp,.stl',
	attachment: undefined,
	photo: 'image/*'
};

/** The type a file imported for a field gets. */
export const fieldTypes: Record<FileUse['id'], string> = {
	piece: 'Modèle 3D',
	model: 'Modèle 3D',
	attachment: 'Fichier',
	photo: 'Image'
};

export const day = new Intl.DateTimeFormat(getLocale(), { dateStyle: 'short' });

export function formatSize(bytes: number) {
	const [divisor, unit] =
		bytes >= 1e6 ? [1e6, 'megabyte'] : bytes >= 1e3 ? [1e3, 'kilobyte'] : [1, 'byte'];

	return new Intl.NumberFormat(getLocale(), {
		style: 'unit',
		unit,
		maximumFractionDigits: 2
	}).format(bytes / divisor);
}

export const extension = (file: LibraryFile) =>
	file.name.includes('.') ? (file.name.split('.').at(-1)?.toUpperCase() ?? '') : m.product_file();

export const isImage = (file: LibraryFile) =>
	file.mime?.startsWith('image/') || images.includes(extension(file));

export const matches = (file: LibraryFile, filter: string, type: string) =>
	file.name.toLowerCase().includes(filter.trim().toLowerCase()) && (!type || file.kind === type);

/** Whether the file fits the field; attachments take any format. */
export function compatible(file: LibraryFile, field?: FileUse['id']) {
	switch (field) {
		case 'piece':
			return extension(file) === '3MF';
		case 'model':
			return models.includes(extension(file));
		case 'photo':
			return isImage(file);
		default:
			return true;
	}
}

class FileLibrary {
	types = $state(['Modèle 3D', 'Image', 'Fichier']);

	files: LibraryFile[] = $state([
		{
			id: 1,
			kind: 'Modèle 3D',
			added: new Date(2026, 11, 18),
			name: 'ondra-socle-l.3mf',
			size: 2340000,
			content: 'socle',
			preview: '/samples/file-library/socle.png'
		},
		{
			id: 2,
			kind: 'Modèle 3D',
			added: new Date(2026, 11, 17),
			name: 'lampe-ondra-mira.step',
			size: 8510000,
			content: 'mira',
			preview: '/samples/file-library/modele.png'
		},
		{
			id: 3,
			kind: 'Image',
			added: new Date(2026, 11, 16),
			name: 'mira-cafe.jpg',
			size: 3670000,
			content: 'photo',
			preview: '/samples/file-library/mira.png'
		},
		{
			id: 4,
			kind: 'Fichier',
			added: new Date(2026, 11, 15),
			name: 'notice-ondra.pdf',
			size: 1450000,
			content: 'notice'
		},
		{
			id: 5,
			kind: 'Modèle 3D',
			added: new Date(2026, 11, 14),
			name: 'ondra-socle-l-copie.3mf',
			size: 2340000,
			content: 'socle',
			preview: '/samples/file-library/socle.png'
		},
		{
			id: 6,
			kind: 'Modèle 3D',
			added: new Date(2026, 11, 13),
			name: 'abat-jour-mira.stl',
			size: 6120000,
			content: 'abat-jour',
			preview: '/samples/file-library/modele.png'
		},
		{
			id: 7,
			kind: 'Fichier',
			added: new Date(2026, 11, 12),
			name: 'etiquette-ondra.pdf',
			size: 420000,
			content: 'etiquette'
		},
		{
			id: 8,
			kind: 'Modèle 3D',
			added: new Date(2026, 11, 11),
			name: 'ancien-socle.3mf',
			size: 0,
			content: null
		}
	]);

	uses: FileUse[] = $state([
		{
			id: 'piece',
			entity: 'ONDRA-SOCLE-L · v1',
			href: resolve('/components/[kind]/[index]', { kind: 'pieces', index: '1' }),
			file: 1
		},
		{
			id: 'model',
			entity: 'Lampe Ondra Mira · v2',
			href: resolve('/products/[id]', { id: '1' }),
			file: 2
		},
		{
			id: 'attachment',
			entity: 'Lampe Ondra Mira · v2',
			href: resolve('/products/[id]', { id: '1' }),
			file: 4
		},
		...Array.from({ length: 12 }, (_, index) => ({
			id: 'photo' as const,
			entity: 'OND-LAM-M-' + String(index + 1).padStart(2, '0'),
			href: resolve('/products/[id]/versions/[version]/variants/[variant]', {
				id: '1',
				version: '1',
				variant: '1'
			}),
			file: 3
		}))
	]);

	#nextId = 9;

	get total() {
		return this.files.reduce((sum, file) => sum + file.size, 0);
	}

	find(id: number) {
		return this.files.find((file) => file.id === id);
	}

	usesOf(file: LibraryFile) {
		return this.uses.filter((use) => use.file === file.id);
	}

	useCount(file: LibraryFile) {
		return new Set(this.usesOf(file).map((use) => use.entity)).size;
	}

	isDuplicate(file: LibraryFile) {
		return (
			file.content !== null &&
			this.files.some((other) => other.id !== file.id && other.content === file.content)
		);
	}

	/**
	 * Adds a file, whose content is identified by its hash. It gets the type of the field it is imported for, or
	 * without one, the type its format suggests.
	 */
	async add(blob: File, field?: FileUse['id']) {
		const format = blob.name.split('.').at(-1)?.toUpperCase() ?? '';
		const kind = field
			? fieldTypes[field]
			: models.includes(format)
				? fieldTypes.model
				: blob.type.startsWith('image/') || images.includes(format)
					? fieldTypes.photo
					: fieldTypes.attachment;

		const hash = new Uint8Array(await crypto.subtle.digest('SHA-256', await blob.arrayBuffer()));
		const file: LibraryFile = {
			id: this.#nextId++,
			name: blob.name,
			kind,
			size: blob.size,
			added: new Date(),
			mime: blob.type,
			content: Array.from(hash, (byte) => byte.toString(16).padStart(2, '0')).join('')
		};

		if (blob.type.startsWith('image/')) file.preview = URL.createObjectURL(blob);
		this.files = [file, ...this.files];

		return file;
	}

	/** Deletes a file; what used it loses the link. */
	remove(file: LibraryFile) {
		for (const use of this.usesOf(file)) use.file = null;
		if (file.preview?.startsWith('blob:')) URL.revokeObjectURL(file.preview);
		this.files = this.files.filter((item) => item.id !== file.id);
	}
}

export const library = new FileLibrary();
