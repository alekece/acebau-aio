import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';

export type ListKind = components['schemas']['ListKind'];
export type ListSummary = components['schemas']['ListSummary'];
export type ListValue = components['schemas']['ListValueResponse'];
export type NewListValue = components['schemas']['NewListValue'];
export type ListValuePatch = components['schemas']['ListValuePatch'];

/** The lists whose values have a code for SKUs. */
export const CODED_KINDS: ReadonlySet<ListKind> = new Set(['collection', 'product_category']);

/** Every list, with how many values it holds. */
export function listLists() {
	return ApiError.unwrap(api.GET('/api/lists'));
}

/** Every value of a list. */
export function listValues(kind: ListKind) {
	const request = api.GET('/api/lists/{kind}', { params: { path: { kind } } });

	return ApiError.unwrap(request).then((page) => page.records);
}

export function addValue(kind: ListKind, body: NewListValue) {
	return ApiError.unwrap(api.POST('/api/lists/{kind}', { params: { path: { kind } }, body }));
}

export function changeValue(kind: ListKind, id: number, body: ListValuePatch) {
	const request = api.PATCH('/api/lists/{kind}/{id}', { params: { path: { kind, id } }, body });

	return ApiError.unwrap(request);
}

/** The names of the items using a value. */
export function valueUses(kind: ListKind, id: number) {
	const request = api.GET('/api/lists/{kind}/{id}/uses', { params: { path: { kind, id } } });

	return ApiError.unwrap(request).then((uses) => uses.map((use) => use.name));
}

export function deleteValue(kind: ListKind, id: number) {
	return ApiError.unwrap(api.DELETE('/api/lists/{kind}/{id}', { params: { path: { kind, id } } }));
}
