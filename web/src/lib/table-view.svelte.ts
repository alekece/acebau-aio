import Big from 'big.js';

import { display } from '#lib/display.svelte.js';

/** A column's sort key: text, a count, or a decimal, compared exactly. */
type Key = string | number | Big;

/**
 * A column: its sort key alone, searched as text, or its key with the texts the search looks in, such as the value
 * as the table shows it.
 */
type Column<Row> =
	((row: Row) => Key) | { key: (row: Row) => Key; text: (row: Row) => string | readonly string[] };

/** Rows narrowed by a search, ordered by a column and shown a page at a time, as a table shows them. */
export class TableView<Row> {
	sort = $state<{ column: string; descending: boolean } | null>(null);

	#page = $state(1);
	#search = $state('');

	readonly #rows: () => readonly Row[];
	readonly #columns: Record<string, Column<Row>>;
	readonly #placement: 'list' | 'table' | 'whole';
	readonly #group: (row: Row) => number;

	/**
	 * `columns` gives each sortable column's key and text; the search looks in the texts of all of them. A `list` is
	 * a screen's own list and a `table` one inside a page, each showing as many rows at once as its display setting
	 * says; a `whole` table shows every row at once. A column sort keeps lower-ranked groups first.
	 */
	constructor(
		rows: () => readonly Row[],
		columns: Record<string, Column<Row>>,
		placement: 'list' | 'table' | 'whole' = 'list',
		group: (row: Row) => number = () => 0
	) {
		this.#rows = rows;
		this.#columns = columns;
		this.#placement = placement;
		this.#group = group;
	}

	/** How many rows show at once. */
	get perPage() {
		if (this.#placement === 'whole') return Infinity;

		return this.#placement === 'list' ? display.list_rows_per_page : display.table_rows_per_page;
	}

	/** The page shown, the last one when fewer rows remain than it starts at. */
	get page() {
		return Math.min(this.#page, Math.max(1, Math.ceil(this.matching.length / this.perPage)));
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

	/** Every row the search keeps, in the chosen order. */
	get matching() {
		const words = normalize(this.#search.trim());
		const matching = this.#rows().filter(
			(row) =>
				!words ||
				Object.values(this.#columns).some((column) =>
					texts(column, row).some((text) => normalize(text).includes(words))
				)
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
	}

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
