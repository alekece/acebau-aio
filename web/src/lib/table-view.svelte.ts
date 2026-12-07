/** A column's value, used to sort the rows. */
type Value = string | number;

/** Rows narrowed by a search and ordered by a column, as a table shows them. */
export class TableView<Row> {
	search = $state('');
	sort = $state<{ column: string; descending: boolean } | null>(null);

	readonly #rows: () => readonly Row[];
	readonly #columns: Record<string, (row: Row) => Value>;

	/** `columns` gives each sortable column's value; the search looks for its text in all of them. */
	constructor(rows: () => readonly Row[], columns: Record<string, (row: Row) => Value>) {
		this.#rows = rows;
		this.#columns = columns;
	}

	get rows() {
		const words = this.search.trim().toLocaleLowerCase();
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

	/** Sorts by the column, ascending first, then descending, then back to the original order. */
	toggle(column: string) {
		if (this.sort?.column !== column) this.sort = { column, descending: false };
		else if (!this.sort.descending) this.sort = { column, descending: true };
		else this.sort = null;
	}
}
