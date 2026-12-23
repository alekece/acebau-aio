import createClient from 'openapi-fetch';

import { getLocale } from '#lib/paraglide/runtime.js';
import type { paths } from './schema';

/** Typed client of the Acebau API, generated from its OpenAPI document. */
export const api = createClient<paths>();

api.use({
	onRequest({ request }) {
		request.headers.set('Accept-Language', getLocale());
	}
});
