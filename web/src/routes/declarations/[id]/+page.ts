import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ params }) => {
	const id = Number(params.id);
	if (!Number.isSafeInteger(id) || id < 1) return { error: new ApiError('not_found') };

	try {
		const detail = await ApiError.unwrap(
			api.GET('/api/declarations/{id}', { params: { path: { id } } })
		);
		if (detail.declaration.authority === 'tva') {
			const ca3 = await ApiError.unwrap(
				api.GET('/api/declarations/{id}/ca3', { params: { path: { id } } })
			);
			return { detail, ca3 };
		}
		return { detail };
	} catch (error) {
		return { error };
	}
};
