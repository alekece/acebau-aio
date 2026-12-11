import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';

export type VocabularyKind = components['schemas']['VocabularyKind'];
export type VocabularySummary = components['schemas']['VocabularySummary'];
export type Term = components['schemas']['TermResponse'];
export type NewTerm = components['schemas']['NewTerm'];
export type TermPatch = components['schemas']['TermPatch'];

/** The vocabularies whose terms have a code for SKUs. */
export const CODED_KINDS: ReadonlySet<VocabularyKind> = new Set(['collection', 'product_category']);

/** Every vocabulary, with how many terms it holds. */
export function listVocabularies() {
	return ApiError.unwrap(api.GET('/api/vocabularies'));
}

/** Every term of a vocabulary. */
export function listTerms(kind: VocabularyKind) {
	const request = api.GET('/api/vocabularies/{kind}/terms', { params: { path: { kind } } });

	return ApiError.unwrap(request).then((page) => page.records);
}

export function addTerm(kind: VocabularyKind, body: NewTerm) {
	return ApiError.unwrap(
		api.POST('/api/vocabularies/{kind}/terms', { params: { path: { kind } }, body })
	);
}

export function changeTerm(kind: VocabularyKind, id: number, body: TermPatch) {
	const request = api.PATCH('/api/vocabularies/{kind}/terms/{id}', {
		params: { path: { kind, id } },
		body
	});

	return ApiError.unwrap(request);
}

/** The names of the items using a term. */
export function termUses(kind: VocabularyKind, id: number) {
	const request = api.GET('/api/vocabularies/{kind}/terms/{id}/uses', {
		params: { path: { kind, id } }
	});

	return ApiError.unwrap(request).then((uses) => uses.map((use) => use.name));
}

export function deleteTerm(kind: VocabularyKind, id: number) {
	return ApiError.unwrap(
		api.DELETE('/api/vocabularies/{kind}/terms/{id}', { params: { path: { kind, id } } })
	);
}
