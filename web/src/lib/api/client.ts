import createClient from 'openapi-fetch';

import { getLocale } from '#lib/paraglide/runtime.js';
import type { paths } from './schema';

/** Typed client of the Acebau API, generated from its OpenAPI document. */
export const api = createClient<paths>();

const exportsWithLanguage = new Set<string>([
	'/api/receipts/export',
	'/api/purchases/export',
	'/api/purchases/evidence'
] satisfies (keyof paths)[]);

api.use({
	onRequest({ request, schemaPath }) {
		if (!exportsWithLanguage.has(schemaPath)) return;

		const url = new URL(request.url);
		if (url.searchParams.has('language')) return;

		url.searchParams.set('language', getLocale());
		return new Request(url, request);
	}
});
