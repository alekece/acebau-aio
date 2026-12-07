/** A column's value, used to sort the rows. */
type Value = string | number;

/** How many rows a table shows at once; a display setting of the web app until a settings page exists. */
const PAGE_SIZE = 15;

/** Rows narrowed by a search, ordered by a column and shown a page at a time, as a table shows them. */
export class TableView<Row> {
	readonly perPage = PAGE_SIZE;

	sort = $state<{ column: string; descending: boolean } | null>(null);
	page = $state(1);

	#search = $state('');

	readonly #rows: () => readonly Row[];
	readonly #columns: Record<string, (row: Row) => Value>;

	/** `columns` gives each sortable column's value; the search looks for its text in all of them. */
	constructor(rows: () => readonly Row[], columns: Record<string, (row: Row) => Value>) {
		this.#rows = rows;
		this.#columns = columns;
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
		const words = this.#search.trim().toLocaleLowerCase();
		const matching = this.#rows().filter(
			(row) =>
				!words ||
				Object.values(this.#columns).some((value) =>
					String(value(row)).toLocaleLowerCase().includes(words)
				)
		);

		if (!this.sort) return matching;

		const { column, descending } = this.sort;
		const value = this.#columns[column];

		return matching.toSorted((a, b) => {
			const left = value(a);
			const right = value(b);
			const order =
				typeof left === 'number' && typeof right === 'number'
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
