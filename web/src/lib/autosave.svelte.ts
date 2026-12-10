/** How long "Saved" stays visible after a save succeeds. */
const SAVED_DURATION = 1500;

/** The latest queued save of each resource, settled once it and every save queued before it have ended. */
// Nothing displays the queues, so they need no reactivity.
// eslint-disable-next-line svelte/prefer-svelte-reactivity
const queues = new Map<unknown, Promise<void>>();

/** How many saves have ended, by any page. */
let ended = $state(0);

/** How many saves have ended, by any page; read in an effect, it runs the effect again when one ends. */
export function savesEnded() {
	return ended;
}

/**
 * Waits until every save of the resource queued so far, by any page, has ended, so a page reading it then never gets
 * values older than a save still in flight.
 */
export async function settled(resource: unknown) {
	for (let queue = queues.get(resource); queue; queue = queues.get(resource)) await queue;
}

/**
 * Reads with `read` again until no save, by any page, ends during a read, so what it answers never misses a save that
 * ended while it was in flight, such as one changing what its figures are calculated from.
 */
export async function fresh<Item>(read: () => Promise<Item>) {
	for (;;) {
		const before = ended;
		const item = await read();

		if (ended === before) return item;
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
			ended++;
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
