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
type ListKind = components['schemas']['ListKind'];
type NewListValue = components['schemas']['NewListValue'];
type ListValuePatch = components['schemas']['ListValuePatch'];
type ListValueUse = components['schemas']['ListValueUse'];
type NewAttribute = components['schemas']['Attribute'];
type NewAttributeValue = components['schemas']['NewAttributeValueRequest'];
type AttributeValuePatch = components['schemas']['AttributeValuePatch'];
type Settings = components['schemas']['Settings'];
type SettingsPatch = components['schemas']['SettingsPatch'];

/** A list value to start with: its name, its code in a list that gives codes, and the names of the items using it. */
export type ListValueSeed = { name: string; code?: string; uses?: string[] };

/** A list value as the fake API stores it. */
type StoredListValue = { id: number; name: string; code: string | null; uses: string[] };

const LIST_KINDS: ListKind[] = [
	'collection',
	'product_category',
	'material_category',
	'filament_kind',
	'file_type'
];
const CODED_KINDS: ListKind[] = ['collection', 'product_category'];

/** An attribute to start with: its name, its type and its values, in order. */
export type AttributeSeed = NewAttribute & {
	values?: Array<{ name: string; code?: string; shade?: string }>;
};

/** An attribute value as the fake API stores it. */
type StoredAttributeValue = { id: number; name: string; code: string; shade?: string | null };

/** An attribute as the fake API stores it, with its values in order. */
type StoredAttribute = NewAttribute & { id: number; values: StoredAttributeValue[] };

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

	/** The shared settings, the API's defaults until changed. */
	readonly settings: Settings = {
		shown_cost: 'median',
		loss_factor: '1.05',
		overhead_factor: '1.3',
		direct_target_margin: '0.7',
		reseller_target_margin: '0.45',
		lifetime_warning: '0.8',
		list_rows_per_page: 15,
		table_rows_per_page: 10,
		length_unit: 'cm',
		mass_unit: 'g',
		power_unit: 'W',
		duration_unit: 'min'
	};

	readonly #lists = new Map<ListKind, StoredListValue[]>(LIST_KINDS.map((kind) => [kind, []]));
	// One sequence for every list, as an identifier names a value of one list only.
	#nextListValueId = 1;

	readonly #attributes: StoredAttribute[] = [];
	#nextAttributeId = 1;
	#nextAttributeValueId = 1;

	constructor(
		environments: NewEnvironment[] = [],
		models: NewModel[] = [],
		machines: MachineSeed[] = [],
		suppliers: NewSupplier[] = [],
		lists: Partial<Record<ListKind, ListValueSeed[]>> = {},
		attributes: AttributeSeed[] = []
	) {
		for (const body of environments) this.#environments.create(body);
		for (const body of models) this.#models.create(body);
		for (const body of machines) this.#machines.create(body);
		for (const body of suppliers) this.#suppliers.create(body);
		for (const [kind, seeds] of Object.entries(lists) as Array<[ListKind, ListValueSeed[]]>) {
			for (const { name, code, uses = [] } of seeds) {
				this.#valuesOf(kind).push({ id: this.#nextListValueId++, name, code: code ?? null, uses });
			}
		}
		for (const { values = [], ...attribute } of attributes) {
			const stored: StoredAttribute = { ...attribute, id: this.#nextAttributeId++, values: [] };

			for (const { name, code, shade } of values) {
				stored.values.push({
					id: this.#nextAttributeValueId++,
					name,
					code: code ?? FakeApi.#abbreviateWords(name, stored.values),
					shade
				});
			}
			this.#attributes.push(stored);
		}
	}

	/** The attributes, each with its values in order. */
	get attributes() {
		return this.#attributes;
	}

	/** The values of a list, with the names of the items using each one. */
	listValues(kind: ListKind) {
		return this.#valuesOf(kind);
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
		if (path === '/api/lists' || path.startsWith('/api/lists/'))
			return this.#answerForLists(route, path);
		if (path === '/api/attributes' || path.startsWith('/api/attributes/'))
			return this.#answerForAttributes(route, path);
		if (path === '/api/settings') return this.#answerForSettings(route);

		return FakeApi.#error(route, 404, 'not_found');
	}

	/** The settings route: the settings, and a change to some of them; a page size must be a whole number above 0. */
	#answerForSettings(route: Route) {
		const request = route.request();

		if (request.method() === 'GET') return route.fulfill({ json: this.settings });

		if (request.method() === 'PATCH') {
			const patch = request.postDataJSON() as SettingsPatch;
			const sizes = [patch.list_rows_per_page, patch.table_rows_per_page];

			if (sizes.some((size) => size !== undefined && !(Number.isInteger(size) && size > 0)))
				return FakeApi.#error(route, 422, 'invalid_input');

			Object.assign(this.settings, patch);

			return route.fulfill({ json: this.settings });
		}

		return FakeApi.#error(route, 405, 'method_not_allowed');
	}

	#valuesOf(kind: ListKind) {
		return this.#lists.get(kind) ?? [];
	}

	/** The list routes: the lists with their sizes, and each list's values with their uses. */
	#answerForLists(route: Route, path: string) {
		const request = route.request();
		const method = request.method();

		if (path === '/api/lists') {
			return route.fulfill({
				json: LIST_KINDS.map((kind) => ({ kind, size: this.#valuesOf(kind).length }))
			});
		}

		const [, kind, id, uses] = /^\/api\/lists\/([a-z_]+)(?:\/(\d+)(\/uses)?)?$/.exec(path) ?? [];

		if (!LIST_KINDS.includes(kind as ListKind)) return FakeApi.#error(route, 404, 'not_found');

		const values = this.#valuesOf(kind as ListKind);
		const coded = CODED_KINDS.includes(kind as ListKind);
		const shown = (value: StoredListValue) => ({ ...value, uses: value.uses.length });

		if (id === undefined) {
			if (method === 'GET') {
				const records = values.toSorted((a, b) => a.name.localeCompare(b.name)).map(shown);

				return route.fulfill({ json: { records, total: records.length } });
			}

			const body = request.postDataJSON() as NewListValue;
			const name = body.name.trim();
			const code = coded ? (body.code?.trim() ?? FakeApi.#abbreviate(name, values)) : null;
			const refusal = FakeApi.#listValueRefusal(values, { id: 0, name, code });

			if (refusal) return FakeApi.#error(route, refusal.status, refusal.code);

			const value = { id: this.#nextListValueId++, name, code, uses: [] };

			values.push(value);

			return route.fulfill({ status: 201, json: shown(value) });
		}

		const value = values.find((item) => item.id === Number(id));

		if (!value) return FakeApi.#error(route, 404, 'not_found');

		if (uses) {
			const listed: ListValueUse[] = value.uses.map((name, index) => ({
				item: 'product',
				item_id: index + 1,
				name
			}));

			return route.fulfill({ json: listed });
		}

		if (method === 'GET') return route.fulfill({ json: shown(value) });

		if (method === 'PATCH') {
			const patch = request.postDataJSON() as ListValuePatch;
			const changed = {
				...value,
				name: patch.name?.trim() ?? value.name,
				code: coded ? (patch.code?.trim() ?? value.code) : null
			};
			const refusal = FakeApi.#listValueRefusal(values, changed);

			if (refusal) return FakeApi.#error(route, refusal.status, refusal.code);

			Object.assign(value, changed);

			return route.fulfill({ json: shown(value) });
		}

		if (method === 'DELETE') {
			values.splice(values.indexOf(value), 1);

			return route.fulfill({ status: 204 });
		}

		return FakeApi.#error(route, 405, 'method_not_allowed');
	}

	/** Why the API refuses a list value, if it does: a blank name or code, or one another value already has. */
	static #listValueRefusal(
		values: Array<{ id: number; name: string; code: string | null }>,
		value: { id: number; name: string; code: string | null }
	) {
		const others = values.filter((other) => other.id !== value.id);

		if (value.name === '' || value.code === '') {
			return { status: 422, code: 'invalid_input' as const };
		}

		if (others.some((other) => other.name === value.name)) {
			return { status: 409, code: 'name_taken' as const };
		}

		if (value.code !== null && others.some((other) => other.code === value.code)) {
			return { status: 409, code: 'code_taken' as const };
		}

		return undefined;
	}

	/** The code the API makes from a name: its first three letters in capitals, numbered from 2 on a clash. */
	static #abbreviate(name: string, values: StoredListValue[]) {
		const code = [...name]
			.filter((character) => /\p{L}/u.test(character))
			.slice(0, 3)
			.join('')
			.toUpperCase();
		const taken = (candidate: string) => values.some((value) => value.code === candidate);

		if (!taken(code)) return code;

		let number = 2;

		while (taken(`${code}${number}`)) number++;

		return `${code}${number}`;
	}

	/** The attribute routes: the attributes, sorted by name, and each attribute's values, in order. */
	#answerForAttributes(route: Route, path: string) {
		const request = route.request();
		const method = request.method();
		const shownAttribute = ({ id, name, kind }: StoredAttribute) => ({ id, name, kind, uses: 0 });
		const shownValue = (value: StoredAttributeValue) => ({ ...value, uses: 0 });
		const [, id, values, valueId] =
			/^\/api\/attributes(?:\/(\d+)(\/values)?(?:\/(\d+))?)?$/.exec(path) ?? [];

		if (id === undefined) {
			if (method === 'GET') {
				const records = this.#attributes
					.toSorted((a, b) => a.name.localeCompare(b.name))
					.map(shownAttribute);

				return route.fulfill({ json: { records, total: records.length } });
			}

			const body = request.postDataJSON() as NewAttribute;
			const attribute = { ...body, name: body.name.trim(), id: 0, values: [] };
			const refusal = FakeApi.#attributeRefusal(this.#attributes, attribute);

			if (refusal) return FakeApi.#error(route, refusal.status, refusal.code);

			attribute.id = this.#nextAttributeId++;
			this.#attributes.push(attribute);

			return route.fulfill({ status: 201, json: shownAttribute(attribute) });
		}

		const attribute = this.#attributes.find((item) => item.id === Number(id));

		if (!attribute) return FakeApi.#error(route, 404, 'not_found');

		if (values === undefined) {
			if (method === 'GET') return route.fulfill({ json: shownAttribute(attribute) });

			if (method === 'PATCH') {
				const name = (request.postDataJSON() as { name: string }).name.trim();
				const refusal = FakeApi.#attributeRefusal(this.#attributes, { ...attribute, name });

				if (refusal) return FakeApi.#error(route, refusal.status, refusal.code);

				attribute.name = name;

				return route.fulfill({ json: shownAttribute(attribute) });
			}

			if (method === 'DELETE') {
				this.#attributes.splice(this.#attributes.indexOf(attribute), 1);

				return route.fulfill({ status: 204 });
			}

			return FakeApi.#error(route, 405, 'method_not_allowed');
		}

		if (valueId === undefined) {
			if (method === 'GET') return route.fulfill({ json: attribute.values.map(shownValue) });

			const body = request.postDataJSON() as NewAttributeValue;
			const name = body.name.trim();
			const value = {
				id: 0,
				name,
				code: body.code?.trim() ?? FakeApi.#abbreviateWords(name, attribute.values),
				shade: body.shade
			};
			const refusal = FakeApi.#listValueRefusal(attribute.values, value);

			if (refusal) return FakeApi.#error(route, refusal.status, refusal.code);

			value.id = this.#nextAttributeValueId++;
			attribute.values.push(value);

			return route.fulfill({ status: 201, json: shownValue(value) });
		}

		const value = attribute.values.find((item) => item.id === Number(valueId));

		if (!value) return FakeApi.#error(route, 404, 'not_found');

		if (method === 'GET') return route.fulfill({ json: shownValue(value) });

		if (method === 'PATCH') {
			const patch = request.postDataJSON() as AttributeValuePatch;
			const changed = {
				...value,
				name: patch.name?.trim() ?? value.name,
				code: patch.code?.trim() ?? value.code,
				shade: patch.shade === undefined ? value.shade : patch.shade
			};
			const refusal = FakeApi.#listValueRefusal(attribute.values, changed);

			if (refusal) return FakeApi.#error(route, refusal.status, refusal.code);

			Object.assign(value, changed);

			return route.fulfill({ json: shownValue(value) });
		}

		if (method === 'DELETE') {
			attribute.values.splice(attribute.values.indexOf(value), 1);

			return route.fulfill({ status: 204 });
		}

		return FakeApi.#error(route, 405, 'method_not_allowed');
	}

	/** Why the API refuses an attribute, if it does: a blank name, or one another attribute already has. */
	static #attributeRefusal(attributes: StoredAttribute[], attribute: StoredAttribute) {
		if (attribute.name === '') return { status: 422, code: 'invalid_input' as const };

		if (attributes.some((other) => other.id !== attribute.id && other.name === attribute.name)) {
			return { status: 409, code: 'name_taken' as const };
		}

		return undefined;
	}

	/**
	 * The code the API makes from an attribute value's name: the first two letters of each word in capitals, numbered
	 * from 2 on a clash.
	 */
	static #abbreviateWords(name: string, values: Array<{ code: string | null }>) {
		const code = name
			.split(/\s+/)
			.map((word) =>
				[...word]
					.filter((character) => /\p{L}/u.test(character))
					.slice(0, 2)
					.join('')
			)
			.join('')
			.toUpperCase();
		const taken = (candidate: string) => values.some((value) => value.code === candidate);

		if (!taken(code)) return code;

		let number = 2;

		while (taken(`${code}${number}`)) number++;

		return `${code}${number}`;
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
