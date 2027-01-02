import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components, operations } from '#lib/api/schema.js';
import { m } from '#lib/paraglide/messages.js';
import { listStock } from './stock.svelte.js';

export type Severity = components['schemas']['DefectSeverity'];
export type Defect = components['schemas']['StockDefectRecord'];

export const severities = {
	minor: m.stock_minor,
	moderate: m.stock_moderate,
	major: m.stock_major
} satisfies Record<Severity, () => string>;

export const severityOrder = Object.keys(severities) as Severity[];

export type DefectQuery = NonNullable<operations['list_stock_defects']['parameters']['query']>;

export function readDefects(query: DefectQuery, signal?: AbortSignal) {
	return ApiError.unwrap(api.GET('/api/stock/defects', { params: { query }, signal }));
}

export async function listDefects(environment_id: number, filter: string) {
	const { groups } = await listStock('products', environment_id);
	const group = groups.find((entry) => entry.key === filter);
	if (!group && filter !== 'all') throw new ApiError('not_found');
	const variants = (group ? [group] : groups).flatMap((entry) => entry.items);
	const query = {
		environment_id,
		product_id: group ? Number(group.key.slice('product:'.length)) : undefined
	};
	const defects = await readDefects(query);
	return { query, group, variants, defects };
}
