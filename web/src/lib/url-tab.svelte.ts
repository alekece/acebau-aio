import { replaceState } from '$app/navigation';
import { page } from '$app/state';

/** The open tab of a page, kept in its address so a link, a reload or a redraw opens it again. */
export class UrlTab<Tab extends string> {
	current = $state() as Tab;

	/** The tab the page opens on. */
	readonly first: Tab;

	readonly #labels: Record<Tab, () => string>;

	/** The first tab opens when the address names none. */
	constructor(labels: Record<Tab, () => string>) {
		const tabs = Object.keys(labels) as Tab[];
		const asked = page.url.searchParams.get('tab') as Tab;

		this.#labels = labels;
		this.first = tabs[0];
		this.current = tabs.includes(asked) ? asked : this.first;
	}

	get label() {
		return this.#labels[this.current]();
	}

	open(tab: string) {
		this.current = tab as Tab;
		// Only the query of the current address changes, so there is nothing to resolve.
		// eslint-disable-next-line svelte/no-navigation-without-resolve
		void replaceState(`?tab=${tab}`, {});
	}
}
