import createClient from 'openapi-fetch';

import type { paths } from './schema';

/** Typed client of the Acebau API, generated from its OpenAPI document. */
export const api = createClient<paths>();
