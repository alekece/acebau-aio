import { SvelteSet } from 'svelte/reactivity';

import { fresh } from '#lib/autosave.svelte.js';

/** Items listed by the API, which never shows again one deleted here, even from a list that answers late. */
export class ApiList<Item extends { id: number }> {
	items = $state<Item[]>([]);
	/** Whether the items have been listed once; until then, what they would count is unknown. */
	loaded = $state(false);

	#loads = 0;
	readonly #deleted = new SvelteSet<number>();
	readonly #list: () => Promise<Item[]>;

	/**
	 * `list` requests every item; a rejection leaves the current items and rejects `load`. `kinds` names the kinds of
	 * data the items show, such as `machines`, whose saves in flight the list waits for.
	 */
	constructor(
		list: () => Promise<Item[]>,
		readonly kinds: readonly string[]
	) {
		this.#list = list;
	}

	/**
	 * Lists the items again once no save of their kinds is in flight, so the list is never older than such a save; an
	 * older request answering after a newer one is ignored.
	 */
	async load() {
		const load = ++this.#loads;
		const loaded = await fresh(this.kinds, this.#list);

		if (load !== this.#loads) return;

		this.items = loaded.filter((item) => !this.#deleted.has(item.id));
		this.loaded = true;
	}

	/**
	 * Shows an item as the API saved it; a list requested before then is ignored, so it never brings back an older
	 * version.
	 */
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
