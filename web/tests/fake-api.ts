import type { Page, Route } from '@playwright/test';

import type { components } from '../src/lib/api/schema.js';

type Environment = components['schemas']['Environment'];
type NewEnvironment = components['schemas']['NewEnvironment'];
type EnvironmentChangeset = components['schemas']['EnvironmentChangeset'];
type Model = components['schemas']['Model'];
type NewModel = components['schemas']['NewModel'];
type ModelChangeset = components['schemas']['ModelChangeset'];
type Machine = components['schemas']['MachineReport'];
type NewMachine = components['schemas']['NewMachine'];
type MachineChangeset = components['schemas']['MachineChangeset'];
type MachineState = components['schemas']['MachineState'];
type ErrorCode = components['schemas']['ErrorCode'];

/** A machine to start with: its fields, and optionally its state and the figures the API would send for it. */
export type MachineSeed = NewMachine &
	Partial<Pick<Machine, 'state' | 'hourly_cost' | 'lifetime_used' | 'lifetime'>>;

/** The records of one API resource, such as `/api/models`, and how the API stores and orders them. */
class Resource<Item extends { id: number }, New extends object, Changeset extends object> {
	readonly items: Item[] = [];
	/** Every request body sent to create or change a record, in order. */
	readonly saved: Array<New | Changeset> = [];

	#nextId = 1;

	constructor(
		readonly path: string,
		/** The fields the API sets when a new record omits them. */
		readonly defaults: Partial<Item>,
		/** The text fields, which the API trims. */
		readonly texts: Array<keyof Item & string>,
		/** What must be unique among the records, such as the name. */
		readonly key: (item: Item) => string
	) {}

	/** Whether `path` is the resource's list or one of its records. */
	serves(path: string) {
		return path === this.path || path.startsWith(`${this.path}/`);
	}

	/** The fields of a body as the API stores them, its text trimmed. */
	stored(body: New | Changeset) {
		const fields = { ...body } as Record<string, unknown>;

		for (const text of this.texts) {
			if (typeof fields[text] === 'string') fields[text] = fields[text].trim();
		}

		return fields as Partial<Item>;
	}

	create(body: New) {
		const item = { ...this.defaults, ...this.stored(body), id: this.#nextId++ } as Item;

		this.items.push(item);

		return item;
	}

	/** Whether another record than `id` already has the key of `item`. */
	taken(item: Item, id?: number) {
		return this.items.some((other) => this.key(other) === this.key(item) && other.id !== id);
	}

	sorted() {
		return this.items.toSorted((a, b) => this.key(a).localeCompare(this.key(b)));
	}
}

/** An in-memory stand-in for the API's environment, model and machine routes, answering as the real API does. */
export class FakeApi {
	readonly #environments = new Resource<Environment, NewEnvironment, EnvironmentChangeset>(
		'/api/environments',
		{ fixed_costs: '0' },
		['name'],
		(environment) => environment.name
	);
	readonly #models = new Resource<Model, NewModel, ModelChangeset>(
		'/api/models',
		{ maintenance: '0' },
		['brand', 'name'],
		(model) => `${model.brand}\u0000${model.name}`
	);

	readonly #machines = new Resource<Machine, MachineSeed, MachineChangeset>(
		'/api/machines',
		// The figures are fixed rather than calculated: the web app only shows what the API calculates.
		{
			additional_parts: '0',
			purchase_date: null,
			state: 'available',
			hourly_cost: '0.9692367841',
			lifetime_used: '0',
			lifetime: 'sound'
		},
		['nickname'],
		(machine) => machine.nickname
	);

	constructor(
		environments: NewEnvironment[] = [],
		models: NewModel[] = [],
		machines: MachineSeed[] = []
	) {
		for (const body of environments) this.#environments.create(body);
		for (const body of models) this.#models.create(body);
		for (const body of machines) this.#machines.create(body);
	}

	get environments() {
		return this.#environments.items;
	}

	/** Every request body sent to create or change an environment, in order. */
	get saved() {
		return this.#environments.saved;
	}

	get models() {
		return this.#models.items;
	}

	/** Every request body sent to create or change a model, in order. */
	get savedModels() {
		return this.#models.saved;
	}

	get machines() {
		return this.#machines.items;
	}

	/** Every request body sent to create a machine or change its fields, in order. */
	get savedMachines() {
		return this.#machines.saved;
	}

	/** Every state sent to the state route, with the machine it is for, in order. */
	readonly savedStates: { id: number; state: MachineState }[] = [];

	async install(page: Page) {
		await page.route('**/api/**', (route) => this.#answer(route));
	}

	#answer(route: Route) {
		const path = new URL(route.request().url()).pathname;

		if (route.request().method() === 'DELETE' && !this.#deleteMachinesOf(route, path)) return;

		if (this.#environments.serves(path)) return FakeApi.#answerFor(route, path, this.#environments);
		if (this.#models.serves(path)) return FakeApi.#answerFor(route, path, this.#models);
		if (this.#machines.serves(path)) return this.#answerForMachines(route, path);

		return FakeApi.#error(route, 404, 'not_found');
	}

	/**
	 * Deletes the machines of the model or in the environment deleted at `path`, as the database cascades, if they are
	 * exactly those the request confirmed; otherwise answers as the API does and tells the deletion to stop.
	 */
	#deleteMachinesOf(route: Route, path: string) {
		const [, kind, id] = /^\/api\/(models|environments)\/(\d+)$/.exec(path) ?? [];

		if (kind === undefined) return true;

		const field = kind === 'models' ? 'model_id' : 'environment_id';
		const owned = (item: Machine) => item[field] === Number(id);
		const machines = this.#machines.items;
		const confirmed = (route.request().postDataJSON() as { machines?: number[] } | null)?.machines;

		if (!confirmed) {
			void FakeApi.#error(route, 422, 'invalid_input');

			return false;
		}

		const attached = machines.filter(owned).map((item) => item.id);
		const unchanged =
			new Set(confirmed).size === attached.length &&
			attached.every((item) => confirmed.includes(item));

		if (!unchanged) {
			void FakeApi.#error(route, 409, 'attachments_changed');

			return false;
		}

		machines.splice(0, machines.length, ...machines.filter((item) => !owned(item)));

		return true;
	}

	/** The machine routes: a list filtered by model or environment, a state route, and the shared record routes. */
	#answerForMachines(route: Route, path: string) {
		const request = route.request();
		const state = /^\/api\/machines\/(\d+)\/state$/.exec(path);

		if (state && request.method() === 'PUT') {
			const machine = this.#machines.items.find((item) => item.id === Number(state[1]));

			if (!machine) return FakeApi.#error(route, 404, 'not_found');

			machine.state = request.postDataJSON() as MachineState;
			this.savedStates.push({ id: machine.id, state: machine.state });

			return route.fulfill({ json: machine });
		}

		if (path === this.#machines.path && request.method() === 'GET') {
			const query = new URL(request.url()).searchParams;
			const model = query.get('model');
			const environment = query.get('environment');
			const listed = this.#machines
				.sorted()
				.filter(
					(machine) =>
						(model === null || machine.model_id === Number(model)) &&
						(environment === null || machine.environment_id === Number(environment))
				);

			return route.fulfill({ json: listed });
		}

		if (['POST', 'PATCH'].includes(request.method())) {
			const body = request.postDataJSON() as MachineChangeset;
			// A new machine needs both; a change may leave either out.
			const optional = request.method() === 'PATCH';
			const known = (id: number | undefined, records: { id: number }[]) =>
				id === undefined ? optional : records.some((record) => record.id === id);

			if (
				!known(body.model_id, this.#models.items) ||
				!known(body.environment_id, this.#environments.items)
			) {
				return FakeApi.#error(route, 422, 'invalid_input');
			}
		}

		return FakeApi.#answerFor(route, path, this.#machines);
	}

	static #answerFor<Item extends { id: number }, New extends object, Changeset extends object>(
		route: Route,
		path: string,
		resource: Resource<Item, New, Changeset>
	) {
		const request = route.request();
		const method = request.method();
		const id = Number(path.slice(resource.path.length + 1));
		const existing = resource.items.find((item) => item.id === id);

		if (path === resource.path && method === 'GET') {
			return route.fulfill({ json: resource.sorted() });
		}

		if (path === resource.path && method === 'POST') {
			const body = request.postDataJSON() as New;

			if (resource.taken({ ...resource.defaults, ...resource.stored(body) } as Item)) {
				return FakeApi.#error(route, 409, 'name_taken');
			}

			resource.saved.push(body);

			return route.fulfill({ status: 201, json: resource.create(body) });
		}

		if (!existing) return FakeApi.#error(route, 404, 'not_found');

		if (method === 'GET') return route.fulfill({ json: existing });

		if (method === 'PATCH') {
			const changeset = request.postDataJSON() as Changeset;
			const changes = resource.stored(changeset);

			if (resource.taken({ ...existing, ...changes }, id)) {
				return FakeApi.#error(route, 409, 'name_taken');
			}

			resource.saved.push(changeset);
			Object.assign(existing, changes);

			return route.fulfill({ json: existing });
		}

		if (method === 'DELETE') {
			resource.items.splice(resource.items.indexOf(existing), 1);

			return route.fulfill({ status: 204 });
		}

		return FakeApi.#error(route, 405, 'method_not_allowed');
	}

	static #error(route: Route, status: number, code: ErrorCode) {
		return route.fulfill({ status, json: { code } });
	}
}
