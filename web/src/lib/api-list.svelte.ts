import { SvelteSet } from 'svelte/reactivity';

/**
 * Items listed by the API, kept in step with it by listing them again, which never shows again one deleted here, even
 * from a list that answers late.
 */
export class ApiList<Item extends { id: number }> {
	items = $state<Item[]>([]);
	/** Whether the items have been listed once; until then, what they would count is unknown. */
	loaded = $state(false);

	#loads = 0;
	readonly #deleted = new SvelteSet<number>();
	readonly #list: () => Promise<Item[]>;

	/** `list` requests every item; a rejection leaves the current items and rejects `load`. */
	constructor(list: () => Promise<Item[]>) {
		this.#list = list;
	}

	/**
	 * Lists the items again and applies only the differences, keeping each unchanged item as it is; an older request
	 * answering after a newer one is ignored.
	 */
	async load() {
		const load = ++this.#loads;
		const listed = await this.#list();

		if (load !== this.#loads) return;

		this.items = listed
			.filter((item) => !this.#deleted.has(item.id))
			.map((item) => {
				const kept = this.items.find((current) => current.id === item.id);

				return kept && JSON.stringify($state.snapshot(kept)) === JSON.stringify(item) ? kept : item;
			});
		this.loaded = true;
	}

	/** Shows an item as saved; a list requested before then is ignored, so it never brings back an older version. */
	saved(item: Item) {
		this.#loads++;
		this.items = this.items.map((listed) => (listed.id === item.id ? item : listed));
	}

	/** Removes an item the API deleted. */
	deleted(id: number) {
		this.#deleted.add(id);
		this.items = this.items.filter((item) => item.id !== id);
	}
}
