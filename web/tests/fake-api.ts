import type { Page, Route } from '@playwright/test';
import { parsePhoneNumberFromString } from 'libphonenumber-js';

import type { components } from '../src/lib/api/schema.js';

type Environment = components['schemas']['EnvironmentRecord'];
type NewEnvironment = components['schemas']['Environment'];
type EnvironmentPatch = components['schemas']['EnvironmentPatch'];
type Model = components['schemas']['MachineModelRecord'];
type NewModel = components['schemas']['MachineModel'];
type ModelPatch = components['schemas']['MachineModelPatch'];
type Machine = components['schemas']['MachineResponse'];
type NewMachine = components['schemas']['Machine'];
type MachinePatch = components['schemas']['MachinePatch'];
type Supplier = components['schemas']['SupplierRecord'];
type NewSupplier = components['schemas']['Supplier'];
type SupplierPatch = components['schemas']['SupplierPatch'];
type ErrorCode = components['schemas']['ErrorCode'];

/** A machine to start with: its fields, and optionally its state and the figures the API would send for it. */
export type MachineSeed = Omit<NewMachine, 'state'> &
	Partial<Pick<Machine, 'state' | 'hourly_cost' | 'lifetime_used' | 'lifetime'>>;

/** The records of one API resource, such as `/api/machine-models`, and how the API stores and orders them. */
class Resource<Item extends { id: number }, New extends object, Patch extends object> {
	readonly items: Item[] = [];
	/** Every request body sent to create or change a record, in order. */
	readonly saved: Array<New | Patch> = [];

	#nextId = 1;

	constructor(
		readonly path: string,
		/** The fields the API sets when a new record omits them. */
		readonly defaults: Partial<Item>,
		/** The text fields, which the API trims. */
		readonly texts: Array<keyof Item & string>,
		/** What must be unique among the records, such as the name. */
		readonly key: (item: Item) => string,
		/** The fields as the API stores them, or `undefined` when it rejects one as `invalid_input`. */
		readonly checked: (fields: Partial<Item>) => Partial<Item> | undefined = (fields) => fields
	) {}

	/** Whether `path` is the resource's list or one of its records. */
	serves(path: string) {
		return path === this.path || path.startsWith(`${this.path}/`);
	}

	/** The fields of a body as the API stores them, its text trimmed; `undefined` when the API rejects one. */
	stored(body: New | Patch) {
		const fields = { ...body } as Record<string, unknown>;

		for (const text of this.texts) {
			if (typeof fields[text] === 'string') fields[text] = fields[text].trim();
		}

		return this.checked(fields as Partial<Item>);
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
	readonly #environments = new Resource<Environment, NewEnvironment, EnvironmentPatch>(
		'/api/environments',
		{ fixed_costs: null },
		['name'],
		(environment) => environment.name
	);
	readonly #models = new Resource<Model, NewModel, ModelPatch>(
		'/api/machine-models',
		{ maintenance_cost: null },
		['brand', 'name'],
		(model) => `${model.brand}\u0000${model.name}`
	);

	readonly #machines = new Resource<Machine, MachineSeed, MachinePatch>(
		'/api/machines',
		// The figures are fixed rather than calculated: the web app only shows what the API calculates.
		{
			additional_parts: null,
			purchase_date: null,
			state: 'available',
			hourly_cost: '0.9692367841',
			lifetime_used: '0',
			lifetime: 'sound'
		},
		['nickname'],
		(machine) => machine.nickname
	);
	readonly #suppliers = new Resource<Supplier, NewSupplier, SupplierPatch>(
		'/api/suppliers',
		{ website: null, email: null, phone: null, note: null },
		['name', 'website', 'email', 'phone', 'note'],
		(supplier) => supplier.name,
		FakeApi.#checkContacts
	);

	constructor(
		environments: NewEnvironment[] = [],
		models: NewModel[] = [],
		machines: MachineSeed[] = [],
		suppliers: NewSupplier[] = []
	) {
		for (const body of environments) this.#environments.create(body);
		for (const body of models) this.#models.create(body);
		for (const body of machines) this.#machines.create(body);
		for (const body of suppliers) this.#suppliers.create(body);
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

	get suppliers() {
		return this.#suppliers.items;
	}

	/** Every request body sent to create or change a supplier, in order. */
	get savedSuppliers() {
		return this.#suppliers.saved;
	}

	async install(page: Page) {
		await page.route('**/api/**', (route) => this.#answer(route));
	}

	#answer(route: Route) {
		const path = new URL(route.request().url()).pathname;

		if (route.request().method() === 'DELETE') this.#deleteMachinesOf(path);

		if (this.#environments.serves(path)) return FakeApi.#answerFor(route, path, this.#environments);
		if (this.#models.serves(path)) return FakeApi.#answerFor(route, path, this.#models);
		if (this.#machines.serves(path)) return this.#answerForMachines(route, path);
		if (this.#suppliers.serves(path)) return FakeApi.#answerFor(route, path, this.#suppliers);

		return FakeApi.#error(route, 404, 'not_found');
	}

	/** Deletes the machines of the model or in the environment deleted at `path`, as the database cascades. */
	#deleteMachinesOf(path: string) {
		const [, kind, id] = /^\/api\/(machine-models|environments)\/(\d+)$/.exec(path) ?? [];

		if (kind === undefined) return;

		const field = kind === 'machine-models' ? 'machine_model_id' : 'environment_id';
		const machines = this.#machines.items;

		machines.splice(0, machines.length, ...machines.filter((item) => item[field] !== Number(id)));
	}

	/** The machine routes: a list filtered by model or environment, and the shared record routes. */
	#answerForMachines(route: Route, path: string) {
		const request = route.request();

		if (path === this.#machines.path && request.method() === 'GET') {
			const query = new URL(request.url()).searchParams;
			const model = query.get('machine_model');
			const environment = query.get('environment');
			const listed = this.#machines
				.sorted()
				.filter(
					(machine) =>
						(model === null || machine.machine_model_id === Number(model)) &&
						(environment === null || machine.environment_id === Number(environment))
				);

			return route.fulfill({ json: listed });
		}

		if (['POST', 'PATCH'].includes(request.method())) {
			const body = request.postDataJSON() as MachinePatch;
			const references = [
				[body.machine_model_id, this.#models.items],
				[body.environment_id, this.#environments.items]
			] as const;

			// A new machine needs both; a change may leave either out.
			if (request.method() === 'POST' && references.some(([id]) => id === undefined)) {
				return FakeApi.#error(route, 422, 'invalid_input');
			}

			if (
				references.some(
					([id, records]) => id !== undefined && !records.some((record) => record.id === id)
				)
			) {
				return FakeApi.#error(route, 422, 'unknown_reference');
			}
		}

		return FakeApi.#answerFor(route, path, this.#machines);
	}

	static #answerFor<Item extends { id: number }, New extends object, Patch extends object>(
		route: Route,
		path: string,
		resource: Resource<Item, New, Patch>
	) {
		const request = route.request();
		const method = request.method();
		const id = Number(path.slice(resource.path.length + 1));
		const existing = resource.items.find((item) => item.id === id);

		if (path === resource.path && method === 'GET') {
			return route.fulfill({ json: { records: resource.sorted(), total: resource.items.length } });
		}

		if (path === resource.path && method === 'POST') {
			const body = request.postDataJSON() as New;
			const fields = resource.stored(body);

			if (!fields) return FakeApi.#error(route, 422, 'invalid_input');

			if (resource.taken({ ...resource.defaults, ...fields } as Item)) {
				return FakeApi.#error(route, 409, 'name_taken');
			}

			resource.saved.push(body);

			return route.fulfill({ status: 201, json: resource.create(body) });
		}

		if (!existing) return FakeApi.#error(route, 404, 'not_found');

		if (method === 'GET') return route.fulfill({ json: existing });

		if (method === 'PATCH') {
			const patch = request.postDataJSON() as Patch;
			const changes = resource.stored(patch);

			if (!changes) return FakeApi.#error(route, 422, 'invalid_input');

			if (resource.taken({ ...existing, ...changes }, id)) {
				return FakeApi.#error(route, 409, 'name_taken');
			}

			resource.saved.push(patch);
			Object.assign(existing, changes);

			return route.fulfill({ json: existing });
		}

		if (method === 'DELETE') {
			resource.items.splice(resource.items.indexOf(existing), 1);

			return route.fulfill({ status: 204 });
		}

		return FakeApi.#error(route, 405, 'method_not_allowed');
	}

	/** A supplier's email as the API checks it, and its phone in the E.164 form the API stores, French by default. */
	static #checkContacts(fields: Partial<Supplier>) {
		if (fields.email && !/^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(fields.email)) return undefined;

		if (!fields.phone) return fields;

		const phone = parsePhoneNumberFromString(fields.phone, 'FR');

		return phone?.isValid() ? { ...fields, phone: phone.number } : undefined;
	}

	static #error(route: Route, status: number, code: ErrorCode) {
		return route.fulfill({ status, json: { code } });
	}
}
