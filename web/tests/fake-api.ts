import type { Page, Route } from '@playwright/test';

import type { components } from '../src/lib/api/schema.js';

type Environment = components['schemas']['EnvironmentRecord'];
type EnvironmentInput = components['schemas']['Environment'];
type ErrorCode = components['schemas']['ErrorCode'];

/** An in-memory stand-in for the API's environment routes, answering as the real API does. */
export class FakeApi {
	readonly environments: Environment[] = [];
	/** Every request body sent to save an environment, in order. */
	readonly saved: EnvironmentInput[] = [];

	#nextId = 1;

	constructor(environments: EnvironmentInput[] = []) {
		for (const input of environments) this.#create(input);
	}

	async install(page: Page) {
		await page.route('**/api/**', (route) => this.#answer(route));
	}

	async #answer(route: Route) {
		const request = route.request();
		const path = new URL(request.url()).pathname;
		const method = request.method();
		const id = Number(/^\/api\/environments\/(\d+)$/.exec(path)?.[1]);
		const existing = this.environments.find((environment) => environment.id === id);

		if (path === '/api/environments' && method === 'GET') {
			const sorted = this.environments.toSorted((a, b) => a.name.localeCompare(b.name));

			return route.fulfill({ json: sorted });
		}

		if (path === '/api/environments' && method === 'POST') {
			const input = request.postDataJSON() as EnvironmentInput;

			if (this.#taken(input.name)) return FakeApi.#error(route, 409, 'name_taken');

			this.saved.push(input);

			return route.fulfill({ status: 201, json: this.#create(input) });
		}

		if (!existing) return FakeApi.#error(route, 404, 'not_found');

		if (method === 'GET') return route.fulfill({ json: existing });

		if (method === 'PUT') {
			const input = request.postDataJSON() as EnvironmentInput;

			if (this.#taken(input.name, id)) return FakeApi.#error(route, 409, 'name_taken');

			this.saved.push(input);
			Object.assign(existing, FakeApi.#fields(input));

			return route.fulfill({ json: existing });
		}

		if (method === 'DELETE') {
			this.environments.splice(this.environments.indexOf(existing), 1);

			return route.fulfill({ status: 204 });
		}

		return FakeApi.#error(route, 405, 'method_not_allowed');
	}

	#create(input: EnvironmentInput) {
		const environment = { id: this.#nextId++, ...FakeApi.#fields(input) };

		this.environments.push(environment);

		return environment;
	}

	#taken(name: string, id?: number) {
		return this.environments.some(
			(environment) => environment.name === name.trim() && environment.id !== id
		);
	}

	static #fields(input: EnvironmentInput) {
		return {
			name: input.name.trim(),
			electricity_price: input.electricity_price,
			utilization: input.utilization,
			fixed_costs: input.fixed_costs ?? '0',
			labour_rate: input.labour_rate
		};
	}

	static #error(route: Route, status: number, code: ErrorCode) {
		return route.fulfill({ status, json: { code } });
	}
}
