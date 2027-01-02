import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';
import { m } from '#lib/paraglide/messages.js';
import { labels, listStock, type StockItem, type Tab } from './stock.svelte.js';

export type Batch = components['schemas']['StockBatch'];
export type Operation = Batch['operation'];
export type Effect = components['schemas']['StockEffect'];

export const operations = {
	count: m.stock_count,
	receipt: m.stock_receipt,
	withdraw: m.stock_withdraw,
	reserve: m.stock_reserve,
	release: m.stock_release,
	transfer: m.stock_transfer,
	reset: m.stock_reset_record,
	defect_reported: m.stock_defect_reported,
	defect_updated: m.stock_defect_updated,
	defect_removed: m.stock_defect_removed,
	sale: m.stock_sale
} satisfies Record<components['schemas']['StockMovementRecord']['operation'], () => string>;

export function reference({ kind, id, filament_id }: StockItem) {
	return { kind, id, filament_id };
}

export function key(item: StockItem) {
	return [item.kind, item.id, item.filament_id].join('/');
}

export function nameOf(item: StockItem) {
	return [item.name, item.sku].filter(Boolean).join(' · ');
}

export async function catalogue(environment: number) {
	const lists = await Promise.all(
		(Object.keys(labels) as Tab[]).map(async (tab) => {
			const { groups } = await listStock(tab, environment);
			return groups.flatMap((group) =>
				group.items.map((item) => [key(item), { item, tab }] as const)
			);
		})
	);
	return Object.fromEntries(lists.flat());
}

export function preview(environment_id: number, body: Batch, signal: AbortSignal) {
	return ApiError.unwrap(
		api.POST('/api/stock/movements/preview', {
			params: { query: { environment_id } },
			body,
			signal
		})
	);
}

export function record(environment_id: number, body: Batch) {
	return ApiError.unwrap(
		api.POST('/api/stock/movements', {
			params: { query: { environment_id } },
			body
		})
	);
}
