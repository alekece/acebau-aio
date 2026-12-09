import Big from 'big.js';

/** A column's sort key: text, a count, or a decimal, compared exactly. */
type Key = string | number | Big;

/**
 * A column: its sort key alone, searched as text, or its key with the texts the search looks in, such as the value
 * as the table shows it.
 */
type Column<Row> =
	((row: Row) => Key) | { key: (row: Row) => Key; text: (row: Row) => string | readonly string[] };

/** How many rows a table shows at once; a display setting of the web app until a settings page exists. */
const PAGE_SIZE = 15;

/** How many rows a table nested in a page shows at once, so the page stays short. */
export const NESTED_PAGE_SIZE = 10;

/** Rows narrowed by a search, ordered by a column and shown a page at a time, as a table shows them. */
export class TableView<Row> {
	readonly perPage: number;

	sort = $state<{ column: string; descending: boolean } | null>(null);

	#page = $state(1);
	#search = $state('');

	readonly #rows: () => readonly Row[];
	readonly #columns: Record<string, Column<Row>>;

	/** `columns` gives each sortable column's key and text; the search looks in the texts of all of them. */
	constructor(
		rows: () => readonly Row[],
		columns: Record<string, Column<Row>>,
		perPage = PAGE_SIZE
	) {
		this.#rows = rows;
		this.#columns = columns;
		this.perPage = perPage;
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
