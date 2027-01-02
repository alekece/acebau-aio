<script lang="ts">
	import BoxIcon from '@lucide/svelte/icons/box';
	import FileUpIcon from '@lucide/svelte/icons/file-up';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import SlidersHorizontalIcon from '@lucide/svelte/icons/sliders-horizontal';
	import StoreIcon from '@lucide/svelte/icons/store';
	import Big from 'big.js';
	import { untrack } from 'svelte';
	import { SvelteMap } from 'svelte/reactivity';
	import { toast } from 'svelte-sonner';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { LibraryEntry } from '#lib/files.js';
	import { modelFormat } from '#lib/model-format.js';
	import { Autosave, fresh, settled } from '#lib/autosave.svelte.js';
	import { editableRow, requiredCell } from '#lib/editable-row.js';
	import VersionSelect from '#lib/components/VersionSelect.svelte';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import EmptyState from '#lib/components/EmptyState.svelte';
	import AddRow from '#lib/components/AddRow.svelte';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import DeletionDialog from '#lib/components/DeletionDialog.svelte';
	import LibraryPicker from '#lib/components/LibraryPicker.svelte';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import ModelCard from '#lib/components/ModelCard.svelte';
	import ModelViewer from '#lib/components/ModelViewer.svelte';
	import QualityRating from '#lib/components/QualityRating.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import UrlInput from '#lib/components/UrlInput.svelte';
	import RowEditActions from '#lib/components/RowEditActions.svelte';
	import RowLink from '#lib/components/RowLink.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import * as Table from '#lib/components/ui/table/index.js';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import Section from '#lib/components/Section.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { Deletion } from '#lib/deletion.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';
	import { display } from '#lib/display.svelte.js';

	import { modelName, nozzleText, type Model } from '../../../machines/machines.js';
	import { type Kind } from '../../example.svelte.js';
	import FilamentFields from '../../FilamentFields.svelte';
	import {
		FILAMENT_FIELDS,
		filamentBody,
		filamentForm,
		filamentName,
		kilogramPriceText,
		listFilamentChoices,
		listFilamentKinds,
		type FilamentChoices,
		type FilamentField,
		type FilamentForm,
		type FilamentPatch
	} from '../../filaments.js';
	import MaterialFields from '../../MaterialFields.svelte';
	import {
		listMaterialCategories,
		listMaterials,
		MATERIAL_FIELDS,
		materialBody,
		materialForm,
		quantityUnits,
		unitPriceText,
		type MaterialForm,
		type MaterialPatch,
		type MaterialUnit
	} from '../../materials.js';
	import {
		addOffer as postOffer,
		changeOffer,
		deleteOffer,
		listOffers,
		listSupplierOffers,
		offeredItem,
		type NewOffer,
		type Offer,
		type OfferedItem,
		type OfferPatch,
		type SupplierOffer
	} from '../../offers.js';
	import PieceFields from '../../PieceFields.svelte';
	import {
		addProfile as postProfile,
		changeProfile,
		deleteProfile,
		fileContent,
		linkPieceFile,
		listProfiles,
		newProfileForm,
		pieceDescription,
		pieceForm,
		PROFILE_FIELDS,
		profileBody,
		profileForm,
		profileReady,
		profileUnits,
		readFile,
		type PieceForm,
		type PrintedPieceVersion,
		type ProfileForm,
		type StoredFile
	} from '../../pieces.js';
	import SupplierFields from '../../SupplierFields.svelte';
	import {
		listSuppliers,
		SUPPLIER_FIELDS,
		supplierBody,
		supplierForm,
		type Supplier,
		type SupplierForm,
		type SupplierPatch
	} from '../../suppliers.js';

	/** A print profile of the version shown, from the API. */
	type SavedProfile = ProfileForm & { id: number };
	/** An offer's fields as its row edits them, an empty text standing for a field left blank. */
	type OfferForm = {
		supplier: string;
		brand: string;
		price: string;
		perLot: string;
		spools: number;
		link: string;
	};
	/** An offer as its table shows it; one from the API also has its identifier and the unit price it calculates. */
	type ShownOffer = OfferForm & { id?: number; unitPrice?: string | null };
	/** An offer of the item shown, from the API. */
	type SavedOffer = Required<ShownOffer>;
	/** An offer of the supplier shown, with the item it sells and its price per unit of that item. */
	type SoldOffer = {
		id: number;
		item: OfferedItem;
		name: string;
		brand: string;
		price: string | null;
		priceText: string;
	};

	const OFFER_FIELDS = [
		'supplier',
		'brand',
		'price',
		'perLot',
		'link'
	] as const satisfies ReadonlyArray<keyof OfferForm>;
	/** Filament prices stay per kilogram, independently of the order pack. */
	const FILAMENT_OFFER_FIELDS = ['supplier', 'price', 'spools', 'link'] as const;

	const tabs: Record<Kind, () => string> = {
		pieces: m.components_tab_pieces,
		materials: m.components_tab_materials,
		filaments: m.components_tab_filaments,
		suppliers: m.components_tab_suppliers
	};

	// What the header shows before an item's first save.
	const autosave = new Autosave(() => Promise.resolve());
	// The saves of each piece, material, filament and supplier, by its API address.
	const resourceAutosaves = new SvelteMap<string, Autosave>();

	const kind = $derived(page.params.kind as Kind);
	// The identifier of an item from the API, or the position of an example item in its list.
	const index = $derived(Number(page.params.index));
	const shownAutosave = $derived(
		(kind === 'pieces' && resourceAutosaves.get(pieceResource(index))) ||
			(kind === 'materials' && resourceAutosaves.get(materialResource(index))) ||
			(kind === 'filaments' && resourceAutosaves.get(filamentResource(index))) ||
			(kind === 'suppliers' && resourceAutosaves.get(supplierResource(index))) ||
			autosave
	);
	// The piece comes from the API, found by its identifier in the address, with its versions and its current file.
	let piece = $state<ShownPiece>();
	// Each piece's fields as last saved, by identifier, so a save sends only what changed since.
	const savedPieces = new SvelteMap<number, PieceForm>();
	// The machine models a profile can be for.
	let profileModels = $state<Model[]>([]);
	// Each profile's fields as last saved, by identifier, so a save sends only what changed since.
	const savedProfiles = new SvelteMap<number, ProfileForm>();
	// The material comes from the API, found by its identifier in the address; its fields are edited in place.
	let material = $state<MaterialForm & { id: number }>();
	// The names of the material categories, once loaded.
	let materialCategories = $state<string[]>();
	// Each material's fields as last saved, by identifier, so a save sends only what changed since.
	const savedMaterials = new SvelteMap<number, MaterialForm>();
	// The filament comes from the API, found by its identifier in the address; its fields are edited in place.
	let filament = $state<FilamentForm & { id: number }>();
	// What the filament's fields pick from, once loaded.
	let filamentChoices = $state<FilamentChoices>({ brands: [], kinds: [], colours: [] });
	// Each filament's fields as last saved, by identifier, so a save sends only what changed since.
	const savedFilaments = new SvelteMap<number, FilamentForm>();
	// The offers of the material or filament shown, from the oldest.
	let itemOffers = $state<SavedOffer[]>([]);
	// Each offer's fields as last saved, by identifier, so a save sends only what changed since.
	const savedOffers = new SvelteMap<number, SavedOffer>();
	// The suppliers an offer of the item can come from.
	let offerSuppliers = $state<Supplier[]>([]);
	// The supplier comes from the API, found by its identifier in the address; its fields are edited in place.
	let supplier = $state<SupplierForm & { id: number }>();
	// Each supplier's fields as last saved, by identifier, so a save sends only what changed since.
	const savedSuppliers = new SvelteMap<number, SupplierForm>();
	// The offers of the supplier shown, by item name.
	let sold = $state<SoldOffer[]>([]);
	let loadError = $state<unknown>();
	let loads = 0;

	// The material or filament whose offers are shown.
	const offered = $derived<OfferedItem | undefined>(
		(material && { kind: 'materials', id: material.id }) ||
			(filament && { kind: 'filaments', id: filament.id }) ||
			undefined
	);
	const offers = $derived<ShownOffer[] | undefined>(offered ? itemOffers : undefined);

	// Filter and order saved values so a profile stays in place while its fields are being typed.
	const profileView = new TableView(
		() =>
			piece?.profiles.map((profile, row) => ({
				profile,
				row,
				saved: savedProfiles.get(profile.id) ?? profile
			})) ?? [],
		{
			model: ({ saved: profile }) => {
				const model = profileModels.find((item) => item.id === profile.machine_model_id);
				return model ? modelName(model) : '';
			},
			nozzle: {
				key: ({ saved: profile }) => new Big(profile.nozzle_diameter || 0),
				text: ({ saved: profile }) => (profile.nozzle_diameter ? nozzleText(profile) : '')
			},
			time: {
				key: ({ saved: profile }) => new Big(profile.printing_time || 0),
				text: ({ saved: profile }) =>
					new Big(profile.printing_time || 0)
						.div(
							profileUnits.time().find((unit) => unit.name === display.duration_unit)?.factor ?? 1
						)
						.toFixed()
			},
			mass: {
				key: ({ saved: profile }) => new Big(profile.filament_mass || 0),
				text: ({ saved: profile }) =>
					new Big(profile.filament_mass || 0)
						.div(profileUnits.mass().find((unit) => unit.name === display.mass_unit)?.factor ?? 1)
						.toFixed()
			},
			plate: ({ saved: profile }) => Number(profile.pieces_per_plate),
			quality: ({ saved: profile }) => profile.quality
		},
		'table'
	);
	const offerView = new TableView(
		() => offers ?? [],
		{
			supplier: (offer) => offer.supplier,
			brand: (offer) => offer.brand,
			price: (offer) => new Big(offer.price || 0),
			lot: (offer) => new Big(offer.perLot || 0),
			spools: (offer) => offer.spools,
			unit: {
				// An offer without a unit price sorts after every priced one.
				key: (offer) => new Big(offer.unitPrice ?? Number.MAX_SAFE_INTEGER),
				text: (offer) => (material ? unitPriceText(offer.unitPrice ?? null, material.unit) : '')
			}
		},
		'table'
	);
	const soldView = new TableView(
		() => sold,
		{
			name: (entry) => entry.name,
			brand: (entry) => entry.brand,
			price: {
				// An offer without a price sorts after every priced one.
				key: (entry) => new Big(entry.price ?? Number.MAX_SAFE_INTEGER),
				text: (entry) => entry.priceText
			}
		},
		'table'
	);

	// The title shows the saved name: it changes once the field is left, not at each key.
	let title = $state('');
	let newProfile = $state<ProfileForm | null>(null);
	/** The new profile being saved, which a second confirmation must not send again. */
	let savingProfile: ProfileForm | null = null;
	let newOffer = $state<ShownOffer | null>(null);
	/** The new offer being saved, which a second confirmation must not send again. */
	let savingOffer: ShownOffer | null = null;
	let previewing = $state(false);
	let addingVersion = $state(false);
	let copyDetails = $state(true);
	let copyProfiles = $state(true);
	const previewTitle = $derived(piece ? `${title} · v${piece.current.number}` : '');

	// A new page, even of another kind with the same index, starts from its saved name and shows only its item.
	$effect.pre(() => {
		const shown = kind;
		const id = index;
		const requestedVersion = Number(page.url.searchParams.get('version')) || undefined;

		untrack(() => {
			title = '';
			piece = material = filament = supplier = undefined;
			loadError = undefined;
			if (shown === 'pieces') openPiece(id, requestedVersion);
			if (shown === 'materials') openMaterial(id);
			if (shown === 'filaments') openFilament(id);
			if (shown === 'suppliers') openSupplier(id);
		});
	});

	/** A piece as its page shows it: its fields, its versions, and its current version with its file and profiles. */
	type ShownPiece = {
		id: number;
		form: PieceForm;
		versions: PrintedPieceVersion[];
		/** The number given to its latest version. */
		lastNumber: number;
		current: PrintedPieceVersion;
		file?: StoredFile;
		profiles: SavedProfile[];
	};

	/**
	 * The piece `id` with its versions, and the file and profiles of its current version; when `versionId` names
	 * another existing version, it becomes current first.
	 */
	async function readPiece(id: number, versionId?: number): Promise<ShownPiece> {
		const params = { params: { path: { printed_piece_id: id } } };
		const [record, versions] = await Promise.all([
			ApiError.unwrap(api.GET('/api/printed-pieces/{printed_piece_id}', params)),
			ApiError.unwrap(api.GET('/api/printed-pieces/{printed_piece_id}/versions', params))
		]);
		const requested = versions.find((item) => item.id === versionId);
		const current =
			requested && requested.id !== record.current_version.id
				? (
						await ApiError.unwrap(
							api.PATCH('/api/printed-pieces/{printed_piece_id}', {
								...params,
								body: { current_version_id: requested.id }
							})
						)
					).current_version
				: record.current_version;
		const [file, profiles] = await Promise.all([
			current.file_id ? readFile(current.file_id) : undefined,
			listProfiles(id, current.id)
		]);

		return {
			id,
			form: pieceForm(record.reference, current),
			versions,
			lastNumber: record.last_version_number,
			current,
			file,
			profiles: profiles.map((profile) => ({ ...profileForm(profile), id: profile.id }))
		};
	}

	/** Shows the piece `id` once no save of it is in flight, by this page or one left since. */
	function openPiece(id: number, versionId?: number) {
		const load = ++loads;

		settled(pieceResource(id))
			.then(() =>
				fresh(() =>
					Promise.all([readPiece(id, versionId), ApiError.unwrap(api.GET('/api/machine-models'))])
				)
			)
			.then(
				([loaded, models]) => {
					if (load !== loads) return;

					savedPieces.set(id, loaded.form);
					rememberProfiles(loaded.profiles);
					profileModels = models.records;
					piece = loaded;
					title = loaded.form.reference;
				},
				(error: unknown) => {
					if (load === loads) loadError = error;
				}
			);
	}

	/**
	 * Shows the versions of the piece `id` again with its current one. The fields keep what is being typed, unless
	 * another version became current: then its description and profiles show.
	 */
	async function refreshPiece(id: number) {
		const { versions, lastNumber, current, file, form, profiles } = await readPiece(id);
		const saved = savedPieces.get(id);

		if (piece?.id !== id) return;

		const switched = piece.current.id !== current.id;

		Object.assign(piece, { versions, lastNumber, current, file });
		if (switched) {
			rememberProfiles(profiles);
			piece.profiles = profiles;
			piece.form.description = form.description;
			if (saved) savedPieces.set(id, { ...saved, description: form.description });
		}
	}

	function pieceResource(id: number) {
		return `/api/printed-pieces/${id}`;
	}

	/** Runs `change` of the piece `id` after its earlier saves, its status showing in the header; rejects as it does. */
	function queuePieceChange(id: number, change: (id: number) => Promise<unknown>) {
		return queueChange(pieceResource(id), () => change(id));
	}

	/** Queues `change` of the piece shown after its earlier saves, its status showing in the header. */
	function changePiece(change: (id: number) => Promise<unknown>) {
		if (piece) queuePieceChange(piece.id, change).catch(() => {});
	}

	/**
	 * Sends the field as it was when left: the reference to the piece, the description to its version `version`; the
	 * title then shows the reference as saved.
	 */
	async function savePiece(
		id: number,
		version: number,
		current: PieceForm,
		field: keyof PieceForm
	) {
		const saved = savedPieces.get(id);

		if (!saved || current[field] === saved[field]) return;

		if (field === 'reference') {
			const body = { reference: current.reference };
			const request = api.PATCH('/api/printed-pieces/{printed_piece_id}', {
				params: { path: { printed_piece_id: id } },
				body
			});
			const updated = await ApiError.unwrap(request);

			if (kind === 'pieces' && index === id && piece?.id === id) title = updated.reference;
		} else {
			const body = { description: pieceDescription(current) };

			await ApiError.unwrap(
				api.PATCH('/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}', {
					params: { path: { printed_piece_id: id, printed_piece_version_id: version } },
					body
				})
			);
		}

		savedPieces.set(id, { ...saved, [field]: current[field] });
	}

	/** Makes the version `number` current, then shows it. */
	function chooseVersion(number: number) {
		const version = piece?.versions.find((item) => item.number === number);

		if (!version) return;

		changePiece(async (id) => {
			const body = { current_version_id: version.id };

			await ApiError.unwrap(
				api.PATCH('/api/printed-pieces/{printed_piece_id}', {
					params: { path: { printed_piece_id: id } },
					body
				})
			);
			await refreshPiece(id);
		});
	}

	/**
	 * Adds the piece's next version, starting from the parts of the version shown that were asked for, and shows it
	 * as current.
	 */
	async function addVersion() {
		if (!piece) return;

		const source = piece.current.id;
		const details = copyDetails;
		const profiles = copyProfiles;

		await queuePieceChange(piece.id, async (id) => {
			const request = api.POST('/api/printed-pieces/{printed_piece_id}/versions', {
				params: { path: { printed_piece_id: id } },
				body: {
					copy_from: source,
					copy_description: details,
					copy_file: details,
					copy_print_profiles: profiles
				}
			});

			await ApiError.unwrap(request);
			await refreshPiece(id);
		});
		setTimeout(() => (addingVersion = false), 500);
	}

	/** Opens the shared confirmation for the version shown, deleting it even if another became current since. */
	function askVersionDeletion() {
		if (!piece) return;

		const { id } = piece;
		const version = $state.snapshot(piece.current);
		const path = { printed_piece_id: id, printed_piece_version_id: version.id };

		versionConfirmation = {
			title: m.delete_title({ name: `${title} v${version.number}` }),
			impact: () =>
				ApiError.unwrap(
					api.GET(
						'/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}/deletion-impact',
						{ params: { path } }
					)
				),
			replacements: async () => {
				const versions = await ApiError.unwrap(
					api.GET('/api/printed-pieces/{printed_piece_id}/versions', {
						params: { path: { printed_piece_id: id } }
					})
				);

				return versions
					.filter((other) => other.id !== version.id)
					.sort((a, b) => a.number - b.number)
					.map((other) => ({ id: other.id, label: `v${other.number}` }));
			},
			successor: {
				label: m.piece_version_replacement(),
				default: (others) => others.at(-1)
			},
			action: (replacementId) =>
				queuePieceChange(id, () => deleteVersion(id, version, replacementId))
		};
		confirmingVersion = true;
	}

	/**
	 * Deletes the version for good, the replacement becoming current and taking its recipe lines; deleting the piece's
	 * last one deletes the piece, so the list opens instead.
	 */
	async function deleteVersion(
		id: number,
		version: PrintedPieceVersion,
		replacement: number | undefined
	) {
		const request = api.DELETE(
			'/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}',
			{
				params: {
					path: { printed_piece_id: id, printed_piece_version_id: version.id },
					query: { replacement_id: replacement }
				}
			}
		);

		await ApiError.unwrap(request);

		if (replacement === undefined) await goto(resolve('/components'));
		else await refreshPiece(id);
	}

	/** Shows the material `id` once no save of it is in flight, by this page or one left since. */
	function openMaterial(id: number) {
		const load = ++loads;
		const read = async () => {
			const [loaded, entries, offered, known] = await Promise.all([
				ApiError.unwrap(
					api.GET('/api/materials/{material_id}', { params: { path: { material_id: id } } })
				),
				listMaterialCategories(),
				listOffers({ kind: 'materials', id }),
				listSuppliers()
			]);

			return { loaded, entries, offered, known };
		};

		settled(materialResource(id))
			.then(() => fresh(read))
			.then(
				({ loaded, entries, offered, known }) => {
					if (load !== loads) return;

					const category = entries.find((entry) => entry.id === loaded.category_id)?.name;
					const form = materialForm(loaded, category);

					materialCategories = entries.map((entry) => entry.name);
					savedMaterials.set(id, form);
					offerSuppliers = known;
					showOffers(offered);
					material = { ...form, id };
					title = loaded.name;
				},
				(error: unknown) => {
					if (load === loads) loadError = error;
				}
			);
	}

	function materialResource(id: number) {
		return `/api/materials/${id}`;
	}

	/** Sends the field as it was when left or picked; the title then shows the name as saved. */
	async function saveMaterial(
		id: number,
		current: MaterialForm,
		field: (typeof MATERIAL_FIELDS)[number]
	) {
		const saved = savedMaterials.get(id);

		if (!saved || current[field] === saved[field]) return;

		const fields = materialBody(current);
		const body: MaterialPatch = {};
		Object.assign(body, { [field]: fields[field] });

		const request = api.PATCH('/api/materials/{material_id}', {
			params: { path: { material_id: id } },
			body
		});
		const updated = await ApiError.unwrap(request);

		savedMaterials.set(id, { ...saved, [field]: current[field] });
		if (kind === 'materials' && index === id && material?.id === id) title = updated.name;
	}

	/** Queues a save of the material's field as it is when it is left, so later edits never join it. */
	function saveMaterialField(field: (typeof MATERIAL_FIELDS)[number]) {
		if (!material) return;

		const { id, ...current } = $state.snapshot(material);

		void resourceAutosave(materialResource(id)).save(
			() => saveMaterial(id, current, field),
			materialResource(id)
		);
	}

	/** Shows the filament `id` once no save of it is in flight, by this page or one left since. */
	function openFilament(id: number) {
		const load = ++loads;
		const read = async () => {
			const kinds = listFilamentKinds();
			const [loaded, entries, choices, offered, known] = await Promise.all([
				ApiError.unwrap(
					api.GET('/api/filaments/{filament_id}', { params: { path: { filament_id: id } } })
				),
				kinds,
				listFilamentChoices(kinds),
				listOffers({ kind: 'filaments', id }),
				listSuppliers()
			]);
			const kind = entries.find((entry) => entry.id === loaded.kind_id)?.name;

			return { loaded: filamentForm(loaded, kind), choices, offered, known };
		};

		settled(filamentResource(id))
			.then(() => fresh(read))
			.then(
				({ loaded: form, choices, offered, known }) => {
					if (load !== loads) return;

					filamentChoices = choices;
					savedFilaments.set(id, form);
					offerSuppliers = known;
					showOffers(offered);
					filament = { ...form, id };
					title = filamentName(form);
				},
				(error: unknown) => {
					if (load === loads) loadError = error;
				}
			);
	}

	function filamentResource(id: number) {
		return `/api/filaments/${id}`;
	}

	/** Sends the fields as they were when left or picked, in one change; the title then shows the name as saved. */
	async function saveFilament(id: number, current: FilamentForm, fields: FilamentField[]) {
		const saved = savedFilaments.get(id);

		if (!saved) return;

		const changed = fields.filter((field) => current[field] !== saved[field]);

		if (changed.length === 0) return;

		const values = filamentBody(current);
		const body: FilamentPatch = {};

		for (const field of changed) Object.assign(body, { [field]: values[field] });

		await ApiError.unwrap(
			api.PATCH('/api/filaments/{filament_id}', { params: { path: { filament_id: id } }, body })
		);

		const updated = { ...saved };

		for (const field of changed) Object.assign(updated, { [field]: current[field] });
		savedFilaments.set(id, updated);
		if (kind === 'filaments' && index === id && filament?.id === id) title = filamentName(updated);
	}

	/** Queues a save of the filament's fields as they are when left, so later edits never join it. */
	function saveFilamentFields(...fields: FilamentField[]) {
		if (!filament) return;

		const { id, ...current } = $state.snapshot(filament);

		void resourceAutosave(filamentResource(id)).save(
			() => saveFilament(id, current, fields),
			filamentResource(id)
		);
	}

	function itemResource(item: OfferedItem) {
		return `/api/${item.kind}/${item.id}`;
	}

	/** Whether `item` is the material or filament shown. */
	function isShown(item: OfferedItem) {
		return offered?.kind === item.kind && offered.id === item.id;
	}

	/** Shows the offers of the item opened, as last saved. */
	function showOffers(offered: Offer[]) {
		itemOffers = offered.map(shownOffer);
		for (const offer of itemOffers) savedOffers.set(offer.id, { ...offer });
	}

	/** An offer of the item as its table shows it, with its supplier's name. */
	function shownOffer(offer: Offer): SavedOffer {
		return {
			id: offer.id,
			supplier: offerSuppliers.find((item) => item.id === offer.supplier_id)?.name ?? '',
			brand: offer.brand ?? '',
			price: offer.lot_price,
			perLot: offer.quantity_per_lot,
			spools: offer.spools_per_pack ?? 1,
			link: offer.link ?? '',
			unitPrice: offer.unit_price
		};
	}

	/** The identifier of the supplier named `name`, created first when no supplier has this name. */
	async function supplierId(name: string) {
		const known = offerSuppliers.find((item) => item.name === name);

		if (known) return known.id;

		const created = await ApiError.unwrap(api.POST('/api/suppliers', { body: { name } }));

		offerSuppliers.push(created);

		return created.id;
	}

	/** The `fields` of an offer as the API takes them, a blank brand or link cleared. */
	async function offerBody(offer: OfferForm, fields: readonly (keyof OfferForm)[]) {
		const optional = (text: string) => (text.trim() === '' ? null : text);
		const body: OfferPatch = {};

		for (const field of fields) {
			if (field === 'supplier') body.supplier_id = await supplierId(offer.supplier);
			if (field === 'brand') body.brand = optional(offer.brand);
			if (field === 'price') body.lot_price = offer.price;
			if (field === 'perLot') body.quantity_per_lot = offer.perLot;
			if (field === 'spools') body.spools_per_pack = offer.spools;
			if (field === 'link') body.link = optional(offer.link);
		}

		return body;
	}

	/** Queues a save of what changed in the offer, as it is when left; a required field left blank is not sent. */
	function saveOffer(offer: SavedOffer) {
		const item = offered;

		if (!item) return;
		if (item.kind === 'filaments' && !validPack(offer))
			offer.spools = savedOffers.get(offer.id)?.spools ?? 1;

		const resource = itemResource(item);
		const current = $state.snapshot(offer);

		void resourceAutosave(resource).save(async () => {
			const saved = savedOffers.get(current.id);

			if (!saved) return;

			const editable = item.kind === 'materials' ? OFFER_FIELDS : FILAMENT_OFFER_FIELDS;
			const fields = editable.filter(
				(field) =>
					current[field] !== saved[field] &&
					(current[field] || field === 'brand' || field === 'link')
			);

			if (fields.length === 0) return;

			const body = await offerBody(current, fields);
			const updated = await changeOffer(item, current.id, body);

			savedOffers.set(current.id, { ...saved, ...current, unitPrice: updated.unit_price });
			offer.unitPrice = updated.unit_price;
		}, resource);
	}

	/** Adds the offer to the item, then shows it in the table where it lands in the chosen order. */
	async function saveNewOffer(item: OfferedItem, offer: ShownOffer) {
		const fields =
			item.kind === 'materials'
				? OFFER_FIELDS
				: FILAMENT_OFFER_FIELDS.filter((field) => field !== 'spools' || offer.spools !== 1);
		const body = (await offerBody($state.snapshot(offer), fields)) as NewOffer;
		const added = shownOffer(await postOffer(item, body));

		savedOffers.set(added.id, { ...added });
		if (!isShown(item)) return;

		itemOffers.push(added);
		if (newOffer === offer) newOffer = null;
		showOffer(itemOffers.at(-1)!);
	}

	/** Deletes the item's offer for good; a failure says why and keeps it. */
	async function removeOffer(item: OfferedItem, offer: SavedOffer) {
		await deleteOffer(item, offer.id).catch((error: unknown) => {
			toast.error(ApiError.message(error));
			throw error;
		});

		if (itemOffers.includes(offer)) itemOffers.splice(itemOffers.indexOf(offer), 1);
	}

	/** Asks to remove the offer; the confirmation removes it from the item shown when asked. */
	function askOfferDeletion(offer: SavedOffer) {
		const item = offered;

		if (!item) return;

		askDeletion({
			title: m.offer_delete_title({ name: offer.supplier }),
			description: m.offer_delete_description(),
			remove: () => queueChange(itemResource(item), () => removeOffer(item, offer))
		});
	}

	/** Shows the supplier `id` once no save of it is in flight, by this page or one left since. */
	function openSupplier(id: number) {
		const load = ++loads;
		const read = () =>
			Promise.all([
				ApiError.unwrap(
					api.GET('/api/suppliers/{supplier_id}', { params: { path: { supplier_id: id } } })
				),
				listSupplierOffers(id),
				listMaterials()
			]);

		settled(supplierResource(id))
			.then(() => fresh(read))
			.then(
				([loaded, offered, materials]) => {
					if (load !== loads) return;

					const form = supplierForm(loaded);
					const units = new Map(materials.map((item) => [item.id, item.unit]));

					savedSuppliers.set(id, form);
					sold = offered.map((offer) => soldOffer(offer, units));
					supplier = { ...form, id };
					title = loaded.name;
				},
				(error: unknown) => {
					if (load === loads) loadError = error;
				}
			);
	}

	/**
	 * An offer of the supplier as its table shows it: a filament's price per kilogram, or a material's per unit of the
	 * material, its unit found in `units`.
	 */
	function soldOffer(offer: SupplierOffer, units: Map<number, MaterialUnit>): SoldOffer {
		const item = offeredItem(offer);
		const shown = { id: offer.id, item, name: offer.item_name, brand: offer.brand ?? '' };

		if (item.kind === 'filaments') {
			return { ...shown, price: offer.lot_price, priceText: kilogramPriceText(offer.lot_price) };
		}

		const unit = units.get(item.id);
		const priceText = unit ? unitPriceText(offer.unit_price, unit) : '—';

		return { ...shown, price: offer.unit_price, priceText };
	}

	function supplierResource(id: number) {
		return `/api/suppliers/${id}`;
	}

	/** Runs `change` after the earlier saves of `resource`, its status showing in the header; rejects as it does. */
	function queueChange(resource: string, change: () => Promise<unknown>) {
		let outcome: Promise<unknown> = Promise.resolve();
		const queued = resourceAutosave(resource).save(() => (outcome = change()), resource);

		return queued.then(() => outcome);
	}

	function resourceAutosave(resource: string) {
		let save = resourceAutosaves.get(resource);

		if (!save) {
			save = new Autosave(() => Promise.resolve());
			resourceAutosaves.set(resource, save);
		}

		return save;
	}

	/** Sends the field as it was when left; the title then shows the name as saved. */
	async function saveSupplier(
		id: number,
		current: SupplierForm,
		field: (typeof SUPPLIER_FIELDS)[number]
	) {
		const saved = savedSuppliers.get(id);

		if (!saved || current[field] === saved[field]) return;

		const fields = supplierBody(current);
		const body: SupplierPatch = {};
		Object.assign(body, { [field]: fields[field] });

		const request = api.PATCH('/api/suppliers/{supplier_id}', {
			params: { path: { supplier_id: id } },
			body
		});
		const updated = await ApiError.unwrap(request);

		savedSuppliers.set(id, { ...saved, [field]: current[field] });
		if (kind === 'suppliers' && index === id && supplier?.id === id) title = updated.name;
	}

	/** Queues a save of the supplier's field as it is when it is left, so later edits never join it. */
	function saveSupplierField(field: (typeof SUPPLIER_FIELDS)[number]) {
		if (!supplier) return;

		const { id, ...current } = $state.snapshot(supplier);

		void resourceAutosave(supplierResource(id)).save(
			() => saveSupplier(id, current, field),
			supplierResource(id)
		);
	}

	function fieldLeft(event: Event) {
		const target = event.target as Element;

		if (target.closest('[data-pending], [type=search]')) return;

		if (
			kind === 'pieces' &&
			piece &&
			['piece-reference', 'piece-description'].includes(target.id)
		) {
			const { form, current } = $state.snapshot(piece);
			const field = target.id === 'piece-reference' ? 'reference' : 'description';

			return changePiece((id) => savePiece(id, current.id, form, field));
		}

		const materialField = target.id.replace('material-', '') as (typeof MATERIAL_FIELDS)[number];

		if (kind === 'materials' && MATERIAL_FIELDS.includes(materialField)) {
			return saveMaterialField(materialField);
		}

		const filamentField = target.id.replace('filament-', '') as FilamentField;

		if (
			kind === 'filaments' &&
			filamentField !== 'shade' &&
			FILAMENT_FIELDS.includes(filamentField)
		) {
			return saveFilamentFields(filamentField);
		}

		const offerRow = /^offer-(\d+)-/.exec(target.id);

		if (offered && offerRow) return saveOffer(itemOffers[Number(offerRow[1])]);

		const profileRow = /^profile-(\d+)-/.exec(target.id);

		if (piece && profileRow) return saveProfile(piece.profiles[Number(profileRow[1])]);

		if (kind !== 'suppliers') return;

		const name = target.id.replace('supplier-site', 'supplier-website').replace('supplier-', '');

		if (SUPPLIER_FIELDS.includes(name as (typeof SUPPLIER_FIELDS)[number])) {
			saveSupplierField(name as (typeof SUPPLIER_FIELDS)[number]);
		}
	}

	// A new row stays apart until it is confirmed, so nothing half-filled is ever saved.
	function addOffer() {
		newOffer = { supplier: '', brand: '', price: '', perLot: '', spools: 1, link: '' };
	}

	function validPack(offer: ShownOffer) {
		return Number.isSafeInteger(offer.spools) && offer.spools > 0;
	}
	function offerReady(offer: ShownOffer, withLot: boolean) {
		return Boolean(offer.supplier && offer.price && (withLot ? offer.perLot : validPack(offer)));
	}

	// The new offer shows on the page where it lands in the chosen order.
	function confirmOffer() {
		if (!newOffer) return;

		const offer = newOffer;
		const item = offered;

		if (!item || savingOffer === offer) return;

		savingOffer = offer;
		queueChange(itemResource(item), () => saveNewOffer(item, offer))
			.catch(() => {})
			.finally(() => (savingOffer = null));
	}

	function showOffer(offer: ShownOffer) {
		const position = offerView.matching.indexOf(offer);
		if (position >= 0) offerView.page = Math.floor(position / offerView.perPage) + 1;
	}

	function addProfile() {
		newProfile = newProfileForm();
	}

	/** Remembers the profiles as last saved, so a save sends only what changed since. */
	function rememberProfiles(profiles: SavedProfile[]) {
		for (const profile of profiles) savedProfiles.set(profile.id, { ...profile });
	}

	/**
	 * Queues a save of what changed in the profile of the version shown, as it is when left; a required field left
	 * blank is not sent.
	 */
	function saveProfile(profile: SavedProfile) {
		if (!piece) return;

		const version = piece.current.id;
		const current = $state.snapshot(profile);

		changePiece(async (id) => {
			const saved = savedProfiles.get(current.id);

			if (!saved) return;

			const fields = PROFILE_FIELDS.filter(
				(field) => current[field] !== saved[field] && current[field]
			);

			if (fields.length === 0) return;

			await changeProfile(id, version, current.id, profileBody(current, fields));
			savedProfiles.set(current.id, { ...saved, ...current });
		});
	}

	/** Adds the new profile to the version shown, then shows it as saved. */
	function confirmProfile() {
		if (!piece || !newProfile || savingProfile === newProfile) return;

		const profile = newProfile;
		const version = piece.current.id;

		savingProfile = profile;
		queuePieceChange(piece.id, async (id) => {
			const added = await postProfile(id, version, $state.snapshot(profile));
			const shown = { ...profileForm(added), id: added.id };

			savedProfiles.set(added.id, { ...shown });
			if (piece?.id !== id || piece.current.id !== version) return;

			piece.profiles.push(shown);
			const position = profileView.matching.findIndex(({ profile }) => profile.id === added.id);
			if (position >= 0) profileView.page = Math.floor(position / profileView.perPage) + 1;
			if (newProfile === profile) newProfile = null;
		})
			.catch(() => {})
			.finally(() => (savingProfile = null));
	}

	/** Asks to remove the profile; the confirmation removes it from the version shown when asked. */
	function askProfileDeletion(profile: SavedProfile) {
		if (!piece) return;

		const { id } = piece;
		const version = piece.current.id;
		const model = profileModels.find((item) => item.id === profile.machine_model_id);

		askDeletion({
			title: m.profile_delete_title({
				model: model ? modelName(model) : '',
				nozzle: nozzleText(profile)
			}),
			description: m.profile_delete_description(),
			remove: () =>
				queuePieceChange(id, async () => {
					await deleteProfile(id, version, profile.id).catch((error: unknown) => {
						toast.error(ApiError.message(error));
						throw error;
					});

					const profiles = piece?.profiles;

					if (profiles?.includes(profile)) profiles.splice(profiles.indexOf(profile), 1);
				})
		});
	}

	let deletion = $state<{
		title: string;
		description: string;
		remove: () => unknown;
	}>();
	let deleting = $state(false);
	let versionConfirmation = $state<Deletion>();
	let confirmingVersion = $state(false);

	function askDeletion(target: NonNullable<typeof deletion>) {
		deletion = target;
		deleting = true;
	}

	async function remove() {
		await deletion?.remove();
	}

	let picking = $state(false);

	/** Links the library file `fileId` as the shown version's 3MF model, keeping the version. */
	function linkShownFile(version: number, fileId: number) {
		changePiece(async (id) => {
			await linkPieceFile(id, version, fileId);
			await refreshPiece(id);
		});
	}
</script>

<svelte:head>
	<title>{title} · {m.app_name()}</title>
</svelte:head>

<PageHeader autosave={shownAutosave}>
	<Breadcrumb.Root>
		<Breadcrumb.List>
			<Breadcrumb.Item>
				<Breadcrumb.Link href={resolve('/components')}>{m.components_title()}</Breadcrumb.Link>
			</Breadcrumb.Item>
			<Breadcrumb.Separator />
			<Breadcrumb.Item>
				<Breadcrumb.Link href={`${resolve('/components')}?tab=${kind}`}>
					{tabs[kind]()}
				</Breadcrumb.Link>
			</Breadcrumb.Item>
			<Breadcrumb.Separator />
			<Breadcrumb.Item>
				<Breadcrumb.Page>{title}</Breadcrumb.Page>
			</Breadcrumb.Item>
		</Breadcrumb.List>
	</Breadcrumb.Root>
</PageHeader>

<div class="flex flex-col gap-6 p-4 sm:p-6">
	<div class="flex flex-col gap-1">
		<div class="flex flex-wrap items-center gap-3">
			<h1 class="text-xl font-semibold tracking-tight wrap-anywhere {piece ? 'font-mono' : ''}">
				{title}
			</h1>
			{#if piece}
				<VersionSelect
					versions={piece.versions.map((item) => item.number)}
					last={piece.lastNumber}
					current={piece.current.number}
					onchange={chooseVersion}
					onadd={() => {
						copyDetails = true;
						copyProfiles = true;
						addingVersion = true;
					}}
					ondelete={askVersionDeletion}
				/>
			{/if}
		</div>
		{#if loadError}
			<p class="text-sm text-destructive">{ApiError.message(loadError)}</p>
		{/if}
	</div>

	<!-- A field saves when it is left or, for a choice, when it is picked; rows of a table save the same way. -->
	<form
		class="flex flex-col gap-6"
		onchange={fieldLeft}
		onsubmit={(event) => event.preventDefault()}
	>
		{#if piece}
			<!-- Cards share the line on a large screen and stack on a small one. -->
			<div class="grid gap-6 lg:grid-cols-2">
				<Section title={m.section_information()} padded>
					<PieceFields bind:piece={piece.form} fill />
				</Section>
				<Section title={m.section_model()}>
					{#snippet actions()}
						<Button variant="outline" onclick={() => (picking = true)}>
							{#if piece?.file}<FileUpIcon />{m.replace()}{:else}<PlusIcon
								/>{m.product_model_add()}{/if}
						</Button>
					{/snippet}
					{#if piece.file}
						<ModelCard file={piece.file} onpreview={() => (previewing = true)} />
					{:else}
						<EmptyState class="flex-1" icon={BoxIcon} label={m.file_library_no_model()} />
					{/if}
					<LibraryPicker
						bind:open={picking}
						field="printed_model"
						description={title}
						onpick={([file]: LibraryEntry[]) => piece && linkShownFile(piece.current.id, file.id)}
					/>
				</Section>
			</div>

			<Section id="profiles" title={m.piece_profiles()}>
				{#snippet actions()}
					<SearchInput bind:value={profileView.search} />
				{/snippet}
				<Table.Root class="[&_td:not([colspan])]:px-3 [&_th]:px-3">
					<Table.Header>
						<Table.Row>
							<SortableHead
								view={profileView}
								column="model"
								label={m.profile_model()}
								class="w-1/4 min-w-44"
							/>
							<SortableHead
								view={profileView}
								column="nozzle"
								label={m.machine_nozzle()}
								class="min-w-28"
							/>
							<SortableHead
								view={profileView}
								column="time"
								label={m.profile_time()}
								class="min-w-32"
							/>
							<SortableHead
								view={profileView}
								column="mass"
								label={m.piece_filament()}
								class="min-w-32"
							/>
							<SortableHead
								view={profileView}
								column="plate"
								label={m.profile_per_plate()}
								hint={m.profile_per_plate_hint()}
								class="min-w-32"
							/>
							<SortableHead
								view={profileView}
								column="quality"
								label={m.profile_quality()}
								class="w-36 min-w-36"
							/>
							<Table.Head class="w-24">
								<span class="sr-only">{m.row_actions()}</span>
							</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#if newProfile}
							{@render profileRow(newProfile, 'new', true)}
						{:else}
							<AddRow columns={7} label={m.profile_add()} onclick={addProfile} />
						{/if}
						{#each profileView.rows as { profile, row } (profile)}
							{@render profileRow(profile, row, false)}
						{:else}
							{#if !newProfile}
								<EmptyRow columns={7} icon={SlidersHorizontalIcon} label={m.piece_no_profile()} />
							{/if}
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination view={profileView} list="profiles" />
			</Section>
		{:else if material}
			<Section title={m.section_information()} padded>
				<MaterialFields
					bind:material
					bind:categories={materialCategories}
					onchange={saveMaterialField}
				/>
			</Section>
			{@render offerTable(true)}
		{:else if filament}
			<Section title={m.section_information()} padded>
				<FilamentFields
					bind:filament
					bind:choices={filamentChoices}
					onchange={saveFilamentFields}
				/>
			</Section>
			{@render offerTable(false)}
		{:else if supplier}
			<Section title={m.section_contact()} padded>
				<SupplierFields bind:supplier wide />
			</Section>
			<Section title={m.offers()}>
				{#snippet actions()}
					<SearchInput bind:value={soldView.search} />
				{/snippet}
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<SortableHead view={soldView} column="name" label={m.offer_item()} />
							<SortableHead view={soldView} column="brand" label={m.offer_brand()} class="w-48" />
							<SortableHead
								view={soldView}
								column="price"
								label={m.offer_price()}
								class="w-40"
								end
							/>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each soldView.rows as entry (entry.id)}
							{const href = $derived(
								resolve('/components/[kind]/[index]', {
									kind: entry.item.kind,
									index: String(entry.item.id)
								})
							)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) => isRowClick(event) && goto(href)}
							>
								<Table.Cell><RowLink {href}>{entry.name}</RowLink></Table.Cell>
								<Table.Cell>{entry.brand}</Table.Cell>
								<!-- The price is the API's, rounded for display only. -->
								<Table.Cell class="text-right tabular-nums">{entry.priceText}</Table.Cell>
							</Table.Row>
						{:else}
							<EmptyRow columns={3} icon={StoreIcon} label={m.offer_none()} />
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination view={soldView} list="sold" />
			</Section>
		{/if}
	</form>
</div>

{#snippet offerTable(withLot: boolean)}
	<Section title={m.offers()}>
		{#snippet actions()}
			<SearchInput bind:value={offerView.search} />
		{/snippet}
		<Table.Root class="[&_td:not([colspan])]:px-3 [&_th]:px-3">
			<Table.Header>
				<Table.Row>
					<SortableHead
						view={offerView}
						column="supplier"
						label={m.offer_supplier()}
						class="w-1/4 min-w-44"
					/>
					{#if withLot}
						<SortableHead
							view={offerView}
							column="brand"
							label={m.offer_brand()}
							class="min-w-24"
						/>
					{/if}
					<SortableHead
						view={offerView}
						column="price"
						label={withLot ? m.offer_lot_price() : m.filament_price()}
						class="min-w-32"
					/>
					{#if withLot}
						<SortableHead
							view={offerView}
							column="lot"
							label={m.offer_per_lot()}
							class="min-w-32"
						/>
						<SortableHead
							view={offerView}
							column="unit"
							label={m.offer_unit_price()}
							class="min-w-28"
							end
						/>
					{:else}
						<SortableHead
							view={offerView}
							column="spools"
							label={m.offer_spools()}
							class="min-w-32"
						/>
					{/if}
					<Table.Head class="w-1/4 min-w-36">{m.offer_link()}</Table.Head>
					<Table.Head class="w-24">
						<span class="sr-only">{m.row_actions()}</span>
					</Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#if newOffer}
					{@render offerRow(newOffer, 'offer-new', withLot, true)}
				{:else}
					<AddRow columns={withLot ? 7 : 5} label={m.offer_add()} onclick={addOffer} />
				{/if}
				{#each offerView.rows as offer (offer)}
					{@render offerRow(offer, `offer-${offers?.indexOf(offer)}`, withLot, false)}
				{:else}
					{#if !newOffer}
						<EmptyRow columns={withLot ? 7 : 5} icon={StoreIcon} label={m.offer_none()} />
					{/if}
				{/each}
			</Table.Body>
		</Table.Root>
		<TablePagination view={offerView} list="offers" />
	</Section>
{/snippet}

{#snippet profileRow(profile: ProfileForm, row: number | 'new', pending: boolean)}
	{const model = $derived(profileModels.find((item) => item.id === profile.machine_model_id))}
	<Table.Row class={editableRow} data-pending={pending || undefined}>
		<Table.Cell class={requiredCell(pending)}>
			<Select.Root
				type="single"
				value={String(profile.machine_model_id ?? '')}
				onValueChange={(value: string) => {
					profile.machine_model_id = Number(value);
					if (!pending) saveProfile(profile as SavedProfile);
				}}
			>
				<Select.Trigger class="w-full" aria-label={m.profile_model()}>
					<span class="truncate">{model ? modelName(model) : m.recipe_choose()}</span>
				</Select.Trigger>
				<Select.Content>
					{#each profileModels as item (item.id)}
						<Select.Item value={String(item.id)} label={modelName(item)} />
					{/each}
				</Select.Content>
			</Select.Root>
		</Table.Cell>
		<Table.Cell class={requiredCell(pending)}>
			<QuantityInput
				id={`profile-${row}-nozzle`}
				label={m.machine_nozzle()}
				bind:value={profile.nozzle_diameter}
				units={profileUnits.nozzle()}
			/>
		</Table.Cell>
		<Table.Cell class={requiredCell(pending)}>
			<QuantityInput
				id={`profile-${row}-time`}
				label={m.profile_time()}
				bind:value={profile.printing_time}
				preferred={display.duration_unit}
				units={profileUnits.time()}
			/>
		</Table.Cell>
		<Table.Cell class={requiredCell(pending)}>
			<QuantityInput
				id={`profile-${row}-grams`}
				label={m.piece_filament()}
				bind:value={profile.filament_mass}
				preferred={display.mass_unit}
				units={profileUnits.mass()}
			/>
		</Table.Cell>
		<Table.Cell class={requiredCell(pending)}>
			<QuantityInput
				id={`profile-${row}-plate`}
				label={m.profile_per_plate()}
				bind:value={profile.pieces_per_plate}
				units={[{ label: m.unit_piece(), factor: 1 }]}
			/>
		</Table.Cell>
		<Table.Cell>
			<QualityRating
				editable
				bind:value={
					() => profile.quality,
					(stars) => ((profile.quality = stars), pending || saveProfile(profile as SavedProfile))
				}
			/>
		</Table.Cell>
		<Table.Cell>
			<RowEditActions
				{pending}
				ready={profileReady(profile)}
				onconfirm={confirmProfile}
				oncancel={() => (newProfile = null)}
				onremove={() => askProfileDeletion(profile as SavedProfile)}
			/>
		</Table.Cell>
	</Table.Row>
{/snippet}

{#snippet offerRow(offer: ShownOffer, id: string, withLot: boolean, pending: boolean)}
	<Table.Row class={editableRow} data-pending={pending || undefined}>
		<Table.Cell class={requiredCell(pending)}>
			<CreatableCombobox
				id={`${id}-supplier`}
				label={m.offer_supplier()}
				bind:value={
					() => offer.supplier,
					(value) => ((offer.supplier = value), pending || saveOffer(offer as SavedOffer))
				}
				options={offerSuppliers.map((item) => item.name)}
				placeholder={m.offer_supplier_choose()}
				oncreate={() => {
					// The offer creates its new supplier once it is saved.
				}}
			/>
		</Table.Cell>
		{#if withLot}
			<Table.Cell>
				<Input id={`${id}-brand`} aria-label={m.offer_brand()} bind:value={offer.brand} />
			</Table.Cell>
		{/if}
		<Table.Cell class={requiredCell(pending)}>
			<QuantityInput
				id={`${id}-price`}
				label={withLot ? m.offer_lot_price() : m.filament_price()}
				bind:value={offer.price}
				units={[
					{
						label: withLot ? m.unit_excluding_vat() : m.unit_excluding_vat_kilogram(),
						factor: 1
					}
				]}
			/>
		</Table.Cell>
		{#if withLot}
			<Table.Cell class={requiredCell(pending)}>
				<QuantityInput
					id={`${id}-lot`}
					label={m.offer_per_lot()}
					bind:value={offer.perLot}
					units={quantityUnits(material?.unit ?? 'piece')}
					preferred={material?.unit === 'gram' ? display.mass_unit : display.length_unit}
				/>
			</Table.Cell>
			<!-- The unit price is the API's, rounded for display only. -->
			<Table.Cell class="text-right tabular-nums">
				{pending || !material ? '' : unitPriceText(offer.unitPrice ?? null, material.unit)}
			</Table.Cell>
		{:else}
			<Table.Cell class={requiredCell(pending)}>
				<Input
					id={`${id}-spools`}
					aria-label={m.offer_spools()}
					type="number"
					min={1}
					step={1}
					aria-invalid={!validPack(offer)}
					bind:value={offer.spools}
				/>
			</Table.Cell>
		{/if}
		<Table.Cell>
			<UrlInput id={`${id}-link`} label={m.offer_link()} bind:value={offer.link} />
		</Table.Cell>
		<Table.Cell>
			<RowEditActions
				{pending}
				ready={offerReady(offer, withLot)}
				onconfirm={confirmOffer}
				oncancel={() => (newOffer = null)}
				onremove={() => askOfferDeletion(offer as SavedOffer)}
			/>
		</Table.Cell>
	</Table.Row>
{/snippet}

<Dialog.Root bind:open={addingVersion}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{m.piece_version_add()}</Dialog.Title>
			<Dialog.Description>{m.piece_version_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Dialog.Body>
			<Field.Group>
				<Field.Field orientation="horizontal">
					<Checkbox id="version-copy-details" bind:checked={copyDetails} />
					<Field.Label for="version-copy-details">{m.piece_version_copy_details()}</Field.Label>
				</Field.Field>
				<Field.Field orientation="horizontal">
					<Checkbox id="version-copy-profiles" bind:checked={copyProfiles} />
					<Field.Label for="version-copy-profiles">{m.piece_version_copy_profiles()}</Field.Label>
				</Field.Field>
			</Field.Group>
		</Dialog.Body>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={addVersion}>{m.create()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={previewing}>
	<Dialog.Content class="sm:max-w-3xl">
		<Dialog.Header>
			<Dialog.Title>{previewTitle}</Dialog.Title>
			<Dialog.Description>{m.piece_preview_description()}</Dialog.Description>
		</Dialog.Header>
		{#if piece?.file}
			<ModelViewer
				url={fileContent(piece.file.id)}
				format={modelFormat(piece.file.extension) ?? '3mf'}
				label={previewTitle}
				class="aspect-video"
			/>
		{/if}
	</Dialog.Content>
</Dialog.Root>

<DeleteDialog
	bind:open={deleting}
	title={deletion?.title ?? ''}
	description={deletion?.description ?? ''}
	action={remove}
/>

{#if versionConfirmation}
	<DeletionDialog bind:open={confirmingVersion} {...versionConfirmation} />
{/if}
