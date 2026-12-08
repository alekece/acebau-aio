/** How long "Saved" stays visible after a save succeeds. */
const SAVED_DURATION = 1500;

/**
 * The latest queued save of each resource, settled once it and every save queued before it have ended, with what
 * they change.
 */
// Nothing displays the queues, so they need no reactivity.
// eslint-disable-next-line svelte/prefer-svelte-reactivity
const queues = new Map<unknown, { queue: Promise<void>; changes: readonly string[] }>();

/**
 * How many saves, by any page, have ended for each part of the data they change, such as `machines` for any
 * machine or `machines/3` for one; a page reads again what it shows of a part when its count grows.
 */
const ended = $state<Record<string, number>>({});

/** How many saves have ended, whatever they changed; nothing displays it, so it needs no reactivity. */
let endedInAll = 0;

/** How many saves changing any of `kinds` have ended; read in an effect, it runs the effect again when one ends. */
export function savesEnded(kinds: readonly string[]) {
	return kinds.reduce((count, kind) => count + (ended[kind] ?? 0), 0);
}

/** The saves in flight that change any of `kinds`. */
function pending(kinds: readonly string[]) {
	return [...queues.values()]
		.filter((queued) => queued.changes.some((kind) => kinds.includes(kind)))
		.map((queued) => queued.queue);
}

/**
 * Reads with `read`, which shows data of `kinds` and of the further kinds `dependsOn` names from what it read, such
 * as a machine's model, once no save changing any of them is in flight, by any page, and again until none started
 * or ended during a read, so what it gives is never older than such a save. Saves of other kinds never delay it.
 */
export async function fresh<Data>(
	kinds: readonly string[],
	read: () => Promise<Data>,
	dependsOn: (data: Data) => readonly string[] = () => []
) {
	for (let needed = kinds; ;) {
		for (let waiting = pending(needed); waiting.length; waiting = pending(needed)) {
			await Promise.all(waiting);
		}

		const count = endedInAll;
		const data = await read();

		needed = [...kinds, ...dependsOn(data)];

		if (!pending(needed).length && count === endedInAll) return data;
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
	 * `changes` names the kinds of data the save changes, such as `machines`, so the reads of them wait for it.
	 */
	save(
		persist: () => Promise<unknown> = this.#persist,
		resource: unknown = this,
		changes: readonly string[] = []
	) {
		const save = ++this.#saves;
		const earlier = queues.get(resource);
		const saved = (earlier?.queue ?? Promise.resolve()).then(() => persist());
		const queue = saved.then(
			() => {},
			() => {}
		);

		clearTimeout(this.#timer);
		this.status = 'saving';
		this.error = undefined;
		// The queue also holds the saves before it, so it changes what they change too.
		queues.set(resource, { queue, changes: [...(earlier?.changes ?? []), ...changes] });
		void queue.then(() => {
			if (queues.get(resource)?.queue === queue) queues.delete(resource);
			endedInAll++;
			for (const kind of changes) ended[kind] = (ended[kind] ?? 0) + 1;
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
