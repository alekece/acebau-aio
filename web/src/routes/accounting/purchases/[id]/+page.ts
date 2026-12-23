import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ params }) => {
	const id = Number(params.id);
	if (!Number.isSafeInteger(id) || id < 1) return { error: new ApiError('not_found') };

	try {
		const detail = await ApiError.unwrap(
			api.GET('/api/purchases/{purchase_id}', { params: { path: { purchase_id: id } } })
		);
		return { detail };
	} catch (error) {
		return { error };
	}
};
