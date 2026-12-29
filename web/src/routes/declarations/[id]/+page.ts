import { readReturn } from '../declarations.js';
import { ApiError } from '#lib/api/errors.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ params }) => {
	const id = Number(params.id);
	if (!Number.isSafeInteger(id) || id < 1) return { error: new ApiError('not_found') };

	try {
		return await readReturn(id);
	} catch (error) {
		return { error };
	}
};
