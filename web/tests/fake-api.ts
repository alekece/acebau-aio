import type { Page, Route } from '@playwright/test';

import type { components } from '../src/lib/api/schema.js';

type Environment = components['schemas']['EnvironmentRecord'];
type EnvironmentInput = components['schemas']['Environment'];
type Model = components['schemas']['ModelRecord'];
type ModelInput = components['schemas']['Model'];
type Machine = components['schemas']['MachineReportRecord'];
type MachineInput = components['schemas']['Machine'];
type MachineState = components['schemas']['MachineState'];
type ErrorCode = components['schemas']['ErrorCode'];

/** A machine to start with: its fields, and optionally its state and the figures the API would send for it. */
export type MachineSeed = MachineInput &
	Partial<Pick<Machine, 'state' | 'hourly_cost' | 'lifetime_used' | 'lifetime'>>;

/**
 * The figures sent for a machine created through the fake, fixed rather than calculated: the web app only shows
 * what the API calculates.
 */
const CREATED_FIGURES = {
	hourly_cost: '0.9692367841',
	lifetime_used: '0',
	lifetime: 'sound'
} as const satisfies Pick<Machine, 'hourly_cost' | 'lifetime_used' | 'lifetime'>;

/** The records of one API resource, such as `/api/models`, and how the API stores and orders them. */
class Resource<Item extends { id: number }, Input> {
	readonly items: Item[] = [];
	/** Every request body sent to save a record, in order. */
	readonly saved: Input[] = [];

	#nextId = 1;

	constructor(
		readonly path: string,
		/**
		 * The stored fields of an input, as the API trims and completes them, keeping from the `existing` record what
		 * only the API sets.
		 */
		readonly fields: (input: Input, existing?: Item) => Omit<Item, 'id'>,
		/** What must be unique among the records, such as the name. */
		readonly key: (item: Omit<Item, 'id'>) => string
	) {}

	/** Whether `path` is the resource's list or one of its records. */
	serves(path: string) {
		return path === this.path || path.startsWith(`${this.path}/`);
	}

	create(input: Input) {
		const item = { id: this.#nextId++, ...this.fields(input) } as Item;

		this.items.push(item);

		return item;
	}

	taken(input: Input, id?: number) {
		const key = this.key(this.fields(input));

		return this.items.some((item) => this.key(item) === key && item.id !== id);
	}

	sorted() {
		return this.items.toSorted((a, b) => this.key(a).localeCompare(this.key(b)));
	}
}

/** An in-memory stand-in for the API's environment, model and machine routes, answering as the real API does. */
export class FakeApi {
	readonly #environments = new Resource<Environment, EnvironmentInput>(
		'/api/environments',
		(input) => ({
			name: input.name.trim(),
			electricity_price: input.electricity_price,
			utilization: input.utilization,
			// The schema requires it, but the API reads an omitted one as 0.
			fixed_costs: input.fixed_costs ?? '0',
			labour_rate: input.labour_rate
		}),
		(environment) => environment.name
	);
	readonly #models = new Resource<Model, ModelInput>(
		'/api/models',
		(input) => ({
			brand: input.brand.trim(),
			name: input.name.trim(),
			power: input.power,
			lifetime: input.lifetime,
			// The schema requires it, but the API reads an omitted one as 0.
			maintenance: input.maintenance ?? '0'
		}),
		(model) => `${model.brand}\u0000${model.name}`
	);

	readonly #machines = new Resource<Machine, MachineSeed>(
		'/api/machines',
		(input, existing) => ({
			nickname: input.nickname.trim(),
			model_id: input.model_id,
			environment_id: input.environment_id,
			purchase_price: input.purchase_price,
			// The schema requires it, but the API reads an omitted one as 0.
			additional_parts: input.additional_parts ?? '0',
			nozzle_diameter: input.nozzle_diameter,
			purchase_date: input.purchase_date ?? null,
			printed_time: input.printed_time,
			// Only the state route changes the state, and the API alone calculates the figures.
			state: existing?.state ?? input.state ?? 'available',
			hourly_cost: existing?.hourly_cost ?? input.hourly_cost ?? CREATED_FIGURES.hourly_cost,
			lifetime_used:
				existing?.lifetime_used ?? input.lifetime_used ?? CREATED_FIGURES.lifetime_used,
			lifetime: existing?.lifetime ?? input.lifetime ?? CREATED_FIGURES.lifetime
		}),
		(machine) => machine.nickname
	);

	constructor(
		environments: EnvironmentInput[] = [],
		models: ModelInput[] = [],
		machines: MachineSeed[] = []
	) {
		for (const input of environments) this.#environments.create(input);
		for (const input of models) this.#models.create(input);
		for (const input of machines) this.#machines.create(input);
	}

	get environments() {
		return this.#environments.items;
	}

	/** Every request body sent to save an environment, in order. */
	get saved() {
		return this.#environments.saved;
	}

	get models() {
		return this.#models.items;
	}

	/** Every request body sent to save a model, in order. */
	get savedModels() {
		return this.#models.saved;
	}

	get machines() {
		return this.#machines.items;
	}

	/** Every request body sent to save a machine's fields, in order. */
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

		if (path === this.#machines.path && request.method() === 'POST') {
			const input = request.postDataJSON() as MachineInput;
			const known =
				this.#models.items.some((model) => model.id === input.model_id) &&
				this.#environments.items.some((environment) => environment.id === input.environment_id);

			if (!known) return FakeApi.#error(route, 422, 'invalid_input');
		}

		return FakeApi.#answerFor(route, path, this.#machines);
	}

	static #answerFor<Item extends { id: number }, Input>(
		route: Route,
		path: string,
		resource: Resource<Item, Input>
	) {
		const request = route.request();
		const method = request.method();
		const id = Number(path.slice(resource.path.length + 1));
		const existing = resource.items.find((item) => item.id === id);

		if (path === resource.path && method === 'GET') {
			return route.fulfill({ json: resource.sorted() });
		}

		if (path === resource.path && method === 'POST') {
			const input = request.postDataJSON() as Input;

			if (resource.taken(input)) return FakeApi.#error(route, 409, 'name_taken');

			resource.saved.push(input);

			return route.fulfill({ status: 201, json: resource.create(input) });
		}

		if (!existing) return FakeApi.#error(route, 404, 'not_found');

		if (method === 'GET') return route.fulfill({ json: existing });

		if (method === 'PUT') {
			const input = request.postDataJSON() as Input;

			if (resource.taken(input, id)) return FakeApi.#error(route, 409, 'name_taken');

			resource.saved.push(input);
			Object.assign(existing, resource.fields(input, existing));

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
