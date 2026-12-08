/** How long "Saved" stays visible after a save succeeds. */
const SAVED_DURATION = 1500;

/** The latest queued save of each resource, settled once it and every save queued before it have ended. */
// Nothing displays the queues, so they need no reactivity.
// eslint-disable-next-line svelte/prefer-svelte-reactivity
const queues = new Map<unknown, Promise<void>>();

/** How many saves, by any page, have ended; a page shows data a save may have changed again when it grows. */
export const saves = $state({ ended: 0 });

/** Waits until every save queued so far, of any resource and by any page, has ended. */
async function settled() {
	while (queues.size) await Promise.all(queues.values());
}

/**
 * Reads with `read` once no save is in flight, by any page, and again until no save has started or ended during a
 * read, so what it gives is never older than a save.
 */
export async function fresh<Data>(read: () => Promise<Data>) {
	for (;;) {
		await settled();

		const ended = saves.ended;
		const data = await read();

		if (!queues.size && ended === saves.ended) return data;
	}
}

/** Saves each change as it is made and tells how the latest save went. */
export class Autosave {
	status = $state<'idle' | 'saving' | 'saved' | 'failed'>('idle');
	/** Why the latest save failed, until the next one starts. */
	error = $state<unknown>();

	#timer: ReturnType<typeof setTimeout> | undefined;
	#saves = 0;

	readonly #persist: () => Promise<unknown>;

	/** `persist` sends the current values; a rejection marks the save as failed. */
	constructor(persist: () => Promise<unknown>) {
		this.#persist = persist;
	}

	/**
	 * Saves once every earlier save of the same resource, by any page, has ended, so saves reach the API in the order
	 * they were made. `resource` names what is saved, such as its API address; by default, what this page saves.
	 */
	save(persist: () => Promise<unknown> = this.#persist, resource: unknown = this) {
		const save = ++this.#saves;
		const saved = (queues.get(resource) ?? Promise.resolve()).then(() => persist());
		const queue = saved.then(
			() => {},
			() => {}
		);

		clearTimeout(this.#timer);
		this.status = 'saving';
		this.error = undefined;
		queues.set(resource, queue);
		void queue.then(() => {
			if (queues.get(resource) === queue) queues.delete(resource);
			saves.ended++;
		});

		return saved.then(
			() => {
				if (save !== this.#saves) return;

				this.status = 'saved';
				this.#timer = setTimeout(() => (this.status = 'idle'), SAVED_DURATION);
			},
			(error: unknown) => {
				if (save !== this.#saves) return;

				this.error = error;
				this.status = 'failed';
			}
		);
	}
}
