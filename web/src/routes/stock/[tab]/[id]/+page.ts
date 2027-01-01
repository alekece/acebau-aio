import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import { settled } from '#lib/autosave.svelte.js';
import { kinds, listStock, stockResource, type Tab } from '../../stock.svelte.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ params, url, parent }) => {
	const tab = params.tab as Tab;
	const { environments, error } = await parent();
	const requested = url.searchParams.get('environment');
	const environment =
		requested === null && environments.length === 1
			? environments[0]
			: environments.find((entry) => entry.id === Number(requested));
	if (error || !Object.hasOwn(kinds, tab) || !environment)
		return { error: error ?? new ApiError('not_found') };

	const query = url.searchParams;
	try {
		if (params.id === 'group') {
			const list = await listStock(tab, environment.id);
			const group = list.groups.find((entry) => entry.key === query.get('group'));
			if (!group) throw new ApiError('not_found');
			return { tab, environment, list, group };
		}

		const id = Number(params.id);
		if (!Number.isSafeInteger(id) || id < 1) throw new ApiError('not_found');
		await settled(stockResource);
		if (tab === 'products') await settled('/api/settings');
		const path = { kind: kinds[tab], id };
		const filament_id = query.has('filament') ? Number(query.get('filament')) : undefined;
		const reference = { path, query: { environment_id: environment.id, filament_id } };
		const detail = await ApiError.unwrap(api.GET('/api/stock/{kind}/{id}', { params: reference }));
		return { tab, environment, detail, reference };
	} catch (error) {
		return { tab, error };
	}
};
