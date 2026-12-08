/** How long "Saved" stays visible after a save succeeds. */
const SAVED_DURATION = 1500;

/** Saves each change as it is made and tells how the latest save went. */
export class Autosave {
	status = $state<'idle' | 'saving' | 'saved' | 'failed'>('idle');

	#timer: ReturnType<typeof setTimeout> | undefined;

	readonly #persist: () => Promise<unknown>;

	/** `persist` sends the current values; a rejection marks the save as failed. */
	constructor(persist: () => Promise<unknown>) {
		this.#persist = persist;
	}

	async save() {
		clearTimeout(this.#timer);
		this.status = 'saving';

		try {
			await this.#persist();
			this.status = 'saved';
			this.#timer = setTimeout(() => (this.status = 'idle'), SAVED_DURATION);
		} catch {
			this.status = 'failed';
		}
	}
}
