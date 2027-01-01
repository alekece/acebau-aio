import Big from 'big.js';
import { SvelteMap } from 'svelte/reactivity';
import { toast } from 'svelte-sonner';

import { ApiError } from '#lib/api/errors.js';
import type { Environment } from '../routes/machines/machines.js';
import {
	listStock,
	workshop,
	quantity,
	type StockGroup,
	type StockItem,
	type Tab
} from '../routes/stock/stock.svelte.js';

export function selectedEnvironment(environments: Environment[]) {
	return environments.length === 1
		? environments[0]
		: environments.find((entry) => entry.id === workshop.id);
}

export type Balance = StockGroup | StockItem | undefined;

/** A partial total is unknown in the catalogue. */
function available(row: Balance) {
	return row && 'items' in row && row.uncounted > 0 ? null : (row?.available ?? null);
}

export function availableText(row: Balance) {
	return row ? quantity(available(row), 'items' in row ? row.items[0].unit : row.unit) : '—';
}

export function availableColumn<Row>(balance: (row: Row) => Balance) {
	return {
		key: (row: Row) => new Big(available(balance(row)) ?? -1),
		text: (row: Row) => availableText(balance(row))
	};
}

/** The current catalogue list, with balances from one workshop only. */
export class AtelierStock {
	#groups = $state.raw<StockGroup[]>([]);
	#load = 0;
	readonly groups = $derived(new SvelteMap(this.#groups.map((group) => [group.key, group])));
	readonly items = $derived(
		new SvelteMap(
			this.#groups.flatMap((group) => group.items.map((item) => [item.id, item] as const))
		)
	);
	readonly ranges = $derived(
		new SvelteMap(
			this.#groups.flatMap((group) => group.items.map((item) => [item.id, group] as const))
		)
	);
	readonly #tab: () => Tab | undefined;
	readonly #environments: () => Environment[];

	constructor(tab: () => Tab | undefined, environments: () => Environment[]) {
		this.#tab = tab;
		this.#environments = environments;
		$effect(() => {
			this.#groups = [];
			void this.reload();
		});
	}

	get environment() {
		return selectedEnvironment(this.#environments());
	}

	async reload() {
		const tab = this.#tab();
		const environment = this.environment;
		const load = ++this.#load;
		if (!tab || !environment) return;
		try {
			const list = await listStock(tab, environment.id, tab === 'pieces');
			if (load === this.#load) this.#groups = list.groups;
		} catch (error) {
			if (load !== this.#load) return;
			this.#groups = [];
			toast.error(ApiError.message(error));
		}
	}
}
