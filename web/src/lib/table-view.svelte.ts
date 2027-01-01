import Big from 'big.js';
import { onMount } from 'svelte';
import { SvelteSet } from 'svelte/reactivity';

import { display } from '#lib/display.svelte.js';

/** A column's sort key: text, a count, or a decimal, compared exactly. */
type Key = string | number | Big;

/** A server-paged table supplies the count and maximum page size alongside its rows. */
type ServerPages = { total: () => number; maxSize: () => number | undefined };

/**
 * A column: its sort key alone, searched as text, or its key with the texts the search looks in, such as the value
 * as the table shows it.
 */
type Column<Row> =
	| ((row: Row) => Key)
	| {
			key: (row: Row) => Key;
			text: (row: Row) => string | readonly string[];
			filter?: (row: Row) => string;
	  };

/** Rows narrowed by a search, ordered by a column and shown a page at a time, as a table shows them. */
export class TableView<Row> {
	sort = $state<{ column: string; descending: boolean } | null>(null);

	#page = $state(1);
	#search = $state('');
	#size = $state<number>();
	readonly hidden = new SvelteSet<string>();
	filters = $state<Record<string, string>>({});

	readonly #rows: () => readonly Row[];
	readonly #pages?: ServerPages;
	readonly #columns: Record<string, Column<Row>>;
	readonly #placement: 'list' | 'table' | 'whole';
	readonly #group: (row: Row) => number;

	/**
	 * `columns` gives each sortable column's key and text; the search looks in the texts of all of them. A `list` is
	 * a screen's own list and a `table` one inside a page, each showing as many rows at once as its display setting
	 * says; a `whole` table shows every row at once. A column sort keeps lower-ranked groups first.
	 */
	constructor(
		rows: (() => readonly Row[]) | ServerPages,
		columns: Record<string, Column<Row>>,
		placement: 'list' | 'table' | 'whole' = 'list',
		group: (row: Row) => number = () => 0
	) {
		this.#rows = typeof rows === 'function' ? rows : () => [];
		if (typeof rows !== 'function') this.#pages = rows;
		this.#columns = columns;
		this.#placement = placement;
		this.#group = group;
	}

	/** Remembers which optional columns are hidden in this browser, separately for each list. */
	rememberHiddenColumns(
		list: string,
		optionalColumns: readonly string[],
		initiallyHidden: readonly string[] = []
	) {
		const storageKey = 'acebau.columns.' + list;
		const selection = $derived(
			JSON.stringify(optionalColumns.filter((column) => this.hidden.has(column)))
		);
		let saved: string | undefined;
		for (const column of initiallyHidden) this.hidden.add(column);

		onMount(() => {
			try {
				const hidden: unknown = JSON.parse(localStorage.getItem(storageKey) ?? 'null');
				if (Array.isArray(hidden)) {
					this.hidden.clear();
					for (const column of optionalColumns)
						if (hidden.includes(column)) this.hidden.add(column);
				}
			} catch {
				// The column picker works without readable preferences.
			}
			saved = selection;
		});

		$effect(() => {
			const current = selection;
			if (saved === undefined || current === saved) return;
			try {
				localStorage.setItem(storageKey, current);
				saved = current;
			} catch {
				// Keep the choice for this visit when storage is disabled.
			}
		});
	}

	/** The size set in Display, alongside the standard page sizes. */
	get configuredSize() {
		if (this.#placement === 'whole') return Infinity;

		const size =
			this.#placement === 'list' ? display.list_rows_per_page : display.table_rows_per_page;
		return Math.min(size, this.#pages?.maxSize() ?? size);
	}

	get sizes() {
		return [...new SvelteSet([5, 10, 20, this.configuredSize])].sort((a, b) => a - b);
	}

	get perPage() {
		return this.#size && this.sizes.includes(this.#size) ? this.#size : this.configuredSize;
	}

	/** Keep the first visible row on screen when the page size changes. */
	set perPage(size: number) {
		const first = (this.page - 1) * this.perPage;
		this.#size = size;
		this.page = Math.floor(first / this.perPage) + 1;
	}

	get total() {
		return this.#pages?.total() ?? this.matching.length;
	}

	/** The page shown, the last one when fewer rows remain than it starts at. */
	get page() {
		return Math.min(this.#page, Math.max(1, Math.ceil(this.total / this.perPage)));
	}

	set page(page: number) {
		this.#page = page;
	}

	get search() {
		return this.#search;
	}

	/** A new search starts again from the first page. */
	set search(text: string) {
		this.#search = text;
		this.page = 1;
	}

	/** The first displayed text, or a category such as whether a piece has a profile. */
	#filterLabel(key: string, row: Row) {
		const column = this.#columns[key];
		if (typeof column !== 'function' && column.filter) return column.filter(row);
		return texts(column, row)[0];
	}

	choices(key: string) {
		return [...new SvelteSet(this.#rows().map((row) => this.#filterLabel(key, row)))]
			.filter(Boolean)
			.sort((a, b) => a.localeCompare(b, undefined, { numeric: true }));
	}

	filter(key: string, value: string) {
		if (value) this.filters[key] = value;
		else delete this.filters[key];
		this.page = 1;
	}

	resetFilters() {
		this.filters = {};
		this.page = 1;
	}

	/** Every row the search and filters keep, in the chosen order. */
	readonly matching = $derived.by(() => {
		const words = normalize(this.#search.trim());
		const filters = Object.entries(this.filters);
		const matching = this.#rows().filter(
			(row) =>
				filters.every(([key, value]) => this.#filterLabel(key, row) === value) &&
				(!words ||
					Object.values(this.#columns).some((column) =>
						texts(column, row).some((text) => normalize(text).includes(words))
					))
		);

		if (!this.sort) return matching;

		const { column, descending } = this.sort;
		const sortKey = this.#columns[column];
		const key = typeof sortKey === 'function' ? sortKey : sortKey.key;

		return matching.toSorted((a, b) => {
			const groupOrder = this.#group(a) - this.#group(b);
			if (groupOrder !== 0) return groupOrder;

			const left = key(a);
			const right = key(b);
			const order =
				left instanceof Big && right instanceof Big
					? left.cmp(right)
					: typeof left === 'number' && typeof right === 'number'
						? left - right
						: String(left).localeCompare(String(right), undefined, { numeric: true });

			return descending ? -order : order;
		});
	});

	/** The rows of the current page. */
	get rows() {
		if (this.#placement === 'whole') return this.matching;

		const start = (this.page - 1) * this.perPage;

		return this.matching.slice(start, start + this.perPage);
	}

	/** Sorts by the column, ascending first, then descending, then back to the original order. */
	toggle(column: string) {
		if (this.sort?.column !== column) this.sort = { column, descending: false };
		else if (!this.sort.descending) this.sort = { column, descending: true };
		else this.sort = null;
	}
}

/** The texts the search looks in for a column of a row. */
function texts<Row>(column: Column<Row>, row: Row): readonly string[] {
	if (typeof column === 'function') return [String(column(row))];

	const text = column.text(row);

	return typeof text === 'string' ? [text] : text;
}

/** Lowercases the text and makes every space, such as the narrow one grouping digits, a plain one. */
function normalize(text: string) {
	return text.toLocaleLowerCase().replace(/\s/g, ' ');
}
