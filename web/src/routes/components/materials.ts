import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';
import { m } from '#lib/paraglide/messages.js';

export type Material = components['schemas']['MaterialResponse'];
export type NewMaterial = components['schemas']['NewMaterial'];
export type MaterialPatch = components['schemas']['MaterialPatch'];
export type MaterialKind = components['schemas']['MaterialKind'];

/** A material's fields as its form edits them, an empty note standing for none. */
export type MaterialForm = Required<Pick<NewMaterial, 'name' | 'unit' | 'kind'>> & { note: string };

export const MATERIAL_FIELDS = ['name', 'unit', 'kind', 'note'] as const satisfies ReadonlyArray<
	keyof MaterialForm
>;

/** What a material is used for, as the kind select shows it. */
export const kinds: Record<MaterialKind, () => string> = {
	component: m.material_kind_component,
	packaging: m.material_kind_packaging
};

/** Every material, ordered by name. */
export function listMaterials() {
	return ApiError.unwrap(api.GET('/api/materials')).then((page) => page.records);
}

/** The fields of a material as its form shows them. */
export function materialForm(material: components['schemas']['Material']): MaterialForm {
	return {
		name: material.name,
		unit: material.unit,
		kind: material.kind,
		note: material.note ?? ''
	};
}

/** The fields of a form as the API takes them, a blank note cleared. */
export function materialBody(form: MaterialForm): NewMaterial {
	return { ...form, note: form.note.trim() === '' ? null : form.note };
}
