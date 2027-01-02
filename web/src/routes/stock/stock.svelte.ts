import Big from 'big.js';

import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components, operations } from '#lib/api/schema.js';
import { settled } from '#lib/autosave.svelte.js';
import { exactly } from '#lib/format.js';
import { m } from '#lib/paraglide/messages.js';
import { getLocale } from '#lib/paraglide/runtime.js';
import type { TableView } from '#lib/table-view.svelte.js';

export type StockItem = components['schemas']['StockItem'];
export type StockGroup = components['schemas']['StockGroup'];
export type StockList = components['schemas']['StockList'];

type TrendQuery = NonNullable<operations['get_stock_trend']['parameters']['query']>;
export const periods = ['7', '30', '90', '365'] as const satisfies readonly TrendQuery['days'][];
export type Period = (typeof periods)[number];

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

/** The rows of a visible page, reusing any already included in the initial order. */
export async function stockRows<Row>(
	records: Row[],
	view: TableView<unknown>,
	read: (offset: number, limit: number) => Promise<{ records: Row[]; next?: number }>
) {
	const start = (view.page - 1) * view.perPage;
	const end = Math.min(start + view.perPage, view.total);
	const rows = view.sort ? [] : records.slice(start, end);
	let offset = start + rows.length;
	while (offset < end) {
		const page = await read(offset, end - offset);
		rows.push(...page.records);
		if (page.next === undefined) break;
		offset = page.next;
	}
	return rows;
}

/** A missing count has no balance. A known balance may be zero or a lower bound. */
export function quantity(value: string | null, unit: StockItem['unit'], partial = false) {
	if (value === null) return '—';
	const format = new Intl.NumberFormat(getLocale(), {
		...(unit === 'piece' ? {} : { style: 'unit', unit: unit === 'metre' ? 'meter' : 'gram' }),
		maximumFractionDigits: 28
	});
	return (partial ? '≥ ' : '') + exactly(format, value);
}

export function availability(row: StockItem | StockGroup, tab: Tab) {
	if (row.available === null || (tab !== 'filaments' && tab !== 'materials')) return '';
	if (!row.reorder) return 'text-success';
	return new Big(row.available).eq(0) ? 'text-destructive' : 'text-warning';
}
