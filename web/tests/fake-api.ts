import type { Page, Route } from '@playwright/test';

import type { components } from '../src/lib/api/schema.js';

type Environment = components['schemas']['EnvironmentRecord'];
type EnvironmentInput = components['schemas']['Environment'];
type Model = components['schemas']['ModelRecord'];
type ModelInput = components['schemas']['Model'];
type ErrorCode = components['schemas']['ErrorCode'];

/** The records of one API resource, such as `/api/models`, and how the API stores and orders them. */
class Resource<Item extends { id: number }, Input> {
	readonly items: Item[] = [];
	/** Every request body sent to save a record, in order. */
	readonly saved: Input[] = [];

	#nextId = 1;

	constructor(
		readonly path: string,
		/** The stored fields of an input, as the API trims and completes them. */
		readonly fields: (input: Input) => Omit<Item, 'id'>,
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

/** An in-memory stand-in for the API's environment and model routes, answering as the real API does. */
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

	constructor(environments: EnvironmentInput[] = [], models: ModelInput[] = []) {
		for (const input of environments) this.#environments.create(input);
		for (const input of models) this.#models.create(input);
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

	async install(page: Page) {
		await page.route('**/api/**', (route) => this.#answer(route));
	}

	#answer(route: Route) {
		const path = new URL(route.request().url()).pathname;

		if (this.#environments.serves(path)) return FakeApi.#answerFor(route, path, this.#environments);
		if (this.#models.serves(path)) return FakeApi.#answerFor(route, path, this.#models);

		return FakeApi.#error(route, 404, 'not_found');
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
			Object.assign(existing, resource.fields(input));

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
