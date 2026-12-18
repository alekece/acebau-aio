import type { Page, Route } from '@playwright/test';
import Big from 'big.js';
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
type Material = components['schemas']['MaterialResponse'];
type NewMaterial = components['schemas']['NewMaterial'];
type MaterialPatch = components['schemas']['MaterialPatch'];
type Filament = components['schemas']['FilamentResponse'];
type NewFilament = components['schemas']['NewFilament'];
type FilamentPatch = components['schemas']['FilamentPatch'];
type Offer = components['schemas']['OfferResponse'];
type NewOffer = components['schemas']['NewOffer'];
type OfferPatch = components['schemas']['OfferPatch'];
type Supplier = components['schemas']['SupplierRecord'];
type NewSupplier = components['schemas']['Supplier'];
type SupplierPatch = components['schemas']['SupplierPatch'];
type StoredFile = components['schemas']['FileRecord'];
type PrintedPiece = components['schemas']['PrintedPieceResponse'];
type NewPrintedPiece = components['schemas']['NewPrintedPiece'];
type PrintedPiecePatch = components['schemas']['PrintedPiecePatch'];
type PrintedPieceVersion = components['schemas']['PrintedPieceVersionRecord'];
type NewPrintedPieceVersion = components['schemas']['NewPrintedPieceVersion'];
type PrintedPieceVersionPatch = components['schemas']['PrintedPieceVersionPatch'];
type PrintProfile = components['schemas']['PrintProfileRecord'];
type NewPrintProfile = components['schemas']['NewPrintProfile'];
type PrintProfilePatch = components['schemas']['PrintProfilePatch'];
type Product = components['schemas']['ProductRecord'];
type NewProduct = components['schemas']['NewProduct'];
type ProductPatch = components['schemas']['ProductPatch'];
type ProductVersion = components['schemas']['ProductVersionRecord'];
type ProductVersionFigures = components['schemas']['ProductVersionFigures'];
type VariantFigures = components['schemas']['ProductVariantFigures'];
type VariantCost = components['schemas']['ProductVariantCost'];
type NewProductVersion = components['schemas']['NewProductVersion'];
type ProductVersionPatch = components['schemas']['ProductVersionPatch'];
type ProductVariant = components['schemas']['ProductVariantRecord'];
type NewProductVariant = components['schemas']['NewProductVariant'];
type ProductVariantPatch = components['schemas']['ProductVariantPatch'];
type ProductVariantCopy = components['schemas']['ProductVariantCopy'];
type ProductVariantValue = components['schemas']['ProductVariantValue'];
type SkuPreviewRequest = components['schemas']['SkuPreviewRequest'];
type RecipeLine = components['schemas']['RecipeLineRecord'];
type NewRecipeLine = components['schemas']['NewRecipeLine'];
type RecipeLinePatch = components['schemas']['RecipeLinePatch'];
type ProductVersionFile = components['schemas']['ProductVersionFileRecord'];
type NewProductVersionFile = components['schemas']['NewProductVersionFile'];
type ProductVersionOption = components['schemas']['ProductVersionOptionRecord'];
type NewProductVersionOption = components['schemas']['NewProductVersionOption'];
type ProductVersionOptionPatch = components['schemas']['ProductVersionOptionPatch'];
type EntryRef = components['schemas']['ReferentialEntryRef'];
type ErrorCode = components['schemas']['ErrorCode'];
type DeletionImpact = components['schemas']['DeletionImpact'];
type Item = components['schemas']['Item'];
type BuiltinReferential = components['schemas']['BuiltinReferential'];
type ReferentialShape = components['schemas']['ReferentialShape'];
type NewReferential = components['schemas']['NewReferential'];
type NewEntry = components['schemas']['NewReferentialEntryRequest'];
type EntryPatch = components['schemas']['ReferentialEntryPatch'];
type Settings = components['schemas']['Settings'];
type SettingsPatch = components['schemas']['SettingsPatch'];

/** An entry to start with: its name, and its code and shade as its referential's shape gives them. */
export type EntrySeed = { name: string; code?: string; shade?: string };

/** A referential the user created to start with: its name, its shape and its entries, in order. */
export type ReferentialSeed = { name: string; shape: ReferentialShape; entries?: EntrySeed[] };

/** An entry as the fake API stores it. */
type StoredEntry = {
	id: number;
	name: string;
	code: string | null;
	shade: string | null;
};

/** A referential as the fake API stores it, with its entries in order. */
type StoredReferential = {
	id: number;
	builtin?: BuiltinReferential;
	name?: string;
	shape: ReferentialShape;
	entries: StoredEntry[];
};

const BUILTIN_SHAPES: Record<BuiltinReferential, ReferentialShape> = {
	collection: 'code',
	product_category: 'code',
	material_category: 'plain',
	filament_kind: 'plain',
	file_type: 'plain'
};

/** A file as the fake API stores it: its record and its content. */
export type FakeFile = { record: StoredFile; content: Buffer };

/**
 * A printed piece to start with: its reference, the description of its version 1, and the name and content of each
 * version's file, from the first; without files, its only version has none.
 */
export type PieceSeed = {
	reference: string;
	description?: string;
	files?: Array<{ name: string; content: Buffer | string }>;
};

/** A printed piece as the fake API stores it, with its versions, from the first. */
export type StoredPiece = {
	id: number;
	reference: string;
	current_version_id: number;
	last_version_number: number;
	versions: PrintedPieceVersion[];
};

/**
 * A product to start with: the names of its category and collection, its own name, and the price of each of its
 * versions, from the first; the last one is current. Its last version has the options given, each an attribute the
 * referentials seed with the names of the values it uses, and the variants given, each by the names of its values in
 * the order of the options.
 */
export type ProductSeed = {
	category: string;
	collection: string;
	name?: string;
	prices?: string[];
	options?: Array<{ attribute: string; values: string[] }>;
	variants?: string[][];
};

/** A product as the fake API stores it, with its versions, from the first, and their files and options. */
export type StoredProduct = Product & {
	versions: ProductVersion[];
	files: ProductVersionFile[];
	options: ProductVersionOption[];
};

/** A variant of a product's version as the fake API stores it, with the product it belongs to. */
export type StoredVariant = ProductVariant & { productId: number };

/** A machine to start with: its fields, and optionally its state and the figures the API would send for it. */
export type MachineSeed = Omit<NewMachine, 'state'> &
	Partial<Pick<Machine, 'state' | 'hourly_cost' | 'lifetime_used' | 'lifetime'>>;

/** The kinds whose deletion the API tells the impact of here, as their routes name them. */
type ImpactKind = 'machine-models' | 'materials' | 'filaments' | 'suppliers';

/** The field of an offer naming an item of each kind; a machine model has no offers. */
const OFFER_FIELDS = {
	'machine-models': undefined,
	materials: 'material_id',
	filaments: 'filament_id',
	suppliers: 'supplier_id'
} as const;

/** The items offers sell, as their routes name them. */
type OfferedKind = 'materials' | 'filaments';

/** A material to start with: its fields, and optionally the figures of its offers the API would send for it. */
export type MaterialSeed = NewMaterial & Partial<Pick<Material, 'best_price' | 'offer_count'>>;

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
	readonly #materials = new Resource<Material, MaterialSeed, MaterialPatch>(
		'/api/materials',
		// The figures are fixed rather than calculated: the web app only shows what the API calculates.
		{ category_id: null, kind: 'component', note: null, best_price: null, offer_count: 0 },
		['name', 'note'],
		(material) => material.name,
		(fields) => this.#materialCategory(fields)
	);
	readonly #filaments = new Resource<Filament, NewFilament, FilamentPatch>(
		'/api/filaments',
		{ kind_id: null, note: null, best_price: null, offer_count: 0 },
		['brand', 'colour', 'note'],
		(filament) => `${filament.brand}\u0000${filament.kind_id}\u0000${filament.colour}`,
		(fields) => this.#filamentKind(fields)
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
		sku_pattern: '{collection}-{category}-{name}-{options}',
		shown_cost: 'best_quality',
		loss_rate: '0.05',
		overhead_rate: '0.3',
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

	readonly #referentials: StoredReferential[] = (
		Object.entries(BUILTIN_SHAPES) as Array<[BuiltinReferential, ReferentialShape]>
	).map(([builtin, shape], index) => ({ id: index + 1, builtin, shape, entries: [] }));
	#nextReferentialId = this.#referentials.length + 1;
	// One sequence for every referential, as an identifier names an entry of one referential only.
	#nextEntryId = 1;

	/** The stored files, by identifier. */
	readonly files = new Map<number, FakeFile>();
	readonly pieces: StoredPiece[] = [];
	readonly products: StoredProduct[] = [];
	readonly variants: StoredVariant[] = [];
	/** The lines of the variants' recipes, from the oldest; whether one is packaging is told again as it is sent. */
	readonly recipeLines: RecipeLine[] = [];
	readonly variantFigures = new Map<number, VariantFigures>();
	readonly variantCosts = new Map<number, VariantCost>();
	recipeCostPreview: components['schemas']['RecipeCostPreview'] = {
		missing: 'material_without_offer'
	};
	/** The print profiles of the piece versions, from the oldest. */
	readonly printProfiles: PrintProfile[] = [];
	/** Every request body sent to create or change a print profile, in order. */
	readonly savedProfiles: Array<NewPrintProfile | PrintProfilePatch> = [];
	/** The offers of the materials and filaments, from the oldest, with the unit price the API calculates. */
	readonly offers: Offer[] = [];
	/** Every request body sent to create or change an offer, in order. */
	readonly savedOffers: Array<NewOffer | OfferPatch> = [];
	#nextOfferId = 1;
	#nextProfileId = 1;
	#nextFileId = 1;
	#nextPieceId = 1;
	#nextVersionId = 1;
	#nextProductId = 1;
	#nextProductVersionId = 1;
	#nextOptionId = 1;
	#nextVariantId = 1;
	#nextRecipeLineId = 1;

	constructor(
		environments: NewEnvironment[] = [],
		models: NewModel[] = [],
		machines: MachineSeed[] = [],
		suppliers: NewSupplier[] = [],
		builtins: Partial<Record<BuiltinReferential, EntrySeed[]>> = {},
		referentials: ReferentialSeed[] = [],
		pieces: PieceSeed[] = [],
		materials: MaterialSeed[] = [],
		products: ProductSeed[] = [],
		filaments: NewFilament[] = []
	) {
		for (const body of environments) this.#environments.create(body);
		for (const body of models) this.#models.create(body);
		for (const body of machines) this.#machines.create(body);
		for (const body of suppliers) this.#suppliers.create(body);
		for (const body of materials) this.#materials.create(body);
		for (const [builtin, seeds] of Object.entries(builtins) as Array<
			[BuiltinReferential, EntrySeed[]]
		>) {
			this.#seed(
				this.#referentials.find((item) => item.builtin === builtin)!,
				seeds
			);
		}
		for (const body of filaments) this.#filaments.create(body);
		for (const { name, shape, entries = [] } of referentials) {
			const referential = { id: this.#nextReferentialId++, name, shape, entries: [] };

			this.#referentials.push(referential);
			this.#seed(referential, entries);
		}
		for (const { reference, description, files = [] } of pieces) {
			const fileIds = files.map(
				({ name, content }) => this.#storeFile(name, Buffer.from(content)).id
			);
			const piece = this.#createPiece({ reference, description, file_id: fileIds[0] });

			for (const file_id of fileIds.slice(1)) this.#addVersion(piece, { file_id });
		}
		for (const seed of products) {
			const { category, collection, name, prices = [], options = [], variants = [] } = seed;
			const product = this.#createProduct({
				category: { name: category },
				collection: { name: collection },
				name
			});

			// Seeded versions take 30 minutes of labour in the first environment, or in one the list leaves out.
			for (const price of prices)
				this.#addProductVersion(product, {
					price,
					labour_time: '1800',
					environment_id: this.#environments.items[0]?.id ?? 0
				});

			const version = product.versions.at(-1);

			if (!version) continue;

			const seeded = options.map(({ attribute, values }) => {
				const referential = this.referentials.find((item) => item.name === attribute)!;
				const entries = values.map((value) =>
					referential.entries.find((entry) => entry.name === value)!
				);
				const option = this.#ordered({
					id: this.#nextOptionId++,
					product_version_id: version.id,
					referential_id: referential.id,
					name: null,
					value_ids: entries.map((entry) => entry.id)
				});

				product.options.push(option);

				return { option, entries };
			});

			for (const names of variants) {
				const values = seeded.map(({ option, entries }, index) => ({
					option_id: option.id,
					value_id: entries.find((entry) => entry.name === names[index])!.id
				}));

				this.#addVariant(product, version, { values });
			}
		}
	}

	#seed(referential: StoredReferential, seeds: EntrySeed[]) {
		for (const { name, code, shade } of seeds) {
			referential.entries.push({
				id: this.#nextEntryId++,
				name,
				code: code ?? FakeApi.#code(referential, name),
				shade: shade ?? null
			});
		}
	}

	/** The referentials the user created, in the order they were created. */
	get referentials() {
		return this.#referentials.filter((referential) => referential.builtin === undefined);
	}

	/** The entries of the built-in referential `builtin`, in order. */
	entries(builtin: BuiltinReferential) {
		return this.#referentials.find((referential) => referential.builtin === builtin)!.entries;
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

	get materials() {
		return this.#materials.items;
	}

	/** Every request body sent to create or change a material, in order. */
	get savedMaterials() {
		return this.#materials.saved;
	}

	get filaments() {
		return this.#filaments.items;
	}

	/** Every request body sent to create or change a filament, in order. */
	get savedFilaments() {
		return this.#filaments.saved;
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

		const impact =
			/^\/api\/(machine-models|materials|filaments|suppliers)\/(\d+)\/deletion-impact$/.exec(path);

		if (impact) return this.#answerForImpact(route, impact[1] as ImpactKind, Number(impact[2]));

		if (route.request().method() === 'DELETE') {
			const refusal = this.#replace(route, path);

			if (refusal) return refusal;
			this.#deleteMachinesOf(path);
			this.#deleteOffersOf(path);
			this.#deleteRecipeLinesOf(path);
		}

		const environmentImpact = /^\/api\/environments\/(\d+)\/deletion-impact$/.exec(path);

		if (environmentImpact)
			return this.#answerForEnvironmentImpact(route, Number(environmentImpact[1]));
		const environment = /^\/api\/environments\/(\d+)$/.exec(path);

		if (environment && route.request().method() === 'DELETE')
			return this.#deleteEnvironment(route, Number(environment[1]));
		if (this.#environments.serves(path)) return FakeApi.#answerFor(route, path, this.#environments);
		const modelProfiles = /^\/api\/machine-models\/(\d+)\/print-profiles$/.exec(path);

		if (modelProfiles) {
			const id = Number(modelProfiles[1]);

			if (!this.#models.items.some((model) => model.id === id)) {
				return FakeApi.#error(route, 404, 'not_found');
			}

			const json = this.printProfiles
				.filter((profile) => profile.machine_model_id === id)
				.map((profile) => {
					const piece = this.pieces.find((item) =>
						item.versions.some((version) => version.id === profile.printed_piece_version_id)
					)!;
					const version = piece.versions.find(
						(item) => item.id === profile.printed_piece_version_id
					)!;

					return {
						id: profile.id,
						printed_piece_reference: piece.reference,
						version_number: version.number
					};
				});

			return route.fulfill({ json });
		}

		if (this.#models.serves(path)) return FakeApi.#answerFor(route, path, this.#models);
		if (this.#machines.serves(path)) return this.#answerForMachines(route, path);
		const itemOffers = /^\/api\/(materials|filaments)\/(\d+)\/offers(?:\/(\d+))?$/.exec(path);

		if (itemOffers) {
			const [, kind, item, offer] = itemOffers;

			return this.#answerForOffers(route, kind as OfferedKind, Number(item), offer);
		}

		if (this.#materials.serves(path)) return FakeApi.#answerFor(route, path, this.#materials);
		if (path === '/api/filaments/brands') {
			const brands = [...new Set(this.filaments.map((filament) => filament.brand))].sort();

			return route.fulfill({ json: brands.map((name) => ({ name })) });
		}
		if (path === '/api/filaments/colours') {
			const colours = new Map(
				this.filaments.map((filament) => [`${filament.colour}\u0000${filament.shade}`, filament])
			);
			const json = [...colours.values()]
				.map((filament) => ({ name: filament.colour, shade: filament.shade }))
				.toSorted((a, b) => a.name.localeCompare(b.name) || a.shade.localeCompare(b.shade));

			return route.fulfill({ json });
		}
		if (this.#filaments.serves(path)) return FakeApi.#answerFor(route, path, this.#filaments);
		const supplierOffers = /^\/api\/suppliers\/(\d+)\/offers$/.exec(path);

		if (supplierOffers) return this.#answerForSupplierOffers(route, Number(supplierOffers[1]));
		if (this.#suppliers.serves(path)) return FakeApi.#answerFor(route, path, this.#suppliers);
		if (path === '/api/referentials' || path.startsWith('/api/referentials/'))
			return this.#answerForReferentials(route, path);
		if (path.startsWith('/api/files')) return this.#answerForFiles(route, path);
		if (path.startsWith('/api/printed-pieces')) return this.#answerForPieces(route, path);
		if (path.startsWith('/api/products')) return this.#answerForProducts(route, path);
		if (path === '/api/settings') return this.#answerForSettings(route);

		return FakeApi.#error(route, 404, 'not_found');
	}

	/** The offer routes of the material or filament `itemId`; a change of its offers calculates its figures again. */
	#answerForOffers(route: Route, kind: OfferedKind, itemId: number, offerId: string | undefined) {
		const request = route.request();
		const method = request.method();
		const resource = kind === 'materials' ? this.#materials : this.#filaments;
		const item = resource.items.find((existing) => existing.id === itemId);

		if (!item) return FakeApi.#error(route, 404, 'not_found');

		const offers = this.offers.filter((offer) => FakeApi.#offerItem(offer) === `${kind}/${itemId}`);

		if (offerId === undefined && method === 'GET') return route.fulfill({ json: offers });

		const offer = offers.find((item) => item.id === Number(offerId));

		if (offerId !== undefined && !offer) return FakeApi.#error(route, 404, 'not_found');

		if (offer && method === 'DELETE') {
			this.offers.splice(this.offers.indexOf(offer), 1);
			this.#price(kind, item);

			return route.fulfill({ status: 204 });
		}

		if (method !== (offer ? 'PATCH' : 'POST'))
			return FakeApi.#error(route, 405, 'method_not_allowed');

		const body = request.postDataJSON() as OfferPatch;
		// A filament's lot is a spool of 1 kg, in grams.
		const fields = { ...offer, ...(kind === 'filaments' && { quantity_per_lot: '1000' }), ...body };

		if (!fields.supplier_id || !fields.lot_price || !fields.quantity_per_lot) {
			return FakeApi.#error(route, 422, 'invalid_input');
		}

		if (!this.#suppliers.items.some((supplier) => supplier.id === fields.supplier_id)) {
			return FakeApi.#error(route, 422, 'unknown_reference');
		}

		this.savedOffers.push(body);

		if (!offer)
			return route.fulfill({ status: 201, json: this.addOffer(itemId, fields as NewOffer, kind) });

		Object.assign(offer, FakeApi.#storedOffer(offer.id, kind, itemId, fields as NewOffer));
		this.#price(kind, item);

		return route.fulfill({ json: offer });
	}

	/** The offers of the supplier `supplierId` with the name of their item, by item name, then from the oldest. */
	#answerForSupplierOffers(route: Route, supplierId: number) {
		if (!this.#suppliers.items.some((supplier) => supplier.id === supplierId)) {
			return FakeApi.#error(route, 404, 'not_found');
		}

		const json = this.offers
			.filter((offer) => offer.supplier_id === supplierId)
			.map((offer) => ({ ...offer, item_name: this.#offeredName(offer) }))
			.toSorted((a, b) => a.item_name.localeCompare(b.item_name) || a.id - b.id);

		return route.fulfill({ json });
	}

	/** The name of the material or filament an offer sells. */
	#offeredName(offer: Offer) {
		if (offer.material_id)
			return this.materials.find((item) => item.id === offer.material_id)!.name;

		return this.#filamentName(this.filaments.find((item) => item.id === offer.filament_id)!);
	}

	/** A filament's name, from its brand, its kind's name and its colour. */
	#filamentName(filament: Filament) {
		const kind = this.entries('filament_kind').find((entry) => entry.id === filament.kind_id)?.name;

		return [filament.brand, kind, filament.colour].filter(Boolean).join(' ');
	}

	/**
	 * Deletes the offers of a supplier, material or filament deleted at `path`, then calculates their items' figures
	 * again.
	 */
	#deleteOffersOf(path: string) {
		const [, kind, id] = /^\/api\/(suppliers|materials|filaments)\/(\d+)$/.exec(path) ?? [];

		if (id === undefined) return;

		const field = (
			{ suppliers: 'supplier_id', materials: 'material_id', filaments: 'filament_id' } as const
		)[kind as 'suppliers' | 'materials' | 'filaments'];
		const kept = this.offers.filter((offer) => offer[field] !== Number(id));

		this.offers.splice(0, this.offers.length, ...kept);
		for (const material of this.materials) this.#price('materials', material);
		for (const filament of this.filaments) this.#price('filaments', filament);
	}

	/** Deletes the recipe lines using the material or filament deleted at `path`. */
	#deleteRecipeLinesOf(path: string) {
		const [, kind, id] = /^\/api\/(materials|filaments)\/(\d+)$/.exec(path) ?? [];

		if (id === undefined) return;

		this.#deleteRecipeLines((line) =>
			kind === 'materials'
				? line.kind === 'material' && line.material_id === Number(id)
				: line.kind === 'printed_piece' && line.filament_id === Number(id)
		);
	}

	/** Adds an offer to the material, or the filament, `itemId` as the API stores it, and returns it. */
	addOffer(itemId: number, fields: NewOffer, kind: OfferedKind = 'materials') {
		const offer = FakeApi.#storedOffer(this.#nextOfferId++, kind, itemId, fields);
		const resource = kind === 'materials' ? this.#materials : this.#filaments;

		this.offers.push(offer);
		this.#price(
			kind,
			resource.items.find((item) => item.id === itemId)!
		);

		return offer;
	}

	/** An offer of the material or filament `itemId` as the API stores it, with its unit price. */
	static #storedOffer(id: number, kind: OfferedKind, itemId: number, fields: NewOffer): Offer {
		return {
			brand: null,
			link: null,
			...fields,
			id,
			material_id: kind === 'materials' ? itemId : null,
			filament_id: kind === 'filaments' ? itemId : null,
			unit_price: new Big(fields.lot_price).div(fields.quantity_per_lot).toString()
		};
	}

	/** The item an offer sells, such as `materials/1`. */
	static #offerItem(offer: Offer) {
		return offer.material_id ? `materials/${offer.material_id}` : `filaments/${offer.filament_id}`;
	}

	/**
	 * Sets the item's best price and number of offers from its offers, as the API calculates them: per unit of a
	 * material, per kilogram of a filament.
	 */
	#price(kind: OfferedKind, item: Material | Filament) {
		const prices = this.offers
			.filter((offer) => FakeApi.#offerItem(offer) === `${kind}/${item.id}`)
			.map((offer) => (kind === 'materials' ? offer.unit_price! : offer.lot_price));

		item.offer_count = prices.length;
		item.best_price = prices.reduce<string | null>(
			(best, price) => (best === null || new Big(price).lt(best) ? price : best),
			null
		);
	}

	/** The file routes: storing a file from a multipart form, reading it, downloading and replacing its content. */
	#answerForFiles(route: Route, path: string) {
		const request = route.request();
		const method = request.method();

		if (path === '/api/files' && method === 'POST') {
			const sent = FakeApi.#sentFile(request.postDataBuffer());

			if (!sent) return FakeApi.#error(route, 422, 'invalid_input');

			return route.fulfill({ status: 201, json: this.#storeFile(sent.name, sent.content) });
		}

		const [, id, content] = /^\/api\/files\/(\d+)(\/content)?$/.exec(path) ?? [];
		const file = this.files.get(Number(id));

		if (!file) return FakeApi.#error(route, 404, 'not_found');

		if (!content && method === 'GET') return route.fulfill({ json: file.record });

		if (content && method === 'GET') {
			return route.fulfill({
				body: file.content,
				headers: {
					'content-type': 'application/octet-stream',
					'content-disposition': `attachment; filename="${file.record.name}"`
				}
			});
		}

		if (content && method === 'PUT') {
			const sent = FakeApi.#sentFile(request.postDataBuffer());

			if (!sent) return FakeApi.#error(route, 422, 'invalid_input');

			file.content = sent.content;
			file.record = { ...file.record, name: sent.name, size: String(sent.content.length) };

			return route.fulfill({ json: file.record });
		}

		return FakeApi.#error(route, 405, 'method_not_allowed');
	}

	#storeFile(name: string, content: Buffer) {
		const record = {
			id: this.#nextFileId++,
			name,
			size: String(content.length),
			added_at: new Date().toISOString()
		};

		this.files.set(record.id, { record, content });

		return record;
	}

	/** The name and content of the `file` field of a multipart body, or `undefined` when it has none. */
	static #sentFile(body: Buffer | null) {
		if (!body) return undefined;

		const boundary = body.subarray(0, body.indexOf('\r\n'));
		const headersEnd = body.indexOf('\r\n\r\n');
		const name = /name="file"; filename="([^"]+)"/.exec(body.subarray(0, headersEnd).toString());
		const end = body.indexOf(Buffer.concat([Buffer.from('\r\n'), boundary]), headersEnd);

		if (!name || headersEnd < 0 || end < 0) return undefined;

		return { name: name[1], content: body.subarray(headersEnd + 4, end) };
	}

	/** The version of `piece` that is current. */
	currentOf(piece: StoredPiece) {
		return piece.versions.find((version) => version.id === piece.current_version_id)!;
	}

	/** The printed piece routes: the list, each piece, and its versions. */
	#answerForPieces(route: Route, path: string) {
		const request = route.request();
		const method = request.method();
		const shown = (piece: StoredPiece): PrintedPiece => {
			const profiles = this.#profilesOf(piece.current_version_id);
			// The best rated profile, then the fastest, as the API picks it.
			const best = profiles.toSorted(
				(a, b) => b.quality - a.quality || Number(a.printing_time) - Number(b.printing_time)
			)[0];

			return {
				id: piece.id,
				reference: piece.reference,
				current_version: this.currentOf(piece),
				last_version_number: piece.last_version_number,
				profile_count: profiles.length,
				best_profile: best ?? null
			};
		};

		if (path === '/api/printed-pieces') {
			if (method === 'GET') {
				const records = this.pieces
					.toSorted((a, b) => a.reference.localeCompare(b.reference))
					.map(shown);

				return route.fulfill({ json: { records, total: records.length } });
			}

			const body = request.postDataJSON() as NewPrintedPiece;
			const refusal =
				this.#referenceRefusal(body.reference) ??
				FakeApi.#descriptionRefusal(body.description) ??
				this.#fileRefusal(body.file_id);

			if (refusal) return FakeApi.#error(route, refusal.status, refusal.code);

			return route.fulfill({ status: 201, json: shown(this.#createPiece(body)) });
		}

		const [, id, versions, versionId, profiles, profileId] =
			/^\/api\/printed-pieces\/(\d+)(\/versions(?:\/(\d+)(\/profiles(?:\/(\d+))?)?)?)?$/.exec(
				path
			) ?? [];
		const piece = this.pieces.find((item) => item.id === Number(id));

		if (!piece) return FakeApi.#error(route, 404, 'not_found');

		if (profiles) {
			return this.#answerForProfiles(route, piece, Number(versionId), profileId);
		}

		if (versionId) return this.#answerForVersion(route, piece, Number(versionId));

		if (versions && method === 'GET') return route.fulfill({ json: piece.versions });

		if (versions && method === 'POST') {
			const { copy_from, copy_print_profiles = true } =
				request.postDataJSON() as NewPrintedPieceVersion;
			const source = piece.versions.find((version) => version.id === copy_from);

			if (copy_from != null && !source) return FakeApi.#error(route, 404, 'not_found');

			const file = source?.file_id ? this.files.get(source.file_id) : undefined;
			const copy = file && this.#storeFile(file.record.name, file.content);
			const added = this.#addVersion(piece, {
				description: source?.description ?? null,
				file_id: copy?.id ?? null
			});

			if (source && copy_print_profiles) {
				for (const profile of this.#profilesOf(source.id)) {
					this.printProfiles.push({
						...profile,
						id: this.#nextProfileId++,
						printed_piece_version_id: added.id
					});
				}
			}

			return route.fulfill({ status: 201, json: added });
		}

		if (method === 'GET') return route.fulfill({ json: shown(piece) });

		if (method === 'PATCH') {
			const patch = request.postDataJSON() as PrintedPiecePatch;
			const refusal =
				patch.reference === undefined
					? undefined
					: this.#referenceRefusal(patch.reference, piece.id);

			if (refusal) return FakeApi.#error(route, refusal.status, refusal.code);

			if (
				patch.current_version_id !== undefined &&
				!piece.versions.some((version) => version.id === patch.current_version_id)
			) {
				return FakeApi.#error(route, 422, 'unknown_reference');
			}

			if (patch.reference) piece.reference = patch.reference.trim();
			if (patch.current_version_id) piece.current_version_id = patch.current_version_id;

			return route.fulfill({ json: shown(piece) });
		}

		if (method === 'DELETE') {
			for (const version of piece.versions) this.#deleteVersionData(version);
			this.pieces.splice(this.pieces.indexOf(piece), 1);

			return route.fulfill({ status: 204 });
		}

		return FakeApi.#error(route, 405, 'method_not_allowed');
	}

	/** The routes of one version: changing its description or file, and deleting it. */
	#answerForVersion(route: Route, piece: StoredPiece, id: number) {
		const request = route.request();
		const version = piece.versions.find((item) => item.id === id);

		if (!version) return FakeApi.#error(route, 404, 'not_found');

		if (request.method() === 'PATCH') {
			const patch = request.postDataJSON() as PrintedPieceVersionPatch;
			const refusal =
				FakeApi.#descriptionRefusal(patch.description) ?? this.#fileRefusal(patch.file_id);

			if (refusal) return FakeApi.#error(route, refusal.status, refusal.code);

			if (patch.file_id !== undefined && patch.file_id !== version.file_id) {
				this.#deleteFileOf(version);
				version.file_id = patch.file_id;
			}
			if (patch.description !== undefined) version.description = patch.description?.trim() || null;

			return route.fulfill({ json: version });
		}

		if (request.method() === 'DELETE') {
			const replacementId = new URL(request.url()).searchParams.get('replacement_id');
			const replacement = piece.versions.find(
				(item) => item !== version && item.id === Number(replacementId)
			);

			if (replacementId !== null && !replacement) {
				return FakeApi.#error(route, 422, 'unknown_reference');
			}
			if (piece.current_version_id === id && piece.versions.length > 1) {
				if (!replacement) return FakeApi.#error(route, 422, 'replacement_required');

				piece.current_version_id = replacement.id;
			}
			if (replacement) {
				const taken = this.recipeLines.filter(
					(line) =>
						line.kind === 'printed_piece' &&
						line.printed_piece_version_id === id &&
						this.recipeLines.some(
							(other) =>
								other.kind === 'printed_piece' &&
								other.printed_piece_version_id === replacement.id &&
								other.product_variant_id === line.product_variant_id &&
								other.filament_id === line.filament_id
						)
				);

				if (taken.length > 0) {
					return route.fulfill({
						status: 409,
						json: {
							code: 'replacement_duplicates',
							items: taken.map((line) => ({
								kind: 'recipe_line',
								id: line.id,
								label: piece.reference,
								parents: [{ kind: 'product_variant', id: line.product_variant_id }]
							}))
						}
					});
				}

				for (const line of this.recipeLines) {
					if (line.kind === 'printed_piece' && line.printed_piece_version_id === id) {
						line.printed_piece_version_id = replacement.id;
					}
				}
			}

			this.#deleteVersionData(version);
			piece.versions.splice(piece.versions.indexOf(version), 1);

			if (piece.versions.length === 0) this.pieces.splice(this.pieces.indexOf(piece), 1);

			return route.fulfill({ status: 204 });
		}

		return FakeApi.#error(route, 405, 'method_not_allowed');
	}

	/** Creates the piece with its version 1, current, holding the description and file given. */
	#createPiece({ reference, description, file_id }: NewPrintedPiece) {
		const piece = {
			id: this.#nextPieceId++,
			reference: reference.trim(),
			current_version_id: 0,
			last_version_number: 0,
			versions: []
		};

		this.pieces.push(piece);
		this.#addVersion(piece, { description, file_id });

		return piece;
	}

	/** Adds the piece's version numbered after the last number it gave, which becomes current. */
	#addVersion(piece: StoredPiece, fields: PrintedPieceVersionPatch) {
		const version = {
			id: this.#nextVersionId++,
			printed_piece_id: piece.id,
			number: ++piece.last_version_number,
			description: fields.description?.trim() || null,
			file_id: fields.file_id ?? null
		};

		piece.versions.push(version);
		piece.current_version_id = version.id;

		return version;
	}

	#deleteFileOf(version: PrintedPieceVersion) {
		if (version.file_id) this.files.delete(version.file_id);
	}

	/** Deletes the file and print profiles of the version, as deleting it does. */
	#deleteVersionData(version: PrintedPieceVersion) {
		this.#deleteFileOf(version);

		const kept = this.printProfiles.filter(
			(profile) => profile.printed_piece_version_id !== version.id
		);

		this.printProfiles.splice(0, this.printProfiles.length, ...kept);
		this.#deleteRecipeLines(
			(line) => line.kind === 'printed_piece' && line.printed_piece_version_id === version.id
		);
	}

	/** The print profiles of the version `version`, by machine model and nozzle diameter. */
	#profilesOf(version: number) {
		return this.printProfiles
			.filter((profile) => profile.printed_piece_version_id === version)
			.toSorted(
				(a, b) =>
					a.machine_model_id - b.machine_model_id ||
					Number(a.nozzle_diameter) - Number(b.nozzle_diameter)
			);
	}

	/** The print profile routes of the version `id` of the piece: listing, adding, changing and deleting them. */
	#answerForProfiles(route: Route, piece: StoredPiece, id: number, profileId?: string) {
		const request = route.request();
		const method = request.method();

		if (!piece.versions.some((version) => version.id === id)) {
			return FakeApi.#error(route, 404, 'not_found');
		}

		if (!profileId && method === 'GET') return route.fulfill({ json: this.#profilesOf(id) });

		const existing = profileId
			? this.printProfiles.find(
					(profile) => profile.id === Number(profileId) && profile.printed_piece_version_id === id
				)
			: undefined;

		if (profileId && !existing) return FakeApi.#error(route, 404, 'not_found');

		if (method === 'DELETE' && existing) {
			this.printProfiles.splice(this.printProfiles.indexOf(existing), 1);

			return route.fulfill({ status: 204 });
		}

		if (!['POST', 'PATCH'].includes(method))
			return FakeApi.#error(route, 405, 'method_not_allowed');

		const body = request.postDataJSON() as NewPrintProfile | PrintProfilePatch;
		const profile = {
			id: existing?.id ?? this.#nextProfileId,
			printed_piece_version_id: id,
			pieces_per_plate: 1,
			...existing,
			...body
		} as PrintProfile;

		if (!this.#models.items.some((model) => model.id === profile.machine_model_id)) {
			return FakeApi.#error(route, 422, 'unknown_reference');
		}

		if (
			this.printProfiles.some(
				(other) =>
					other.id !== profile.id &&
					other.printed_piece_version_id === id &&
					other.machine_model_id === profile.machine_model_id &&
					Number(other.nozzle_diameter) === Number(profile.nozzle_diameter)
			)
		) {
			return FakeApi.#error(route, 409, 'profile_taken');
		}

		this.savedProfiles.push(body);

		if (existing) {
			Object.assign(existing, profile);

			return route.fulfill({ json: existing });
		}

		this.#nextProfileId++;
		this.printProfiles.push(profile);

		return route.fulfill({ status: 201, json: profile });
	}

	/** Why the API refuses a piece's reference, if it does: blank, or another piece's. */
	#referenceRefusal(reference: string, id?: number) {
		if (reference.trim() === '') return { status: 422, code: 'invalid_input' as const };

		if (this.pieces.some((piece) => piece.reference === reference.trim() && piece.id !== id)) {
			return { status: 409, code: 'name_taken' as const };
		}

		return undefined;
	}

	/** Why the API refuses a description, if it does: blank text rather than none. */
	static #descriptionRefusal(description: string | null | undefined) {
		if (typeof description === 'string' && description.trim() === '') {
			return { status: 422, code: 'invalid_input' as const };
		}

		return undefined;
	}

	/** Why the API refuses a file for a version, if it does: it does not exist. */
	#fileRefusal(id: number | null | undefined) {
		if (id != null && !this.files.has(id)) {
			return { status: 422, code: 'unknown_reference' as const };
		}

		return undefined;
	}

	/** The current version of `product`. */
	currentVersionOf(product: StoredProduct) {
		return product.versions.find((version) => version.id === product.current_version_id);
	}

	/** The files of the version `version`, with their names and types. */
	filesOf(product: StoredProduct, version: ProductVersion) {
		return product.files
			.filter((file) => file.product_version_id === version.id)
			.map((file) => ({
				name: this.files.get(file.id)?.record.name,
				type: this.entries('file_type').find((entry) => entry.id === file.file_type_id)?.name
			}));
	}

	/** The options of the version `version`, each with the names of its attribute and values. */
	optionsOf(product: StoredProduct, version: ProductVersion) {
		return product.options
			.filter((option) => option.product_version_id === version.id)
			.map((option) => {
				const attribute = this.referentials.find((item) => item.id === option.referential_id);

				return {
					name: option.name,
					attribute: attribute?.name,
					values: option.value_ids.map(
						(id) => attribute?.entries.find((entry) => entry.id === id)?.name
					)
				};
			});
	}

	/** The product routes: the list, each product, its versions and their files and options. */
	#answerForProducts(route: Route, path: string) {
		const request = route.request();
		const method = request.method();
		const shown = (product: StoredProduct): Product => ({
			id: product.id,
			category_id: product.category_id,
			collection_id: product.collection_id,
			name: product.name,
			code: product.code,
			current_version_id: product.current_version_id,
			last_version_number: product.last_version_number
		});

		if (path.endsWith('/recipe-cost-preview'))
			return route.fulfill({ json: this.recipeCostPreview });
		if (path === '/api/products/current-version-figures') {
			return route.fulfill({
				json: this.products.flatMap((product) => {
					const version = this.currentVersionOf(product);
					return version ? [this.#versionFigures(version)] : [];
				})
			});
		}
		if (path === '/api/products') {
			if (method === 'GET') {
				const records = this.products.map(shown);

				return route.fulfill({ json: { records, total: records.length } });
			}

			const body = request.postDataJSON() as NewProduct;
			const product = this.#createProduct(body);

			if (this.#productTaken(product)) {
				this.products.pop();

				return FakeApi.#error(route, 409, 'name_taken');
			}

			return route.fulfill({ status: 201, json: shown(product) });
		}

		const [, id, versionId, part, partId, action, lineId] =
			/^\/api\/products\/(\d+)(?:\/versions(?:\/(\d+)(?:\/(files|options|variants|figures)(?:\/(\d+|sku)(?:\/(sku|copies|recipe-lines|figures|cost)(?:\/(\d+))?)?)?)?)?)?$/.exec(
				path
			) ?? [];
		const product = this.products.find((item) => item.id === Number(id));

		if (!product) return FakeApi.#error(route, 404, 'not_found');

		if (path.endsWith('/versions')) {
			if (method === 'GET') return route.fulfill({ json: product.versions });

			const body = request.postDataJSON() as NewProductVersion;
			const previous = this.currentVersionOf(product);

			const environments = this.#environments.items;
			const labourTime = body.labour_time ?? previous?.labour_time;
			const environmentId =
				body.environment_id ??
				previous?.environment_id ??
				(environments.length === 1 ? environments[0].id : undefined);

			if (
				(!previous && body.price === undefined) ||
				labourTime === undefined ||
				environmentId === undefined
			)
				return FakeApi.#error(route, 422, 'invalid_input');

			const added = this.#addProductVersion(product, {
				price: body.price ?? previous?.price,
				reseller_divider: body.reseller_divider ?? previous?.reseller_divider,
				labour_time: labourTime,
				environment_id: environmentId,
				description: body.description === undefined ? previous?.description : body.description
			});

			if (body.copy_files && previous) {
				const copy = (fileId: number) => this.#copyFile(fileId);

				if (previous.model_file_id) added.model_file_id = copy(previous.model_file_id);
				for (const file of product.files.filter(
					(item) => item.product_version_id === previous.id
				)) {
					product.files.push({ ...file, id: copy(file.id), product_version_id: added.id });
				}
			}
			// Copying the variants copies every option too, rather than only those whose values they take.
			if ((body.copy_options || body.copy_variants) && previous) {
				const copies = new Map<number, number>();

				for (const option of product.options.filter(
					(item) => item.product_version_id === previous.id
				)) {
					copies.set(option.id, this.#nextOptionId);
					product.options.push({
						...option,
						id: this.#nextOptionId++,
						product_version_id: added.id
					});
				}
				for (const variant of body.copy_variants
					? this.variants.filter((item) => item.product_version_id === previous.id)
					: []) {
					this.#copyRecipe(variant.id, this.#nextVariantId);
					this.variants.push({
						...variant,
						id: this.#nextVariantId++,
						product_version_id: added.id,
						photo_file_id: variant.photo_file_id && this.#copyFile(variant.photo_file_id),
						values: variant.values.map((value) => ({
							...value,
							option_id: copies.get(value.option_id)!
						}))
					});
				}
			}

			return route.fulfill({ status: 201, json: added });
		}

		if (versionId) {
			const version = product.versions.find((item) => item.id === Number(versionId));

			if (!version) return FakeApi.#error(route, 404, 'not_found');

			if (part === 'figures') return route.fulfill({ json: this.#versionFigures(version) });
			if (part === 'files') return this.#answerForProductFiles(route, product, version, partId);
			if (part === 'options') return this.#answerForOptions(route, product, version, partId);
			if (part === 'variants') {
				if (action === 'figures')
					return route.fulfill({
						json: this.#versionFigures(version).variants.find(
							(v) => v.product_variant_id === Number(partId)
						)
					});
				if (action === 'cost')
					return route.fulfill({
						json: this.variantCosts.get(Number(partId)) ?? {
							product_variant_id: Number(partId),
							complete: true,
							recipe_lines: [],
							labour_cost: null,
							manufacturing_cost: null
						}
					});
				return this.#answerForVariants(route, product, version, partId, action, lineId);
			}

			if (method === 'GET') return route.fulfill({ json: version });

			if (method === 'PATCH') {
				const patch = request.postDataJSON() as ProductVersionPatch;
				const refusal =
					FakeApi.#descriptionRefusal(patch.description) ?? this.#fileRefusal(patch.model_file_id);

				if (refusal) return FakeApi.#error(route, refusal.status, refusal.code);

				if (patch.model_file_id !== undefined) {
					if (version.model_file_id) this.files.delete(version.model_file_id);
					version.model_file_id = patch.model_file_id;
				}
				if (patch.price !== undefined) version.price = patch.price;
				if (patch.reseller_divider !== undefined) version.reseller_divider = patch.reseller_divider;
				if (patch.labour_time !== undefined) version.labour_time = patch.labour_time;
				if (patch.environment_id !== undefined) version.environment_id = patch.environment_id;
				if (patch.description !== undefined)
					version.description = patch.description?.trim() || null;

				return route.fulfill({ json: version });
			}

			if (method === 'DELETE') {
				const replacementId = new URL(request.url()).searchParams.get('replacement_id');
				const replacement = product.versions.find(
					(item) => item !== version && item.id === Number(replacementId)
				);

				if (replacementId !== null && !replacement) {
					return FakeApi.#error(route, 422, 'unknown_reference');
				}
				if (product.current_version_id === version.id && product.versions.length > 1) {
					if (!replacement) return FakeApi.#error(route, 422, 'replacement_required');

					product.current_version_id = replacement.id;
				}

				this.#deleteProductVersion(product, version);

				return route.fulfill({ status: 204 });
			}

			return FakeApi.#error(route, 405, 'method_not_allowed');
		}

		if (method === 'GET') return route.fulfill({ json: shown(product) });

		if (method === 'PATCH') {
			const patch = request.postDataJSON() as ProductPatch;
			const changed = {
				...product,
				category_id: patch.category
					? this.#entryId('product_category', patch.category)
					: product.category_id,
				collection_id: patch.collection
					? this.#entryId('collection', patch.collection)
					: product.collection_id,
				name: patch.name === undefined ? product.name : patch.name?.trim() || null,
				code:
					patch.name === null
						? null
						: (product.code ?? patch.name?.trim().slice(0, 3).toUpperCase() ?? null),
				current_version_id: patch.current_version_id ?? product.current_version_id
			};

			if (!product.versions.some((version) => version.id === changed.current_version_id)) {
				return FakeApi.#error(route, 422, 'unknown_reference');
			}

			if (this.#productTaken(changed)) return FakeApi.#error(route, 409, 'name_taken');

			Object.assign(product, changed);

			return route.fulfill({ json: shown(product) });
		}

		if (method === 'DELETE') {
			this.#deleteProduct(product);

			return route.fulfill({ status: 204 });
		}

		return FakeApi.#error(route, 405, 'method_not_allowed');
	}

	/** The routes of a version's files: listing them, adding one with its type, and removing one. */
	#answerForProductFiles(
		route: Route,
		product: StoredProduct,
		version: ProductVersion,
		fileId: string | undefined
	) {
		const request = route.request();
		const files = product.files.filter((file) => file.product_version_id === version.id);

		if (fileId === undefined) {
			if (request.method() === 'GET') return route.fulfill({ json: files });

			const body = request.postDataJSON() as NewProductVersionFile;
			const refusal = this.#fileRefusal(body.file_id);

			if (refusal) return FakeApi.#error(route, refusal.status, refusal.code);

			const file = {
				id: body.file_id,
				product_version_id: version.id,
				file_type_id: this.#entryId('file_type', body.file_type)
			};

			product.files.push(file);

			return route.fulfill({ status: 201, json: file });
		}

		const file = files.find((item) => item.id === Number(fileId));

		if (!file) return FakeApi.#error(route, 404, 'not_found');

		if (request.method() === 'DELETE') {
			product.files.splice(product.files.indexOf(file), 1);
			this.files.delete(file.id);

			return route.fulfill({ status: 204 });
		}

		return FakeApi.#error(route, 405, 'method_not_allowed');
	}

	/**
	 * The routes of a version's options: listing them from the first added, adding one, changing one, its
	 * values kept in their attribute's order, and deleting one.
	 */
	#answerForOptions(
		route: Route,
		product: StoredProduct,
		version: ProductVersion,
		optionId: string | undefined
	) {
		const request = route.request();
		const options = product.options.filter((option) => option.product_version_id === version.id);

		if (optionId === undefined) {
			if (request.method() === 'GET') {
				return route.fulfill({ json: this.#optionsOf(product, version) });
			}

			const body = request.postDataJSON() as NewProductVersionOption;
			const option: ProductVersionOption = {
				id: 0,
				product_version_id: version.id,
				referential_id: body.referential_id,
				name: body.name?.trim() || null,
				value_ids: body.value_ids ?? []
			};
			const refusal = this.#optionRefusal(option);

			if (refusal) return FakeApi.#error(route, refusal.status, refusal.code);

			const added = this.#ordered({ ...option, id: this.#nextOptionId++ });

			product.options.push(added);

			return route.fulfill({ status: 201, json: added });
		}

		const option = options.find((item) => item.id === Number(optionId));

		if (!option) return FakeApi.#error(route, 404, 'not_found');

		if (request.method() === 'PATCH') {
			const patch = request.postDataJSON() as ProductVersionOptionPatch;
			const changed = {
				...option,
				referential_id: patch.referential_id ?? option.referential_id,
				name: patch.name === undefined ? option.name : patch.name?.trim() || null,
				value_ids:
					patch.value_ids ??
					(patch.referential_id === undefined || patch.referential_id === option.referential_id
						? option.value_ids
						: [])
			};
			const refusal = this.#optionRefusal(changed);

			if (refusal) return FakeApi.#error(route, refusal.status, refusal.code);

			Object.assign(option, this.#ordered(changed));
			this.#deleteVariants((variant) =>
				variant.values.some(
					(value) => value.option_id === option.id && !option.value_ids.includes(value.value_id)
				)
			);

			return route.fulfill({ json: option });
		}

		if (request.method() === 'DELETE') {
			product.options.splice(product.options.indexOf(option), 1);
			this.#deleteVariants((variant) =>
				variant.values.some((value) => value.option_id === option.id)
			);

			return route.fulfill({ status: 204 });
		}

		return FakeApi.#error(route, 405, 'method_not_allowed');
	}

	/**
	 * Why the API refuses an option, if it does: an attribute that does not exist or is built in, or a value that is
	 * none of its attribute's or is repeated.
	 */
	#optionRefusal(option: ProductVersionOption) {
		const attribute = this.#referentials.find((item) => item.id === option.referential_id);

		if (!attribute) return { status: 422, code: 'unknown_reference' as const };

		const known = option.value_ids.every((id) =>
			attribute.entries.some((entry) => entry.id === id)
		);

		if (
			attribute.builtin !== undefined ||
			!known ||
			new Set(option.value_ids).size !== option.value_ids.length
		) {
			return { status: 422, code: 'invalid_input' as const };
		}

		return undefined;
	}

	/** The option with its values in its attribute's order. */
	#ordered(option: ProductVersionOption) {
		const entries =
			this.#referentials.find((item) => item.id === option.referential_id)?.entries ?? [];

		return {
			...option,
			value_ids: entries.filter((entry) => option.value_ids.includes(entry.id)).map(({ id }) => id)
		};
	}

	/** Creates the product, without a version, its category and collection joining their vocabularies by name. */
	#createProduct({ category, collection, name }: NewProduct) {
		const product: StoredProduct = {
			id: this.#nextProductId++,
			category_id: this.#entryId('product_category', category),
			collection_id: this.#entryId('collection', collection),
			name: name?.trim() || null,
			code: name ? name.trim().slice(0, 3).toUpperCase() : null,
			current_version_id: null,
			last_version_number: null,
			versions: [],
			files: [],
			options: []
		};

		this.products.push(product);

		return product;
	}

	/** Adds the product's version numbered after the last number it gave, which becomes current. */
	#addProductVersion(
		product: StoredProduct,
		fields: Pick<ProductVersionPatch, 'price' | 'reseller_divider' | 'description'> &
			Pick<ProductVersion, 'labour_time' | 'environment_id'>
	) {
		const version: ProductVersion = {
			id: this.#nextProductVersionId++,
			product_id: product.id,
			number: (product.last_version_number ?? 0) + 1,
			price: fields.price ?? '0',
			reseller_divider: fields.reseller_divider ?? '2.2',
			labour_time: fields.labour_time,
			environment_id: fields.environment_id,
			description: fields.description?.trim() || null,
			model_file_id: null
		};

		product.versions.push(version);
		product.current_version_id = version.id;
		product.last_version_number = version.number;

		return version;
	}

	/** Whether another product has the category, collection and name of `product`. */
	#productTaken(product: Product) {
		return this.products.some(
			(other) =>
				other.id !== product.id &&
				other.category_id === product.category_id &&
				other.collection_id === product.collection_id &&
				other.name === product.name
		);
	}

	/** The entry of the built-in referential `builtin` that `ref` names, added to it when it lacks a name given. */
	#entryId(builtin: BuiltinReferential, ref: EntryRef) {
		const referential = this.#referentials.find((item) => item.builtin === builtin)!;

		if ('id' in ref) return ref.id;

		const existing = referential.entries.find((entry) => entry.name === ref.name.trim());

		if (existing) return existing.id;

		this.#seed(referential, [{ name: ref.name.trim() }]);

		return referential.entries.at(-1)!.id;
	}

	/**
	 * The routes of a version's variants: listing them, those taking an option or value when asked, previewing the SKU
	 * of values, adding one, reading, changing and deleting one, copying one, telling or regenerating its SKU, and the
	 * lines of its recipe.
	 */
	#answerForVariants(
		route: Route,
		product: StoredProduct,
		version: ProductVersion,
		variantId: string | undefined,
		action: string | undefined,
		lineId: string | undefined
	) {
		const request = route.request();
		const method = request.method();
		const variants = this.variants.filter((item) => item.product_version_id === version.id);

		if (variantId === undefined) {
			if (method === 'GET') {
				const query = new URL(request.url()).searchParams;
				const option = query.get('option');
				const value = query.get('value');
				const kept = variants.filter(
					(variant) =>
						(option === null && value === null) ||
						variant.values.some(
							(item) =>
								(option === null || item.option_id === Number(option)) &&
								(value === null || item.value_id === Number(value))
						)
				);

				return route.fulfill({
					json: kept.toSorted(
						(a, b) => Number(a.archived) - Number(b.archived) || (a.sku < b.sku ? -1 : 1)
					)
				});
			}

			const added = this.#addVariant(product, version, request.postDataJSON() as NewProductVariant);

			return 'code' in added
				? FakeApi.#error(route, added.status, added.code)
				: route.fulfill({ status: 201, json: added });
		}

		if (variantId === 'sku') {
			const { values, pattern, excluded_variant_id } = request.postDataJSON() as SkuPreviewRequest;
			const others = variants.filter((item) => item.id !== excluded_variant_id);

			if (this.#valuesRefusal(product, version, values, false))
				return FakeApi.#error(route, 422, 'invalid_input');

			const sku = this.#madeSku(product, version, values, pattern ?? undefined);

			if (sku === undefined) return route.fulfill({ json: { status: 'none' } });

			if (this.#valuesTaken(others, values)) {
				return route.fulfill({ json: { status: 'values_taken', sku } });
			}

			const numbered = FakeApi.#numbered(others, sku);

			return route.fulfill({
				json: numbered === sku ? { status: 'free', sku } : { status: 'numbered', sku: numbered }
			});
		}

		const variant = variants.find((item) => item.id === Number(variantId));

		if (!variant) return FakeApi.#error(route, 404, 'not_found');

		if (action === 'recipe-lines') return this.#answerForRecipeLines(route, variant, lineId);

		if (action === 'copies') {
			const copy = request.postDataJSON() as ProductVariantCopy;
			const characteristics = copy.copy_characteristics ?? true;
			const added = this.#addVariant(product, version, {
				values: copy.values,
				...((copy.copy_recipe ?? true) && { copy_recipe_from: variant.id }),
				...((copy.copy_price ?? true) && { price: variant.price }),
				...(characteristics && {
					photo_file_id: variant.photo_file_id && this.#copyFile(variant.photo_file_id),
					length: variant.length,
					width: variant.width,
					height: variant.height,
					weight: variant.weight
				})
			});

			return 'code' in added
				? FakeApi.#error(route, added.status, added.code)
				: route.fulfill({ status: 201, json: added });
		}

		if (action === 'sku') {
			const sku = this.#madeSku(product, version, variant.values);

			if (sku === undefined) return FakeApi.#error(route, 422, 'invalid_input');
			if (variants.some((other) => other !== variant && other.sku === sku))
				return FakeApi.#error(route, 409, 'sku_taken');

			variant.sku = sku;

			return route.fulfill({ json: variant });
		}

		if (method === 'GET') return route.fulfill({ json: variant });

		if (method === 'PATCH') {
			const patch = request.postDataJSON() as ProductVariantPatch;

			if (patch.values) {
				if (this.#valuesRefusal(product, version, patch.values, true))
					return FakeApi.#error(route, 422, 'invalid_input');
				if (this.#valuesTaken(variants, patch.values, variant))
					return FakeApi.#error(route, 409, 'variant_taken');
			}

			const refusal = this.#fileRefusal(patch.photo_file_id);

			if (refusal) return FakeApi.#error(route, refusal.status, refusal.code);

			if (patch.photo_file_id !== undefined && variant.photo_file_id) {
				this.files.delete(variant.photo_file_id);
			}
			Object.assign(
				variant,
				patch,
				patch.values && { values: this.#inOrder(product, version, patch.values) }
			);

			return route.fulfill({ json: variant });
		}

		if (method === 'DELETE') {
			this.#deleteVariants((item) => item === variant);

			return route.fulfill({ status: 204 });
		}

		return FakeApi.#error(route, 405, 'method_not_allowed');
	}

	/**
	 * Adds a variant to the version with the SKU its values make, numbered when another variant has it; answers why
	 * the API refuses it instead, if it does.
	 */
	#addVariant(product: StoredProduct, version: ProductVersion, body: NewProductVariant) {
		const variants = this.variants.filter((item) => item.product_version_id === version.id);
		const sku = this.#madeSku(product, version, body.values);

		if (this.#valuesRefusal(product, version, body.values, true) || sku === undefined) {
			return { status: 422, code: 'invalid_input' as const };
		}

		if (this.#valuesTaken(variants, body.values)) {
			return { status: 409, code: 'variant_taken' as const };
		}

		if (
			body.copy_recipe_from != null &&
			!this.variants.some((item) => item.id === body.copy_recipe_from)
		) {
			return { status: 422, code: 'unknown_reference' as const };
		}

		const variant: StoredVariant = {
			id: this.#nextVariantId++,
			productId: product.id,
			product_version_id: version.id,
			sku: FakeApi.#numbered(variants, sku),
			archived: false,
			values: this.#inOrder(product, version, body.values),
			photo_file_id: body.photo_file_id ?? null,
			price: body.price ?? null,
			length: body.length ?? null,
			width: body.width ?? null,
			height: body.height ?? null,
			weight: body.weight ?? null
		};

		this.variants.push(variant);
		if (body.copy_recipe_from != null) this.#copyRecipe(body.copy_recipe_from, variant.id);

		return variant;
	}

	#versionFigures(version: ProductVersion): ProductVersionFigures {
		const environment = this.#environments.items.find((item) => item.id === version.environment_id);
		const records = this.variants.filter((v) => v.product_version_id === version.id);
		const variants = records.map(
			(v): VariantFigures =>
				this.variantFigures.get(v.id) ?? {
					product_variant_id: v.id,
					price: v.price ?? version.price,
					reseller_price: new Big(v.price ?? version.price)
						.div(version.reseller_divider)
						.toString(),
					complete: true,
					unpriced_lines: 0,
					manufacturing_cost: null,
					direct_margin: null,
					reseller_margin: null
				}
		);
		const active = variants.filter((_, i) => !records[i].archived);
		function span<T>(values: T[], key: (value: T) => string) {
			values.sort((a, b) => new Big(key(a)).cmp(key(b)));
			return values.length ? { lowest: values[0], highest: values[values.length - 1] } : null;
		}

		return {
			product_version_id: version.id,
			labour_cost: environment
				? new Big(environment.labour_rate).times(version.labour_time).div(3600).toString()
				: null,
			version_reseller_price: new Big(version.price).div(version.reseller_divider).toString(),
			active_variants: active.length,
			unpriced_lines: active.reduce((count, v) => count + v.unpriced_lines, 0),
			variants,
			price: span(
				active.map((v) => v.price),
				(v) => v
			),
			reseller_price: span(
				active.map((v) => v.reseller_price),
				(v) => v
			),
			manufacturing_cost: span(
				active.flatMap((v) => v.manufacturing_cost?.total ?? []),
				(v) => v
			),
			direct_margin: span(
				active.flatMap((v) => v.direct_margin ?? []),
				(v) => v.rate
			),
			reseller_margin: span(
				active.flatMap((v) => v.reseller_margin ?? []),
				(v) => v.rate
			),
			complete: active.every((v) => v.complete)
		};
	}

	/** Adds to the recipe of the variant `target` copies of the lines of the variant `source`. */
	#copyRecipe(source: number, target: number) {
		for (const line of this.recipeLines.filter((item) => item.product_variant_id === source)) {
			this.recipeLines.push({ ...line, id: this.#nextRecipeLineId++, product_variant_id: target });
		}
	}

	/** The recipe line as the API sends it, telling whether it uses a material of the packaging kind. */
	#shownLine(line: RecipeLine): RecipeLine {
		const packaging =
			line.kind === 'material' &&
			this.materials.find((material) => material.id === line.material_id)?.kind === 'packaging';

		return { ...line, packaging };
	}

	/**
	 * Adds the line to the variant's recipe, a printed piece without a version taking its current one; answers why the
	 * API refuses it instead, if it does.
	 */
	addRecipeLine(variant: number, body: NewRecipeLine) {
		const fields =
			body.kind === 'printed_piece'
				? {
						...body,
						printed_piece_version_id:
							body.printed_piece_version_id ??
							this.pieces.find((piece) => piece.id === body.printed_piece_id)?.current_version_id
					}
				: body;
		const refusal = this.#recipeLineRefusal({
			...fields,
			product_variant_id: variant
		} as RecipeLine);

		if (refusal) return refusal;

		const line = {
			...fields,
			id: this.#nextRecipeLineId++,
			product_variant_id: variant,
			packaging: false
		} as RecipeLine;

		this.recipeLines.push(line);

		return this.#shownLine(line);
	}

	/**
	 * Why the API refuses the fields of a line: a count or quantity that is not positive (`invalid_input`), a
	 * piece, version, filament or material that does not exist (`unknown_reference`), or the element of another line
	 * of its variant (`recipe_element_taken`).
	 */
	#recipeLineRefusal(line: RecipeLine) {
		const taken = this.recipeLines.some(
			(other) =>
				other.id !== line.id &&
				other.product_variant_id === line.product_variant_id &&
				(other.kind === 'printed_piece' && line.kind === 'printed_piece'
					? other.printed_piece_version_id === line.printed_piece_version_id &&
						other.filament_id === line.filament_id
					: other.kind === 'material' &&
						line.kind === 'material' &&
						other.material_id === line.material_id)
		);

		if (taken) return { status: 409, code: 'recipe_element_taken' as const };

		if (line.kind === 'printed_piece') {
			if (!Number.isInteger(line.count) || line.count <= 0) {
				return { status: 422, code: 'invalid_input' as const };
			}

			const piece = this.pieces.find((item) => item.id === line.printed_piece_id);

			if (
				!piece?.versions.some((version) => version.id === line.printed_piece_version_id) ||
				!this.filaments.some((filament) => filament.id === line.filament_id)
			) {
				return { status: 422, code: 'unknown_reference' as const };
			}

			return undefined;
		}

		if (!(Number(line.quantity) > 0)) return { status: 422, code: 'invalid_input' as const };
		if (!this.materials.some((material) => material.id === line.material_id)) {
			return { status: 422, code: 'unknown_reference' as const };
		}

		return undefined;
	}

	/**
	 * The routes of a variant's recipe: listing its lines, its printed pieces, then its other materials, then its
	 * packaging, each group from the oldest; adding one; changing and deleting one.
	 */
	#answerForRecipeLines(route: Route, variant: StoredVariant, lineId: string | undefined) {
		const request = route.request();
		const method = request.method();
		const lines = this.recipeLines
			.filter((line) => line.product_variant_id === variant.id)
			.map((line) => this.#shownLine(line));

		if (lineId === undefined) {
			if (method === 'GET') {
				const group = (line: RecipeLine) =>
					line.kind === 'printed_piece' ? 0 : line.packaging ? 2 : 1;

				return route.fulfill({
					json: lines.toSorted((a, b) => group(a) - group(b) || a.id - b.id)
				});
			}

			const added = this.addRecipeLine(variant.id, request.postDataJSON() as NewRecipeLine);

			return 'code' in added
				? FakeApi.#error(route, added.status, added.code)
				: route.fulfill({ status: 201, json: added });
		}

		const line = this.recipeLines.find(
			(item) => item.id === Number(lineId) && item.product_variant_id === variant.id
		);

		if (!line) return FakeApi.#error(route, 404, 'not_found');

		if (method === 'DELETE') {
			this.#deleteRecipeLines((item) => item === line);

			return route.fulfill({ status: 204 });
		}

		if (method !== 'PATCH') return FakeApi.#error(route, 405, 'method_not_allowed');

		const patch = request.postDataJSON() as RecipeLinePatch;

		if (patch.kind !== line.kind) return FakeApi.#error(route, 422, 'recipe_line_kind_mismatch');

		const changed = { ...line, ...patch } as RecipeLine;
		const refusal = this.#recipeLineRefusal(changed);

		if (refusal) return FakeApi.#error(route, refusal.status, refusal.code);

		Object.assign(line, patch);

		return route.fulfill({ json: this.#shownLine(line) });
	}

	/**
	 * Deletes the version with its files, options and variants, and the product with its last version; the last
	 * version left becomes current.
	 */
	#deleteProductVersion(product: StoredProduct, version: ProductVersion) {
		const kept = (item: { product_version_id: number }) => item.product_version_id !== version.id;

		if (version.model_file_id) this.files.delete(version.model_file_id);
		for (const file of product.files.filter((item) => !kept(item))) this.files.delete(file.id);
		product.files = product.files.filter(kept);
		product.options = product.options.filter(kept);
		this.#deleteVariants((variant) => !kept(variant));
		product.versions.splice(product.versions.indexOf(version), 1);

		if (product.versions.length === 0) this.products.splice(this.products.indexOf(product), 1);
		else if (product.current_version_id === version.id) {
			product.current_version_id = product.versions.toSorted((a, b) => b.number - a.number)[0].id;
		}
	}

	/** Deletes the recipe lines `deleted` keeps. */
	#deleteRecipeLines(deleted: (line: RecipeLine) => boolean) {
		const kept = this.recipeLines.filter((line) => !deleted(line));

		this.recipeLines.splice(0, this.recipeLines.length, ...kept);
	}

	/** Deletes the product with its versions, their variants and their files. */
	#deleteProduct(product: StoredProduct) {
		for (const version of product.versions) {
			if (version.model_file_id) this.files.delete(version.model_file_id);
		}
		for (const file of product.files) this.files.delete(file.id);
		this.#deleteVariants((variant) => variant.productId === product.id);
		this.products.splice(this.products.indexOf(product), 1);
	}

	/** Deletes the variants `deleted` keeps, with their photos and recipes. */
	#deleteVariants(deleted: (variant: StoredVariant) => boolean) {
		for (const variant of this.variants.filter(deleted)) {
			if (variant.photo_file_id) this.files.delete(variant.photo_file_id);
			this.#deleteRecipeLines((line) => line.product_variant_id === variant.id);
			this.variants.splice(this.variants.indexOf(variant), 1);
		}
	}

	/** The options of the version, in the order the API lists them, from the first added. */
	#optionsOf(product: StoredProduct, version: ProductVersion) {
		return product.options
			.filter((option) => option.product_version_id === version.id)
			.toSorted((a, b) => a.id - b.id);
	}

	/** The values in the order of the version's options. */
	#inOrder(product: StoredProduct, version: ProductVersion, values: ProductVariantValue[]) {
		return this.#optionsOf(product, version).flatMap(
			(option) => values.find((value) => value.option_id === option.id) ?? []
		);
	}

	/**
	 * Whether the API refuses the values: one of an option the version lacks or of a value the option does not use,
	 * two of the same option, or, when `complete`, an option using values without one.
	 */
	#valuesRefusal(
		product: StoredProduct,
		version: ProductVersion,
		values: ProductVariantValue[],
		complete: boolean
	) {
		const options = this.#optionsOf(product, version).filter((option) => option.value_ids.length);
		const unknown = values.some(
			(value) =>
				!options.some(
					(option) => option.id === value.option_id && option.value_ids.includes(value.value_id)
				)
		);
		const repeated = new Set(values.map((value) => value.option_id)).size !== values.length;

		return unknown || repeated || (complete && values.length !== options.length);
	}

	/** Whether another variant than `except` takes these values. */
	#valuesTaken(variants: StoredVariant[], values: ProductVariantValue[], except?: StoredVariant) {
		const key = (list: ProductVariantValue[]) =>
			list
				.map((value) => `${value.option_id}:${value.value_id}`)
				.toSorted()
				.join(',');

		return variants.some((other) => other !== except && key(other.values) === key(values));
	}

	/**
	 * The SKU the pattern, the settings' by default, makes from the codes of the product and the values, an empty
	 * part leaving out its separator; none when an option using values lacks its value.
	 */
	#madeSku(
		product: StoredProduct,
		version: ProductVersion,
		values: ProductVariantValue[],
		pattern = this.settings.sku_pattern
	) {
		const codeOf = (id: number | null | undefined) =>
			this.#referentials.flatMap((item) => item.entries).find((entry) => entry.id === id)?.code ??
			'';
		const codes = [];

		for (const option of this.#optionsOf(product, version)) {
			if (!option.value_ids.length) continue;

			const value = values.find((item) => item.option_id === option.id);

			if (!value) return undefined;

			codes.push(codeOf(value.value_id));
		}

		const parts: Record<string, string> = {
			collection: codeOf(product.collection_id),
			category: codeOf(product.category_id),
			name: product.code ?? '',
			options: codes.filter(Boolean).join('-')
		};
		const sku = pattern
			.replace(/\{(\w+)\}/g, (_, part: string) => parts[part] ?? '')
			.replace(/([^\p{L}\p{N}])[^\p{L}\p{N}]+/gu, '$1')
			.replace(/^[^\p{L}\p{N}]+|[^\p{L}\p{N}]+$/gu, '');

		return sku || undefined;
	}

	/** The SKU, followed by the smallest number from 2 that keeps it unique among the variants. */
	static #numbered(variants: StoredVariant[], sku: string) {
		const taken = (candidate: string) => variants.some((variant) => variant.sku === candidate);
		let numbered = sku;

		for (let number = 2; taken(numbered); number++) numbered = `${sku}-${number}`;

		return numbered;
	}

	/** Stores a copy of the file `id`, sharing its name and content; answers the copy's identifier. */
	#copyFile(id: number) {
		const file = this.files.get(id)!;

		return this.#storeFile(file.record.name, file.content).id;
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

	/**
	 * The referential routes: the referentials, the built-in ones first, then the others by name, each with its size,
	 * and each referential's entries, in order, with their uses.
	 */
	#answerForReferentials(route: Route, path: string) {
		const request = route.request();
		const method = request.method();
		const shownReferential = ({ id, builtin, name, shape, entries }: StoredReferential) => ({
			id,
			...(builtin === undefined ? { name } : { builtin }),
			shape,
			size: entries.length
		});
		const shownEntry = (entry: StoredEntry) => ({
			...entry,
			uses: this.#entryImpact(entry).length
		});
		const [, id, entries, entryId, impact] =
			/^\/api\/referentials(?:\/(\d+)(\/entries)?(?:\/(\d+))?(\/deletion-impact)?)?$/.exec(path) ??
			[];

		if (id === undefined) {
			if (method === 'GET') {
				const listed = [
					...this.#referentials.filter((referential) => referential.builtin !== undefined),
					...this.referentials.toSorted((a, b) => a.name!.localeCompare(b.name!))
				];

				return route.fulfill({ json: listed.map(shownReferential) });
			}

			const body = request.postDataJSON() as NewReferential;
			const referential = { ...body, name: body.name.trim(), id: 0, entries: [] };
			const refusal = this.#referentialRefusal(referential);

			if (refusal) return FakeApi.#error(route, refusal.status, refusal.code);

			referential.id = this.#nextReferentialId++;
			this.#referentials.push(referential);

			return route.fulfill({ status: 201, json: shownReferential(referential) });
		}

		const referential = this.#referentials.find((item) => item.id === Number(id));

		if (!referential) return FakeApi.#error(route, 404, 'not_found');

		if (entries === undefined) {
			if (impact !== undefined)
				return route.fulfill({ json: this.#referentialImpact(referential) });

			if (method === 'GET') return route.fulfill({ json: shownReferential(referential) });

			if (referential.builtin !== undefined) return FakeApi.#error(route, 422, 'invalid_input');

			if (method === 'PATCH') {
				const name = (request.postDataJSON() as { name: string }).name.trim();
				const refusal = this.#referentialRefusal({ ...referential, name });

				if (refusal) return FakeApi.#error(route, refusal.status, refusal.code);

				referential.name = name;

				return route.fulfill({ json: shownReferential(referential) });
			}

			if (method === 'DELETE') {
				this.#referentials.splice(this.#referentials.indexOf(referential), 1);
				this.#deleteVariants((variant) =>
					variant.values.some((value) =>
						referential.entries.some((entry) => entry.id === value.value_id)
					)
				);
				for (const product of this.products) {
					product.options = product.options.filter(
						(option) => option.referential_id !== referential.id
					);
				}

				return route.fulfill({ status: 204 });
			}

			return FakeApi.#error(route, 405, 'method_not_allowed');
		}

		const stored = referential.entries;

		if (entryId === undefined) {
			if (method === 'GET') return route.fulfill({ json: stored.map(shownEntry) });

			const body = request.postDataJSON() as NewEntry;
			const name = body.name.trim();
			const entry = {
				id: 0,
				name,
				code: body.code?.trim() ?? FakeApi.#code(referential, name),
				shade: body.shade ?? null
			};
			const refusal = FakeApi.#entryRefusal(referential, entry);

			if (refusal) return FakeApi.#error(route, refusal.status, refusal.code);

			entry.id = this.#nextEntryId++;
			stored.push(entry);

			return route.fulfill({ status: 201, json: shownEntry(entry) });
		}

		const entry = stored.find((item) => item.id === Number(entryId));

		if (!entry) return FakeApi.#error(route, 404, 'not_found');

		if (impact) return route.fulfill({ json: this.#entryImpact(entry) });

		if (method === 'GET') return route.fulfill({ json: shownEntry(entry) });

		if (method === 'PATCH') {
			const patch = request.postDataJSON() as EntryPatch;
			const changed = {
				...entry,
				name: patch.name?.trim() ?? entry.name,
				code: patch.code?.trim() ?? entry.code,
				shade: patch.shade === undefined ? entry.shade : patch.shade
			};
			const refusal = FakeApi.#entryRefusal(referential, changed);

			if (refusal) return FakeApi.#error(route, refusal.status, refusal.code);

			Object.assign(entry, changed);

			return route.fulfill({ json: shownEntry(entry) });
		}

		if (method === 'DELETE') {
			const replacementId = new URL(request.url()).searchParams.get('replacement_id');

			if (replacementId === null) {
				const products = this.products
					.filter((product) => [product.category_id, product.collection_id].includes(entry.id))
					.map((product) => this.#productItem(product));

				if (products.length > 0) {
					return route.fulfill({
						status: 422,
						json: { code: 'replacement_required', items: FakeApi.#byKindThenLabel(products) }
					});
				}
				this.#clearUses(entry.id);
			} else {
				const replacement = stored.find(
					(item) => item !== entry && item.id === Number(replacementId)
				);

				if (!replacement) return FakeApi.#error(route, 422, 'unknown_reference');

				const duplicates = this.#moveUses(entry.id, replacement.id);

				if (duplicates.length > 0) {
					return route.fulfill({
						status: 409,
						json: { code: 'replacement_duplicates', items: duplicates }
					});
				}
			}

			stored.splice(stored.indexOf(entry), 1);

			return route.fulfill({ status: 204 });
		}

		return FakeApi.#error(route, 405, 'method_not_allowed');
	}

	/**
	 * What deleting the entry touches, by kind then label, as the API lists it: the products taking it, which require a
	 * replacement, the materials, filaments, version files and options losing it, and the variants taking it.
	 */
	#entryImpact(entry: StoredEntry): DeletionImpact[] {
		const rows: DeletionImpact[] = [
			...this.#materials.items
				.filter((material) => material.category_id === entry.id)
				.map((material) =>
					FakeApi.#row(this.#item('material', material.id, material.name), 'category_id')
				),
			...this.#filaments.items
				.filter((filament) => filament.kind_id === entry.id)
				.map((filament) =>
					FakeApi.#row(
						this.#item('filament', filament.id, `${filament.brand} ${filament.colour}`),
						'kind_id'
					)
				),
			...this.products
				.filter((product) => [product.category_id, product.collection_id].includes(entry.id))
				.map((product) =>
					FakeApi.#row(
						this.#productItem(product),
						product.category_id === entry.id ? 'category_id' : 'collection_id',
						'replacement_required'
					)
				),
			...this.products.flatMap((product) =>
				product.files
					.filter((file) => file.file_type_id === entry.id)
					.map((file) =>
						FakeApi.#row(
							{
								kind: 'product_version_file',
								id: file.id,
								label: this.files.get(file.id)?.record.name ?? '',
								parents: this.#versionItem(product, file.product_version_id).parents.concat({
									kind: 'product_version',
									id: file.product_version_id
								})
							},
							'file_type_id'
						)
					)
			),
			...this.products.flatMap((product) =>
				product.options
					.filter((option) => option.value_ids.includes(entry.id))
					.map((option) => FakeApi.#row(this.#optionItem(product, option), 'value_ids'))
			),
			...this.variants
				.filter((variant) => variant.values.some((value) => value.value_id === entry.id))
				.map((variant) => FakeApi.#row(this.#variantItem(variant), 'value_id', 'deleted'))
		];

		return FakeApi.#byKindThenLabel(rows);
	}

	/** What deleting the attribute `referential` deletes with it: its values, and its options taking their variants. */
	#referentialImpact(referential: StoredReferential): DeletionImpact[] {
		const deleted = (item: Item, takes: Item[] = []): DeletionImpact => ({
			...item,
			effect: 'deleted',
			takes
		});

		return FakeApi.#byKindThenLabel([
			...referential.entries.map((entry) =>
				deleted({ kind: 'referential_entry', id: entry.id, label: entry.name, parents: [] })
			),
			...this.products.flatMap((product) =>
				product.options
					.filter((option) => option.referential_id === referential.id)
					.map((option) =>
						deleted(
							this.#optionItem(product, option),
							this.variants
								.filter((variant) => variant.values.some((value) => value.option_id === option.id))
								.map((variant) => this.#variantItem(variant))
						)
					)
			)
		]);
	}

	static #row(
		item: Item,
		field: DeletionImpact['field'],
		effect: DeletionImpact['effect'] = 'cleared'
	): DeletionImpact {
		return { ...item, effect, field, takes: [] };
	}

	static #byKindThenLabel<Row extends Item>(rows: Row[]) {
		return rows.toSorted((a, b) => a.kind.localeCompare(b.kind) || a.label.localeCompare(b.label));
	}

	#item(kind: Item['kind'], id: number, label: string): Item {
		return { kind, id, label, parents: [] };
	}

	/** A product's name as the API writes it in an item: its category, its collection, then its own name. */
	#productNameOf(product: StoredProduct) {
		const nameOf = (builtin: BuiltinReferential, id: number) =>
			this.entries(builtin).find((entry) => entry.id === id)?.name;

		return [
			nameOf('product_category', product.category_id),
			nameOf('collection', product.collection_id),
			product.name
		]
			.filter(Boolean)
			.join(' ');
	}

	#productItem(product: StoredProduct): Item {
		return this.#item('product', product.id, this.#productNameOf(product));
	}

	/** A version named by its product and number. */
	#versionItem(product: StoredProduct, versionId: number): Item {
		const version = product.versions.find((item) => item.id === versionId)!;

		return {
			kind: 'product_version',
			id: version.id,
			label: `${this.#productNameOf(product)} v${version.number}`,
			parents: [{ kind: 'product', id: product.id }]
		};
	}

	/** An option named by its version, then its own name or its attribute's. */
	#optionItem(product: StoredProduct, option: ProductVersionOption): Item {
		const version = this.#versionItem(product, option.product_version_id);
		const attribute = this.referentials.find((item) => item.id === option.referential_id);

		return {
			kind: 'product_version_option',
			id: option.id,
			label: `${version.label} · ${option.name ?? attribute?.name}`,
			parents: [...version.parents, { kind: 'product_version', id: version.id }]
		};
	}

	/** A variant named by its SKU. */
	#variantItem(variant: StoredVariant): Item {
		return {
			kind: 'product_variant',
			id: variant.id,
			label: variant.sku,
			parents: [
				{ kind: 'product', id: variant.productId },
				{ kind: 'product_version', id: variant.product_version_id }
			]
		};
	}

	/**
	 * Moves every use of the entry `id` to the entry `replacementId`, unless that would make two products, two
	 * filaments or two variants of a version alike; returns the moved items that would be, none once it moved them.
	 */
	#moveUses(id: number, replacementId: number): Item[] {
		const replaced = <Id extends number | null | undefined>(entryId: Id) =>
			(entryId === id ? replacementId : entryId) as Id;
		/** The items that move and end up with the key of another item. */
		const alike = <T>(items: T[], moves: (item: T) => boolean, key: (item: T) => string) =>
			items.filter(
				(item) => moves(item) && items.some((other) => other !== item && key(other) === key(item))
			);
		const duplicates = [
			...alike(
				this.products,
				(product) => [product.category_id, product.collection_id].includes(id),
				(product) =>
					[replaced(product.category_id), replaced(product.collection_id), product.name].join(
						'\u0000'
					)
			).map((product) => this.#productItem(product)),
			...alike(
				this.#filaments.items,
				(filament) => filament.kind_id === id,
				(filament) => this.#filaments.key({ ...filament, kind_id: replaced(filament.kind_id) })
			).map((filament) =>
				this.#item('filament', filament.id, `${filament.brand} ${filament.colour}`)
			),
			...alike(
				this.variants,
				(variant) => variant.values.some((value) => value.value_id === id),
				(variant) =>
					[
						variant.product_version_id,
						...variant.values.map((value) => replaced(value.value_id))
					].join('\u0000')
			).map((variant) => this.#variantItem(variant))
		];

		if (duplicates.length > 0) return duplicates;

		for (const variant of this.variants) {
			for (const value of variant.values) value.value_id = replaced(value.value_id);
		}
		for (const option of this.products.flatMap((product) => product.options)) {
			option.value_ids = [...new Set(option.value_ids.map(replaced))];
		}

		for (const product of this.products) {
			product.category_id = replaced(product.category_id);
			product.collection_id = replaced(product.collection_id);
			for (const file of product.files) file.file_type_id = replaced(file.file_type_id);
		}
		for (const material of this.#materials.items) {
			material.category_id = replaced(material.category_id);
		}
		for (const filament of this.#filaments.items) filament.kind_id = replaced(filament.kind_id);

		return [];
	}

	/** Deletes the variants taking the entry `id` as a value, and clears it from what only uses it. */
	#clearUses(id: number) {
		this.#deleteVariants((variant) => variant.values.some((value) => value.value_id === id));
		for (const product of this.products) {
			for (const option of product.options) {
				option.value_ids = option.value_ids.filter((value) => value !== id);
			}
			for (const file of product.files) {
				if (file.file_type_id === id) file.file_type_id = null;
			}
		}
		for (const material of this.#materials.items) {
			if (material.category_id === id) material.category_id = null;
		}
		for (const filament of this.#filaments.items) {
			if (filament.kind_id === id) filament.kind_id = null;
		}
	}

	/** Why the API refuses a referential, if it does: a blank name, the plain shape, or a name another one has. */
	#referentialRefusal(referential: StoredReferential) {
		if (referential.name === '' || referential.shape === 'plain') {
			return { status: 422, code: 'invalid_input' as const };
		}

		if (
			this.#referentials.some(
				(other) => other.id !== referential.id && other.name === referential.name
			)
		) {
			return { status: 409, code: 'name_taken' as const };
		}

		return undefined;
	}

	/**
	 * Why the API refuses an entry, if it does: a blank name or code, a code or shade its referential's shape does not
	 * give, or a name or code another entry of its referential has.
	 */
	static #entryRefusal(referential: StoredReferential, entry: StoredEntry) {
		const others = referential.entries.filter((other) => other.id !== entry.id);
		const unexpected =
			(referential.shape === 'plain' && entry.code !== null) ||
			(referential.shape !== 'colour' && entry.shade !== null);

		if (entry.name === '' || entry.code === '' || unexpected) {
			return { status: 422, code: 'invalid_input' as const };
		}

		if (others.some((other) => other.name === entry.name)) {
			return { status: 409, code: 'name_taken' as const };
		}

		if (entry.code !== null && others.some((other) => other.code === entry.code)) {
			return { status: 409, code: 'code_taken' as const };
		}

		return undefined;
	}

	/**
	 * The code the API makes from a new entry's name, none in a plain referential: the first three letters of the name
	 * in a built-in referential, the first two letters of each word in another one, in capitals and numbered from 2 on
	 * a clash.
	 */
	static #code(referential: StoredReferential, name: string) {
		if (referential.shape === 'plain') return null;

		const letters = (text: string, count: number) =>
			[...text]
				.filter((character) => /\p{L}/u.test(character))
				.slice(0, count)
				.join('');
		const code = (
			referential.builtin === undefined
				? name
						.split(/\s+/)
						.map((word) => letters(word, 2))
						.join('')
				: letters(name, 3)
		).toUpperCase();
		const taken = (candidate: string) =>
			referential.entries.some((entry) => entry.code === candidate);

		if (!taken(code)) return code;

		let number = 2;

		while (taken(`${code}${number}`)) number++;

		return `${code}${number}`;
	}

	/**
	 * What deleting the model, material, filament or supplier `id` touches, by kind then label: its offers, which are
	 * part of it, and the machines, print profiles and recipe lines naming it.
	 */
	#answerForImpact(route: Route, kind: ImpactKind, id: number) {
		const resource = {
			'machine-models': this.#models,
			materials: this.#materials,
			filaments: this.#filaments,
			suppliers: this.#suppliers
		}[kind];

		if (!resource.items.some((item) => item.id === id))
			return FakeApi.#error(route, 404, 'not_found');

		const deleted = (item: Item, field?: DeletionImpact['field']): DeletionImpact => ({
			...item,
			effect: 'deleted',
			field,
			takes: []
		});
		const offerField = OFFER_FIELDS[kind];
		const offers = this.offers
			.filter((offer) => offerField !== undefined && offer[offerField] === id)
			.map((offer) => deleted(this.#offerAsItem(offer)));
		const touched =
			kind === 'machine-models'
				? [
						...this.#machines.items
							.filter((machine) => machine.machine_model_id === id)
							.map((machine) =>
								deleted(
									{ kind: 'machine', id: machine.id, label: machine.nickname, parents: [] },
									'machine_model_id'
								)
							),
						...this.printProfiles
							.filter((profile) => profile.machine_model_id === id)
							.map((profile) => deleted(this.#profileAsItem(profile), 'machine_model_id'))
					]
				: this.#linesUsing(kind, id).map((line) =>
						deleted(this.#lineAsItem(line), kind === 'materials' ? 'material_id' : 'filament_id')
					);
		const json = [...offers, ...touched].toSorted(
			(a, b) => a.kind.localeCompare(b.kind) || a.label.localeCompare(b.label) || a.id - b.id
		);

		return route.fulfill({ json });
	}

	/** The recipe lines using the material or filament `id`; a supplier has none. */
	#linesUsing(kind: ImpactKind, id: number) {
		return this.recipeLines.filter((line) =>
			kind === 'materials'
				? line.kind === 'material' && line.material_id === id
				: kind === 'filaments' && line.kind === 'printed_piece' && line.filament_id === id
		);
	}

	#offerAsItem(offer: Offer): Item {
		const supplier = this.suppliers.find((item) => item.id === offer.supplier_id)!;

		return {
			kind: 'offer',
			id: offer.id,
			label: `${this.#offeredName(offer)} · ${supplier.name}`,
			parents: [
				offer.material_id
					? { kind: 'material', id: offer.material_id }
					: { kind: 'filament', id: offer.filament_id! }
			]
		};
	}

	#lineAsItem(line: RecipeLine): Item {
		const variant = this.variants.find((item) => item.id === line.product_variant_id)!;
		const product = this.products.find((item) => item.id === variant.productId)!;
		const version = product.versions.find((item) => item.id === variant.product_version_id)!;
		const element =
			line.kind === 'material'
				? this.materials.find((item) => item.id === line.material_id)!.name
				: this.pieces.find((item) => item.id === line.printed_piece_id)!.reference;

		return {
			kind: 'recipe_line',
			id: line.id,
			label: `${this.#productNameOf(product)} v${version.number} · ${variant.sku} · ${element}`,
			parents: [
				{ kind: 'product', id: product.id },
				{ kind: 'product_version', id: version.id },
				{ kind: 'product_variant', id: variant.id }
			]
		};
	}

	#profileAsItem(profile: PrintProfile): Item {
		const piece = this.pieces.find((item) =>
			item.versions.some((version) => version.id === profile.printed_piece_version_id)
		)!;
		const version = piece.versions.find((item) => item.id === profile.printed_piece_version_id)!;
		const model = this.models.find((item) => item.id === profile.machine_model_id)!;
		const nozzle = new Big(profile.nozzle_diameter).div(1000).toString();

		return {
			kind: 'print_profile',
			id: profile.id,
			label: `${piece.reference} v${version.number} · ${model.brand} ${model.name} · ${nozzle} mm`,
			parents: [
				{ kind: 'printed_piece', id: piece.id },
				{ kind: 'printed_piece_version', id: version.id }
			]
		};
	}

	/**
	 * Moves what refers to the model, material or filament deleted at `path` to the one `replacement_id` names, before
	 * the deletion; answers why the API refuses the replacement instead, changing nothing: not another item of the kind
	 * (`unknown_reference`), a material of another unit (`replacement_unit_mismatch`), or lines or profiles the
	 * replacement already has (`replacement_duplicates`).
	 */
	#replace(route: Route, path: string) {
		const [, kind, id] = /^\/api\/(machine-models|materials|filaments)\/(\d+)$/.exec(path) ?? [];
		const replacementId = Number(new URL(route.request().url()).searchParams.get('replacement_id'));

		if (id === undefined || !replacementId) return undefined;

		const resource = {
			'machine-models': this.#models,
			materials: this.#materials,
			filaments: this.#filaments
		}[kind as 'machine-models' | 'materials' | 'filaments'];

		if (replacementId === Number(id) || !resource.items.some((item) => item.id === replacementId)) {
			return FakeApi.#error(route, 422, 'unknown_reference');
		}

		if (kind === 'machine-models') {
			const moved = this.printProfiles.filter((profile) => profile.machine_model_id === Number(id));
			const duplicates = moved.filter((profile) =>
				this.printProfiles.some(
					(other) =>
						other.machine_model_id === replacementId &&
						other.printed_piece_version_id === profile.printed_piece_version_id &&
						other.nozzle_diameter === profile.nozzle_diameter
				)
			);

			if (duplicates.length > 0) {
				const items = duplicates.map((profile) => this.#profileAsItem(profile));

				return FakeApi.#error(route, 409, 'replacement_duplicates', items);
			}

			for (const profile of moved) profile.machine_model_id = replacementId;
			for (const machine of this.#machines.items.filter(
				(item) => item.machine_model_id === Number(id)
			))
				machine.machine_model_id = replacementId;

			return undefined;
		}

		const lines = this.#linesUsing(kind as ImpactKind, Number(id));
		const material = (materialId: number) => this.materials.find((item) => item.id === materialId)!;

		if (kind === 'materials' && material(Number(id)).unit !== material(replacementId).unit) {
			const items = lines.map((line) => this.#lineAsItem(line));

			return FakeApi.#error(route, 422, 'replacement_unit_mismatch', items);
		}

		const moved = (line: RecipeLine): RecipeLine =>
			line.kind === 'material'
				? { ...line, material_id: replacementId }
				: { ...line, filament_id: replacementId };
		// What a line uses, which a variant has once at most.
		const element = (line: RecipeLine) =>
			line.kind === 'material'
				? `material ${line.material_id}`
				: `piece ${line.printed_piece_version_id} ${line.filament_id}`;
		const duplicates = lines.filter((line) =>
			this.recipeLines.some(
				(other) =>
					other.product_variant_id === line.product_variant_id &&
					element(other) === element(moved(line))
			)
		);

		if (duplicates.length > 0) {
			const items = duplicates.map((line) => this.#lineAsItem(line));

			return FakeApi.#error(route, 409, 'replacement_duplicates', items);
		}

		for (const line of lines) Object.assign(line, moved(line));

		return undefined;
	}

	/** Deletes the machines and print profiles of the model deleted at `path`, as the database cascades. */
	#deleteMachinesOf(path: string) {
		const [, id] = /^\/api\/machine-models\/(\d+)$/.exec(path) ?? [];

		if (id === undefined) return;

		const machines = this.#machines.items;
		const profiles = this.printProfiles.filter((item) => item.machine_model_id !== Number(id));

		machines.splice(
			0,
			machines.length,
			...machines.filter((item) => item.machine_model_id !== Number(id))
		);
		this.printProfiles.splice(0, this.printProfiles.length, ...profiles);
	}

	/**
	 * What deleting the environment `id` touches, by kind then label: its machines and the product versions made
	 * there, a version taking its variants, and its product when every version of the product is made there.
	 */
	#answerForEnvironmentImpact(route: Route, id: number) {
		if (!this.#environments.items.some((item) => item.id === id)) {
			return FakeApi.#error(route, 404, 'not_found');
		}

		const byLabel = (a: { label: string }, b: { label: string }) => a.label.localeCompare(b.label);
		const referring = { effect: 'deleted', field: 'environment_id' } as const;
		const machines = this.#machines.items
			.filter((machine) => machine.environment_id === id)
			.map((machine) => ({
				...referring,
				kind: 'machine' as const,
				id: machine.id,
				label: machine.nickname,
				parents: [],
				takes: []
			}));
		const versions = this.products.flatMap((product) =>
			product.versions
				.filter((version) => version.environment_id === id)
				.map((version) => {
					const parents = [{ kind: 'product' as const, id: product.id }];
					const variants = this.variants
						.filter((variant) => variant.product_version_id === version.id)
						.map((variant) => ({
							kind: 'product_variant' as const,
							id: variant.id,
							label: variant.sku,
							parents: [...parents, { kind: 'product_version' as const, id: version.id }]
						}))
						.toSorted(byLabel);
					const whole = product.versions.every((other) => other.environment_id === id);
					const name = this.#productNameOf(product);

					return {
						...referring,
						kind: 'product_version' as const,
						id: version.id,
						label: `${name} v${version.number}`,
						parents,
						takes: [
							...(whole
								? [{ kind: 'product' as const, id: product.id, label: name, parents: [] }]
								: []),
							...variants
						]
					};
				})
		);

		return route.fulfill({ json: [...machines.toSorted(byLabel), ...versions.toSorted(byLabel)] });
	}

	/**
	 * Deletes the environment `id`; its machines and the product versions made there move to the environment
	 * `replacement_id` names, or are deleted with it.
	 */
	#deleteEnvironment(route: Route, id: number) {
		const environments = this.#environments.items;
		const environment = environments.find((item) => item.id === id);

		if (!environment) return FakeApi.#error(route, 404, 'not_found');

		const replacementId = new URL(route.request().url()).searchParams.get('replacement_id');
		const versions = this.products.flatMap((product) =>
			product.versions
				.filter((version) => version.environment_id === id)
				.map((version) => ({ product, version }))
		);
		const machines = this.#machines.items;

		if (replacementId !== null) {
			const replacement = environments.find(
				(item) => item !== environment && item.id === Number(replacementId)
			);

			if (!replacement) return FakeApi.#error(route, 422, 'unknown_reference');

			for (const machine of machines.filter((item) => item.environment_id === id))
				machine.environment_id = replacement.id;
			for (const { version } of versions) version.environment_id = replacement.id;
		} else {
			machines.splice(0, machines.length, ...machines.filter((item) => item.environment_id !== id));
			for (const { product, version } of versions) this.#deleteProductVersion(product, version);
		}

		environments.splice(environments.indexOf(environment), 1);

		return route.fulfill({ status: 204 });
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

	/** A material's category given by its identifier or its name, which adds the category if needed, as the API stores it. */
	#materialCategory(fields: Partial<Material> & Pick<MaterialPatch, 'category'>) {
		const { category, ...stored } = fields;

		if (category === undefined) return stored;

		if (category === null) return { ...stored, category_id: null };

		if ('id' in category) return { ...stored, category_id: category.id };

		const entries = this.entries('material_category');
		let entry = entries.find((existing) => existing.name === category.name);

		if (!entry) {
			entry = { id: this.#nextEntryId++, name: category.name, code: null, shade: null };
			entries.push(entry);
		}

		return { ...stored, category_id: entry.id };
	}

	/** A filament's kind given by its identifier or its name, which adds the kind if needed, as the API stores it. */
	#filamentKind(fields: Partial<Filament> & Pick<FilamentPatch, 'kind'>) {
		const { kind, ...stored } = fields;

		if (kind === undefined) return stored;

		if ('name' in kind && kind.name.trim() === '') return undefined;

		return { ...stored, kind_id: this.#entryId('filament_kind', kind) };
	}

	static #error(route: Route, status: number, code: ErrorCode, items?: Item[]) {
		return route.fulfill({ status, json: { code, items } });
	}
}
