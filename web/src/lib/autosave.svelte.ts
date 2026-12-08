/** How long "Saved" stays visible after a save succeeds. */
const SAVED_DURATION = 1500;

/** Saves each change as it is made and tells how the latest save went. */
export class Autosave {
	status = $state<'idle' | 'saving' | 'saved' | 'failed'>('idle');
	/** Why the latest save failed, until the next one starts. */
	error = $state<unknown>();

	#timer: ReturnType<typeof setTimeout> | undefined;
	#pending: Array<() => Promise<unknown>> = [];
	#running: Promise<void> | undefined;

	readonly #persist: () => Promise<unknown>;

	/** `persist` sends the current values; a rejection marks the save as failed. */
	constructor(persist: () => Promise<unknown>) {
		this.#persist = persist;
	}

	save(persist: () => Promise<unknown> = this.#persist) {
		clearTimeout(this.#timer);
		this.status = 'saving';
		this.error = undefined;
		this.#pending.push(persist);
		this.#running ??= this.#drain();

		return this.#running;
	}

	async #drain() {
		while (this.#pending.length) {
			const persist = this.#pending.shift()!;

			try {
				await persist();

				if (!this.#pending.length) {
					this.status = 'saved';
					this.#timer = setTimeout(() => (this.status = 'idle'), SAVED_DURATION);
				}
			} catch (error) {
				if (!this.#pending.length) {
					this.error = error;
					this.status = 'failed';
				}
			}
		}

		this.#running = undefined;
	}
}
