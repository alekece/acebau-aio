import Big from 'big.js';

import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';
import { settled } from '#lib/autosave.svelte.js';
import { exactly } from '#lib/format.js';
import { m } from '#lib/paraglide/messages.js';
import { getLocale } from '#lib/paraglide/runtime.js';

export type StockItem = components['schemas']['StockItem'];
export type StockGroup = components['schemas']['StockGroup'];
export type StockList = components['schemas']['StockList'];

export const labels = {
	filaments: m.components_tab_filaments,
	materials: m.nav_components,
	pieces: m.components_tab_pieces,
	products: m.stock_products
};
export type Tab = keyof typeof labels;

export const kinds = {
	filaments: 'filament',
	materials: 'material',
	pieces: 'printed_piece',
	products: 'product_variant'
} as const satisfies Record<Tab, StockItem['kind']>;

/** The workshop selected during this visit. A choice here never sets a default. */
export const workshop = $state<{ id?: number }>({});

export const stockResource = '/api/stock';

export async function listStock(tab: Tab, environment_id: number, group_by_piece = false) {
	await settled(stockResource);
	return ApiError.unwrap(
		api.GET('/api/stock/{kind}', {
			params: {
				path: { kind: kinds[tab] },
				query: { environment_id, group_by_piece: group_by_piece || undefined }
			}
		})
	);
}

/** A missing count has no balance. A known balance may be zero or a lower bound. */
export function quantity(value: string | null, unit: StockItem['unit'], partial = false) {
	if (value === null) return '—';
	const format = new Intl.NumberFormat(getLocale(), {
		...(unit === 'piece' ? {} : { style: 'unit', unit: unit === 'metre' ? 'meter' : 'gram' }),
		maximumFractionDigits: 20
	});
	return (partial ? '≥ ' : '') + exactly(format, value);
}

export function availability(row: StockItem | StockGroup, tab: Tab) {
	if (row.available === null || (tab !== 'filaments' && tab !== 'materials')) return '';
	if (!row.reorder) return 'text-success';
	return new Big(row.available).eq(0) ? 'text-destructive' : 'text-warning';
}
