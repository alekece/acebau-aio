import type { Page, Route } from '@playwright/test';

import type { components } from '../src/lib/api/schema.js';

type Environment = components['schemas']['Environment'];
type NewEnvironment = components['schemas']['NewEnvironment'];
type EnvironmentChangeset = components['schemas']['EnvironmentChangeset'];
type Model = components['schemas']['Model'];
type NewModel = components['schemas']['NewModel'];
type ModelChangeset = components['schemas']['ModelChangeset'];
type ErrorCode = components['schemas']['ErrorCode'];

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

/** An in-memory stand-in for the API's environment and model routes, answering as the real API does. */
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

	constructor(environments: NewEnvironment[] = [], models: NewModel[] = []) {
		for (const body of environments) this.#environments.create(body);
		for (const body of models) this.#models.create(body);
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

	async install(page: Page) {
		await page.route('**/api/**', (route) => this.#answer(route));
	}

	#answer(route: Route) {
		const path = new URL(route.request().url()).pathname;

		if (this.#environments.serves(path)) return FakeApi.#answerFor(route, path, this.#environments);
		if (this.#models.serves(path)) return FakeApi.#answerFor(route, path, this.#models);

		return FakeApi.#error(route, 404, 'not_found');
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
