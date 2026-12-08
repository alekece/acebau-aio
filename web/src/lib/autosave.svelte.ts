/** How long "Saved" stays visible after a save succeeds. */
const SAVED_DURATION = 1500;

/** Saves each change as it is made and tells how the latest save went. */
export class Autosave {
	status = $state<'idle' | 'saving' | 'saved' | 'failed'>('idle');
	/** Why the latest save failed, until the next one starts. */
	error = $state<unknown>();

	#timer: ReturnType<typeof setTimeout> | undefined;
	#requested = 0;
	#processed = 0;
	#running: Promise<void> | undefined;

	readonly #persist: () => Promise<unknown>;

	/** `persist` sends the current values; a rejection marks the save as failed. */
	constructor(persist: () => Promise<unknown>) {
		this.#persist = persist;
	}

	save() {
		clearTimeout(this.#timer);
		this.status = 'saving';
		this.error = undefined;
		this.#requested += 1;
		this.#running ??= this.#drain();

		return this.#running;
	}

	async #drain() {
		while (this.#processed < this.#requested) {
			const request = this.#requested;

			try {
				await this.#persist();
				this.#processed = request;

				if (this.#processed === this.#requested) {
					this.status = 'saved';
					this.#timer = setTimeout(() => (this.status = 'idle'), SAVED_DURATION);
				}
			} catch (error) {
				this.#processed = request;

				if (this.#processed === this.#requested) {
					this.error = error;
					this.status = 'failed';
				}
			}
		}

		this.#running = undefined;
	}
}
