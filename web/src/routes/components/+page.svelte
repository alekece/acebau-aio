<script lang="ts">
	import BoxIcon from '@lucide/svelte/icons/box';
	import PackageIcon from '@lucide/svelte/icons/package';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import SpoolIcon from '@lucide/svelte/icons/spool';
	import StoreIcon from '@lucide/svelte/icons/store';
	import Big from 'big.js';
	import { untrack } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import { toast } from 'svelte-sonner';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import { ApiList } from '#lib/api-list.svelte.js';
	import { savesEnded } from '#lib/autosave.svelte.js';
	import { AtelierStock, availableColumn, availableText } from '#lib/atelier-stock.svelte.js';
	import AtelierActions from '#lib/components/AtelierActions.svelte';
	import StockEnvironment from '#lib/components/StockEnvironment.svelte';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import DeletionDialog from '#lib/components/DeletionDialog.svelte';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import ExpandButton from '#lib/components/ExpandButton.svelte';
	import RowLink from '#lib/components/RowLink.svelte';
	import RowMenu from '#lib/components/RowMenu.svelte';
	import TabbedHeader from '#lib/components/TabbedHeader.svelte';
	import ListControls from '#lib/components/ListControls.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import SwatchDot from '#lib/components/SwatchDot.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { type Deletion } from '#lib/deletion.js';
	import { UrlTab } from '#lib/url-tab.svelte.js';
	import { m } from '#lib/paraglide/messages.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';

	import { type Model } from '../machines/machines.js';
	import { listEnvironments } from '../products/products.js';
	import { type Entry } from '../settings/referentials.js';
	import { type Kind } from './example.svelte.js';
	import FilamentFields from './FilamentFields.svelte';
	import {
		filamentBody,
		filamentForm,
		filamentName,
		kilogramPriceText,
		listFilamentChoices,
		listFilamentKinds,
		listFilaments,
		type Filament,
		type FilamentChoices,
		type FilamentForm
	} from './filaments.js';
	import MaterialFields from './MaterialFields.svelte';
	import {
		listMaterialCategories,
		listMaterials,
		materialBody,
		materialForm,
		unitPriceText,
		type Material,
		type MaterialForm
	} from './materials.js';
	import PieceFields from './PieceFields.svelte';
	import {
		addProfile as postProfile,
		durationText,
		listPieces,
		massText,
		newProfileForm,
		pieceDescription,
		pieceForm,
		profileReady,
		type PieceForm,
		type PrintedPiece,
		type ProfileForm
	} from './pieces.js';
	import ProfileFields from './ProfileFields.svelte';
	import SupplierFields from './SupplierFields.svelte';
	import {
		listSuppliers,
		phoneText,
		supplierBody,
		supplierForm,
		type Supplier,
		type SupplierForm
	} from './suppliers.js';

	const addLabels: Record<Kind, () => string> = {
		pieces: m.piece_add,
		materials: m.material_add,
		filaments: m.filament_add,
		suppliers: m.supplier_add
	};

	const tab = new UrlTab<Kind>({
		pieces: m.components_tab_pieces,
		materials: m.components_tab_materials,
		filaments: m.components_tab_filaments,
		suppliers: m.components_tab_suppliers
	});
	// What the dialog creates: a new item from its essential fields, or a copy of an existing one.
	let creating = $state<{
		kind: Kind;
		copy: boolean;
		offerSource?: { id: number; unit?: MaterialForm['unit'] };
		pieceSource?: PrintedPiece['current_version'];
	} | null>(null);
	let draft = $state<FilamentForm | MaterialForm | SupplierForm | PieceForm>(filamentForm());
	let copyOffers = $state(false);
	let copyProfiles = $state(false);
	let copyFile = $state(false);
	const offerUnitMismatch = $derived(
		copyOffers &&
			creating?.offerSource?.unit !== undefined &&
			(draft as MaterialForm).unit !== creating.offerSource.unit
	);
	let draftInvalid = $state(false);
	const ready = $derived.by(() => {
		if (offerUnitMismatch || (creating?.kind === 'suppliers' && draftInvalid)) return false;

		if ('reference' in draft) return Boolean(draft.reference.trim());
		if ('brand' in draft)
			return Boolean(draft.brand.trim() && draft.kind.trim() && draft.colour.trim());

		return Boolean(draft.name.trim());
	});

	// The category a material copy keeps, until the dialog edits it.
	let draftCategory = $state<number | null>(null);
	// What a filament's fields pick from, once loaded.
	let filamentChoices = $state<FilamentChoices>({ brands: [], kinds: [], colours: [] });
	let filamentKinds = $state<Entry[]>([]);
	let filamentLoads = 0;
	let filamentDialog = 0;
	let filamentConflict = $state<FilamentForm>();
	const hasFilamentConflict = $derived(
		creating?.kind === 'filaments' &&
			'brand' in draft &&
			filamentConflict?.brand === draft.brand &&
			filamentConflict.kind === draft.kind &&
			filamentConflict.colour === draft.colour
	);
	let confirmation = $state<Deletion>();
	let confirming = $state(false);
	// The piece whose first profile the dialog adds, with the profile's fields and the models it can be for.
	let profiled = $state<PrintedPiece | null>(null);
	let profile = $state<ProfileForm>(newProfileForm());
	let profileModels = $state<Model[]>([]);

	const environments = new ApiList(listEnvironments);
	const stock = new AtelierStock(
		() => (tab.current === 'suppliers' ? undefined : tab.current),
		() => environments.items
	);
	const pieceBalance = (piece: PrintedPiece) => stock.groups.get('piece:' + piece.id);
	const pieces = new ApiList(listPieces);
	const materials = new ApiList(listMaterials);
	const materialCategories = new ApiList(listMaterialCategories);
	const filaments = new ApiList(async () => {
		const load = ++filamentLoads;
		const [listed, kinds] = await Promise.all([listFilaments(), listFilamentKinds()]);

		if (load === filamentLoads) filamentKinds = kinds;

		return listed;
	});
	const suppliers = new ApiList(listSuppliers);

	const controls = $derived({
		pieces: {
			columns: {
				version: m.piece_version(),
				profiles: m.piece_profiles(),
				time: m.piece_best_time(),
				filament: m.piece_filament(),
				available: m.stock_available()
			},
			filters: { version: m.piece_version(), profiles: m.piece_profiles() }
		},
		materials: {
			columns: {
				category: m.material_category(),
				price: m.material_best_price(),
				offers: m.offers(),
				available: m.stock_available()
			},
			filters: { category: m.material_category(), offers: m.offers() }
		},
		filaments: {
			columns: {
				kind: m.filament_type(),
				colour: m.filament_color(),
				price: m.filament_best_price(),
				offers: m.offers(),
				available: m.stock_available()
			},
			filters: { brand: m.filament_brand(), kind: m.filament_type(), colour: m.filament_color() }
		},
		suppliers: {
			columns: {
				website: m.supplier_site(),
				email: m.supplier_email(),
				phone: m.supplier_phone(),
				note: m.note()
			},
			filters: {}
		}
	});

	const views = {
		pieces: new TableView(() => pieces.items, {
			reference: (piece) => piece.reference,
			available: availableColumn(pieceBalance),
			version: {
				key: (piece) => piece.current_version.number,
				text: (piece) => 'v' + piece.current_version.number
			},
			profiles: {
				key: (piece) => piece.profile_count,
				text: (piece) => String(piece.profile_count),
				filter: (piece) => (piece.profile_count ? m.list_with_profile() : m.list_without_profile())
			},
			// A piece without profiles has no best one and sorts after every profiled one.
			time: {
				key: (piece) => new Big(piece.best_profile?.printing_time ?? Number.MAX_SAFE_INTEGER),
				text: bestTimeText
			},
			filament: {
				key: (piece) => new Big(piece.best_profile?.filament_mass ?? Number.MAX_SAFE_INTEGER),
				text: bestMassText
			}
		}),
		materials: new TableView(() => materials.items, {
			name: (material) => material.name,
			available: availableColumn<Material>((material) => stock.items.get(material.id)),
			category: categoryText,
			price: {
				// A material without offers has no price and sorts after every priced one.
				key: (material) => new Big(material.best_price ?? Number.MAX_SAFE_INTEGER),
				text: bestPriceText
			},
			offers: (material) => material.offer_count
		}),
		filaments: new TableView(() => filaments.items, {
			brand: (filament) => filament.brand,
			available: availableColumn<Filament>((filament) => stock.ranges.get(filament.id)),
			kind: kindText,
			colour: (filament) => filament.colour,
			price: {
				// A filament without offers has no price and sorts after every priced one.
				key: (filament) => new Big(filament.best_price ?? Number.MAX_SAFE_INTEGER),
				text: (filament) => kilogramPriceText(filament.best_price)
			},
			offers: (filament) => filament.offer_count
		}),
		suppliers: new TableView(() => suppliers.items, {
			name: (supplier) => supplier.name,
			website: (supplier) => supplier.website ?? '',
			email: (supplier) => supplier.email ?? '',
			phone: (supplier) => phoneText(supplier.phone),
			note: (supplier) => supplier.note ?? ''
		})
	};
	for (const kind of Object.keys(views) as Kind[]) {
		views[kind].rememberHiddenColumns(
			kind,
			untrack(() => Object.keys(controls[kind].columns))
		);
	}

	/** The page of an item, where all its fields are edited, found by its identifier. */
	function recordPage(kind: Kind, record: { id: number }) {
		return resolve('/components/[kind]/[index]', { kind, index: String(record.id) });
	}

	function openRecord(kind: Kind, record: { id: number }) {
		void goto(recordPage(kind, record));
	}

	/** The name of the material's category, or a dash without one. */
	function categoryText(material: Material) {
		return materialCategories.items.find((entry) => entry.id === material.category_id)?.name ?? '—';
	}

	/** The material's best price per unit, such as « 1,25 €/m », or a dash without offers. */
	function bestPriceText(material: Material) {
		return unitPriceText(material.best_price, material.unit);
	}

	/** The name of the filament's kind, or an empty text without one. */
	function kindName(filament: Filament) {
		return filamentKinds.find((entry) => entry.id === filament.kind_id)?.name ?? '';
	}

	/** The filament's name, from its brand, its kind and its colour. */
	function filamentLabel(filament: Filament) {
		return filamentName({ ...filament, kind: kindName(filament) });
	}

	/** The name of the filament's kind, or a dash without one. */
	function kindText(filament: Filament) {
		return kindName(filament) || '—';
	}

	/** Loads what a filament's fields pick from, then opens the dialog with `form` if the filaments tab still shows. */
	async function openFilamentDialog(form: FilamentForm, source?: number) {
		const opening = ++filamentDialog;

		try {
			const choices = await listFilamentChoices(listFilamentKinds());

			if (opening !== filamentDialog || tab.current !== 'filaments') return;

			filamentChoices = choices;
			filamentConflict = undefined;
			draft = form;
			draftInvalid = false;
			draftCategory = null;
			copyOffers = false;
			creating = {
				kind: 'filaments',
				copy: source !== undefined,
				offerSource: source === undefined ? undefined : { id: source }
			};
		} catch (error: unknown) {
			if (opening === filamentDialog) toast.error(ApiError.message(error));
		}
	}

	/** The printing time of the piece's best profile, such as « 1 h 24 », or a dash without profiles. */
	function bestTimeText(piece: PrintedPiece) {
		return piece.best_profile ? durationText(piece.best_profile.printing_time) : '—';
	}

	/** The filament mass of the piece's best profile, such as « 70 g », or a dash without profiles. */
	function bestMassText(piece: PrintedPiece) {
		return piece.best_profile ? massText(piece.best_profile.filament_mass) : '—';
	}

	/** Shows why a request failed, then rejects so the action that made it shows as failed. */
	function failed(error: unknown): never {
		toast.error(ApiError.message(error));
		throw error;
	}

	/** Lists the items again, showing why the list failed without failing the action that asked for it. */
	function reload(list: ApiList<{ id: number }>) {
		return list
			.load()
			.catch(failed)
			.catch(() => {});
	}

	// Lists the items from the API again in the background once a save ends, by this page or one left since.
	$effect(() => {
		void savesEnded();
		untrack(() => {
			void reload(environments);
			void reload(pieces);
			void reload(materials);
			void reload(materialCategories);
			void reload(filaments);
			void reload(suppliers);
		});
	});

	/** Adds the first profile of a piece from the list, without opening the piece. */
	function startProfile(piece: PrintedPiece) {
		profiled = piece;
		profile = newProfileForm();
		ApiError.unwrap(api.GET('/api/machine-models')).then(
			(page) => (profileModels = page.records),
			(error: unknown) => toast.error(ApiError.message(error))
		);
	}

	/** Adds the profile to the piece's current version, then lists the pieces with it. */
	async function addProfile() {
		if (!profiled) return;

		const { id, current_version } = profiled;

		await postProfile(id, current_version.id, $state.snapshot(profile)).catch(failed);
		profiled = null;
		await reload(pieces);
	}

	function startCreating(kind: Kind) {
		if (kind === 'filaments') {
			void openFilamentDialog(filamentForm());

			return;
		}
		if (kind === 'pieces') draft = { reference: '', description: '' };
		else if (kind === 'materials')
			draft = materialForm({ name: '', unit: 'piece', kind: 'component' });
		else draft = supplierForm({ name: '' });
		draftInvalid = false;
		draftCategory = null;
		creating = { kind, copy: false };
	}

	/** Prefills the dialog with the supplier's fields, so the copy can be adjusted or cancelled before it exists. */
	function startDuplicatingSupplier(supplier: Supplier) {
		draft = { ...supplierForm(supplier), name: m.copy_of({ name: supplier.name }) };
		draftInvalid = false;
		creating = { kind: 'suppliers', copy: true };
	}

	/** Prefills the dialog with the material's fields; the copy keeps its category. */
	function startDuplicatingMaterial(material: Material) {
		draft = { ...materialForm(material), name: m.copy_of({ name: material.name }) };
		draftCategory = material.category_id ?? null;
		copyOffers = false;
		creating = {
			kind: 'materials',
			copy: true,
			offerSource: { id: material.id, unit: material.unit }
		};
	}

	/** Prefills the copy with the piece's reference and current description. */
	function startDuplicatingPiece(piece: PrintedPiece) {
		const form = pieceForm(piece.reference, piece.current_version);

		draft = { ...form, reference: m.copy_of({ name: form.reference }) };
		copyProfiles = false;
		copyFile = false;
		creating = { kind: 'pieces', copy: true, pieceSource: piece.current_version };
	}

	/** Prefills the dialog with the filament's fields. */
	function startDuplicatingFilament(filament: Filament) {
		void openFilamentDialog(filamentForm(filament, kindName(filament)), filament.id);
	}

	/** Creates the item, then opens it to fill in the rest. */
	async function create() {
		const dialog = creating;
		const kind = dialog?.kind;
		const item = $state.snapshot(draft);
		const copy_offers_from = copyOffers ? creating?.offerSource?.id : undefined;

		if (kind === 'suppliers') {
			const body = supplierBody(item as SupplierForm);
			const created = await ApiError.unwrap(api.POST('/api/suppliers', { body })).catch(failed);

			creating = null;
			openRecord('suppliers', created);

			return;
		}

		if (kind === 'materials') {
			const category = draftCategory === null ? null : { id: draftCategory };
			const body = { ...materialBody(item as MaterialForm), category, copy_offers_from };
			const created = await ApiError.unwrap(api.POST('/api/materials', { body })).catch(failed);

			creating = null;
			openRecord('materials', created);

			return;
		}

		if (dialog?.kind === 'pieces') {
			const form = item as PieceForm;
			const body = {
				reference: form.reference,
				description: pieceDescription(form),
				copy_print_profiles_from: copyProfiles ? dialog.pieceSource?.id : undefined,
				file_id: copyFile ? dialog.pieceSource?.file_id : undefined
			};
			const created = await ApiError.unwrap(api.POST('/api/printed-pieces', { body })).catch(
				failed
			);

			creating = null;
			openRecord('pieces', created);

			return;
		}

		if (kind === 'filaments') {
			const form = item as FilamentForm;
			const body = { ...filamentBody(form), copy_offers_from };
			filamentConflict = undefined;
			const created = await ApiError.unwrap(api.POST('/api/filaments', { body })).catch(
				(error: unknown) => {
					if (error instanceof ApiError && error.code === 'name_taken') {
						if (creating === dialog) filamentConflict = form;
						throw error;
					}
					failed(error);
				}
			);

			creating = null;
			openRecord('filaments', created);
		}
	}

	/** Opens the shared confirmation for `target`, which lists what it touches. */
	function confirmDeletion(target: Deletion) {
		confirmation = target;
		confirming = true;
	}

	/** The deletion of the piece with its versions and profiles, then listing what remains. */
	function pieceDeletion(piece: PrintedPiece): Deletion {
		const path = { printed_piece_id: piece.id };

		return {
			title: m.delete_title({ name: piece.reference }),
			impact: () =>
				ApiError.unwrap(
					api.GET('/api/printed-pieces/{printed_piece_id}/deletion-impact', { params: { path } })
				),
			action: async () => {
				await ApiError.unwrap(
					api.DELETE('/api/printed-pieces/{printed_piece_id}', { params: { path } })
				);
				pieces.deleted(piece.id);
				await reload(pieces);
			}
		};
	}

	/**
	 * The deletion of the material with its offers, the recipe lines using it moved to the replacement or deleted,
	 * then listing what remains.
	 */
	function materialDeletion(material: Material): Deletion {
		const path = { material_id: material.id };

		return {
			title: m.delete_title({ name: material.name }),
			impact: () =>
				ApiError.unwrap(
					api.GET('/api/materials/{material_id}/deletion-impact', { params: { path } })
				),
			replacements: async () =>
				(await listMaterials())
					.filter((other) => other.id !== material.id)
					.map((other) => ({ id: other.id, label: other.name })),
			action: async (replacementId) => {
				const query = { replacement_id: replacementId };

				await ApiError.unwrap(
					api.DELETE('/api/materials/{material_id}', { params: { path, query } })
				);
				materials.deleted(material.id);
				await reload(materials);
			}
		};
	}

	/**
	 * The deletion of the filament with its offers, the recipe lines using it moved to the replacement or deleted,
	 * then listing what remains.
	 */
	function filamentDeletion(filament: Filament): Deletion {
		const path = { filament_id: filament.id };

		return {
			title: m.delete_title({ name: filamentLabel(filament) }),
			impact: () =>
				ApiError.unwrap(
					api.GET('/api/filaments/{filament_id}/deletion-impact', { params: { path } })
				),
			replacements: async () =>
				(await listFilaments())
					.filter((other) => other.id !== filament.id)
					.map((other) => ({ id: other.id, label: filamentLabel(other) })),
			action: async (replacementId) => {
				const query = { replacement_id: replacementId };

				await ApiError.unwrap(
					api.DELETE('/api/filaments/{filament_id}', { params: { path, query } })
				);
				filaments.deleted(filament.id);
				void stock.reload();
				await reload(filaments);
			}
		};
	}

	/** The deletion of the supplier with its offers, then listing what remains and the prices left. */
	function supplierDeletion(supplier: Supplier): Deletion {
		const path = { supplier_id: supplier.id };

		return {
			title: m.delete_title({ name: supplier.name }),
			impact: () =>
				ApiError.unwrap(
					api.GET('/api/suppliers/{supplier_id}/deletion-impact', { params: { path } })
				),
			action: async () => {
				await ApiError.unwrap(api.DELETE('/api/suppliers/{supplier_id}', { params: { path } }));
				suppliers.deleted(supplier.id);
				await Promise.all([reload(suppliers), reload(materials), reload(filaments)]);
			}
		};
	}

	const expanded = new SvelteSet<string>();
	// Keep the catalogue's filters and pagination by colour. A sort on a colour-specific field
	// compares colours directly, even across ranges.
	const ranges = $derived.by(() => {
		const view = views.filaments;
		const individual = ['colour', 'offers', 'price'].includes(view.sort?.column ?? '');
		return Map.groupBy(view.rows, (filament) =>
			individual ? filament.id : (stock.ranges.get(filament.id)?.key ?? filament.id)
		);
	});
	const rangeColumns = $derived(
		5 -
			['kind', 'colour', 'price', 'offers'].filter((key) => views.filaments.hidden.has(key)).length
	);

	let searchInput = $state<{ clear: () => void }>();

	function clear() {
		views[tab.current].resetFilters();
		searchInput?.clear();
	}
</script>

<svelte:head>
	<title>{m.components_title()} · {m.app_name()}</title>
</svelte:head>

<TabbedHeader title={m.components_title()} href={resolve('/components')} {tab} />

<div class="flex min-w-0 flex-col gap-4 p-4 md:p-6">
	<Tabs.Root value={tab.current} onValueChange={(value: string) => tab.open(value)}>
		<Tabs.List>
			<Tabs.Trigger value="pieces">{m.components_tab_pieces()}</Tabs.Trigger>
			<Tabs.Trigger value="materials">{m.components_tab_materials()}</Tabs.Trigger>
			<Tabs.Trigger value="filaments">{m.components_tab_filaments()}</Tabs.Trigger>
			<Tabs.Trigger value="suppliers">{m.components_tab_suppliers()}</Tabs.Trigger>
		</Tabs.List>
		<div class="mt-2 flex flex-wrap items-center gap-2">
			<SearchInput bind:value={views[tab.current].search} bind:this={searchInput} />
			<ListControls view={views[tab.current]} {...controls[tab.current]} />
			{#if tab.current !== 'suppliers'}
				<StockEnvironment environments={environments.items} label={m.atelier_stock_environment()} />
			{/if}
			<Button class="ml-auto" onclick={() => startCreating(tab.current)}>
				<PlusIcon />{addLabels[tab.current]()}
			</Button>
		</div>

		<Tabs.Content value="pieces" class="mt-2">
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<SortableHead view={views.pieces} column="reference" label={m.piece_reference()} />
							<SortableHead
								view={views.pieces}
								column="version"
								label={m.piece_version()}
								class="w-28"
							/>
							<SortableHead
								view={views.pieces}
								column="profiles"
								label={m.piece_profiles()}
								class="w-28"
								end
							/>
							<SortableHead
								view={views.pieces}
								column="time"
								label={m.piece_best_time()}
								class="w-32"
								end
							/>
							<SortableHead
								view={views.pieces}
								column="filament"
								label={m.piece_filament()}
								class="w-32"
								end
							/>
							<SortableHead
								view={views.pieces}
								column="available"
								label={m.stock_available()}
								end
							/>
							<Table.Head class="row-actions text-right lg:w-24">
								<span class="max-lg:sr-only">{m.row_actions()}</span>
							</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.pieces.rows as piece (piece)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) => isRowClick(event) && openRecord('pieces', piece)}
							>
								<Table.Cell
									class="max-w-72 min-w-40 font-mono text-xs wrap-anywhere whitespace-normal"
								>
									<RowLink href={recordPage('pieces', piece)}>{piece.reference}</RowLink>
								</Table.Cell>
								{#if !views.pieces.hidden.has('version')}
									<Table.Cell>
										<Badge variant="secondary">v{piece.current_version.number}</Badge>
									</Table.Cell>
								{/if}
								{#if !views.pieces.hidden.has('profiles')}
									<Table.Cell class="text-right tabular-nums">
										{piece.profile_count}
									</Table.Cell>
								{/if}
								{#if !views.pieces.hidden.has('time')}
									<Table.Cell class="text-right tabular-nums">
										{bestTimeText(piece)}
									</Table.Cell>
								{/if}
								{#if !views.pieces.hidden.has('filament')}
									<Table.Cell class="text-right tabular-nums">
										{bestMassText(piece)}
									</Table.Cell>
								{/if}
								{#if !views.pieces.hidden.has('available')}
									<Table.Cell class="text-right tabular-nums">
										{availableText(pieceBalance(piece))}
									</Table.Cell>
								{/if}
								<AtelierActions {stock} row={pieceBalance(piece)}>
									<RowMenu
										warning={piece.profile_count
											? undefined
											: {
													label: m.piece_no_profile_short(),
													onclick: () => startProfile(piece)
												}}
										onduplicate={() => startDuplicatingPiece(piece)}
										ondelete={() => confirmDeletion(pieceDeletion(piece))}
									/>
								</AtelierActions>
							</Table.Row>
						{:else}
							<EmptyRow
								columns={7 - views.pieces.hidden.size}
								icon={BoxIcon}
								label={m.piece_none()}
								filtered={Boolean(Object.keys(views.pieces.filters).length)}
								onclear={pieces.items.length ? clear : undefined}
							/>
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination list="pieces" view={views.pieces} />
			</div>
		</Tabs.Content>

		<Tabs.Content value="materials" class="mt-2">
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<SortableHead view={views.materials} column="name" label={m.material_name()} />
							<SortableHead
								view={views.materials}
								column="category"
								label={m.material_category()}
								class="w-48"
							/>
							<SortableHead
								view={views.materials}
								column="price"
								label={m.material_best_price()}
								class="w-40"
								end
							/>
							<SortableHead
								view={views.materials}
								column="offers"
								label={m.offers()}
								class="w-28"
								end
							/>
							<SortableHead
								view={views.materials}
								column="available"
								label={m.stock_available()}
								end
							/>
							<Table.Head class="row-actions text-right lg:w-24">
								<span class="max-lg:sr-only">{m.row_actions()}</span>
							</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.materials.rows as material (material.id)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) =>
									isRowClick(event) && openRecord('materials', material)}
							>
								<Table.Cell class="max-w-72 min-w-40 wrap-anywhere whitespace-normal">
									<RowLink href={recordPage('materials', material)}>{material.name}</RowLink>
								</Table.Cell>
								{#if !views.materials.hidden.has('category')}
									<Table.Cell>
										{categoryText(material)}
									</Table.Cell>
								{/if}
								{#if !views.materials.hidden.has('price')}
									<Table.Cell class="text-right tabular-nums">
										{bestPriceText(material)}
									</Table.Cell>
								{/if}
								{#if !views.materials.hidden.has('offers')}
									<Table.Cell class="text-right tabular-nums">
										{material.offer_count}
									</Table.Cell>
								{/if}
								{#if !views.materials.hidden.has('available')}
									<Table.Cell class="text-right tabular-nums">
										{availableText(stock.items.get(material.id))}
									</Table.Cell>
								{/if}
								<AtelierActions {stock} row={stock.items.get(material.id)}>
									<RowMenu
										warning={!material.category_id
											? {
													label: m.material_no_category(),
													onclick: () => openRecord('materials', material)
												}
											: undefined}
										onduplicate={() => startDuplicatingMaterial(material)}
										ondelete={() => confirmDeletion(materialDeletion(material))}
									/>
								</AtelierActions>
							</Table.Row>
						{:else}
							<EmptyRow
								columns={6 - views.materials.hidden.size}
								icon={PackageIcon}
								label={m.material_none()}
								filtered={Boolean(Object.keys(views.materials.filters).length)}
								onclear={materials.items.length ? clear : undefined}
							/>
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination list="materials" view={views.materials} />
			</div>
		</Tabs.Content>

		<Tabs.Content value="filaments" class="mt-2">
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<SortableHead view={views.filaments} column="brand" label={m.filament_brand()} />
							<SortableHead view={views.filaments} column="kind" label={m.filament_type()} />
							<SortableHead view={views.filaments} column="colour" label={m.filament_color()} />
							<SortableHead
								view={views.filaments}
								column="price"
								label={m.filament_best_price()}
								class="w-40"
								end
							/>
							<SortableHead
								view={views.filaments}
								column="offers"
								label={m.offers()}
								class="w-28"
								end
							/>
							<SortableHead
								view={views.filaments}
								column="available"
								label={m.stock_available()}
								end
							/>
							<Table.Head class="row-actions text-right lg:w-24">
								<span class="max-lg:sr-only">{m.row_actions()}</span>
							</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each ranges as [key, colours] (key)}
							{const range = $derived(
								typeof key === 'string' && colours.length > 1 ? stock.groups.get(key) : undefined
							)}
							{#if range}
								<Table.Row data-state={expanded.has(range.key) ? 'selected' : undefined}>
									<Table.Cell colspan={rangeColumns}>
										<span class="flex items-center gap-2 font-medium">
											<ExpandButton
												label={m.stock_show_colours({ name: range.name })}
												bind:open={
													() => expanded.has(range.key),
													(value) => (value ? expanded.add(range.key) : expanded.delete(range.key))
												}
											/>
											{range.name}
											<span class="text-xs font-normal text-muted-foreground">
												{m.stock_colours_other({ count: range.total })}
											</span>
										</span>
									</Table.Cell>
									{#if !views.filaments.hidden.has('available')}
										<Table.Cell class="text-right tabular-nums">{availableText(range)}</Table.Cell>
									{/if}
									<AtelierActions {stock} row={range} />
								</Table.Row>
							{/if}
							{#if !range || expanded.has(range.key)}
								{#each colours as filament (filament.id)}
									<Table.Row
										class="cursor-pointer {range ? 'bg-muted/30' : ''}"
										onclick={(event: MouseEvent) =>
											isRowClick(event) && openRecord('filaments', filament)}
									>
										<Table.Cell class="max-w-72 min-w-40 wrap-anywhere whitespace-normal">
											<RowLink href={recordPage('filaments', filament)}>{filament.brand}</RowLink>
										</Table.Cell>
										{#if !views.filaments.hidden.has('kind')}
											<Table.Cell>
												{kindText(filament)}
											</Table.Cell>
										{/if}
										{#if !views.filaments.hidden.has('colour')}
											<Table.Cell>
												<span class="flex items-center gap-2">
													<SwatchDot color={filament.shade} />{filament.colour}
												</span>
											</Table.Cell>
										{/if}
										{#if !views.filaments.hidden.has('price')}
											<Table.Cell class="text-right tabular-nums">
												{kilogramPriceText(filament.best_price)}
											</Table.Cell>
										{/if}
										{#if !views.filaments.hidden.has('offers')}
											<Table.Cell class="text-right tabular-nums">
												{filament.offer_count}
											</Table.Cell>
										{/if}
										{#if !views.filaments.hidden.has('available')}
											<Table.Cell class="text-right tabular-nums">
												{availableText(stock.items.get(filament.id))}
											</Table.Cell>
										{/if}
										<AtelierActions {stock} row={stock.items.get(filament.id)}>
											<RowMenu
												onduplicate={() => startDuplicatingFilament(filament)}
												ondelete={() => confirmDeletion(filamentDeletion(filament))}
											/>
										</AtelierActions>
									</Table.Row>
								{/each}
							{/if}
						{:else}
							<EmptyRow
								columns={7 - views.filaments.hidden.size}
								icon={SpoolIcon}
								label={m.filament_none()}
								filtered={Boolean(Object.keys(views.filaments.filters).length)}
								onclear={filaments.items.length ? clear : undefined}
							/>
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination list="filaments" view={views.filaments} />
			</div>
		</Tabs.Content>

		<Tabs.Content value="suppliers" class="mt-2">
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<SortableHead view={views.suppliers} column="name" label={m.supplier_name()} />
							<SortableHead view={views.suppliers} column="website" label={m.supplier_site()} />
							<SortableHead view={views.suppliers} column="email" label={m.supplier_email()} />
							<SortableHead view={views.suppliers} column="phone" label={m.supplier_phone()} />
							<SortableHead view={views.suppliers} column="note" label={m.note()} />
							<Table.Head class="row-actions text-right lg:w-24">
								<span class="max-lg:sr-only">{m.row_actions()}</span>
							</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.suppliers.rows as supplier (supplier.id)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) =>
									isRowClick(event) && openRecord('suppliers', supplier)}
							>
								<Table.Cell class="max-w-72 min-w-40 wrap-anywhere whitespace-normal">
									<RowLink href={recordPage('suppliers', supplier)}>{supplier.name}</RowLink>
								</Table.Cell>
								{#if !views.suppliers.hidden.has('website')}
									<Table.Cell class="max-w-48 truncate">
										{supplier.website || '—'}
									</Table.Cell>
								{/if}
								{#if !views.suppliers.hidden.has('email')}
									<Table.Cell class="max-w-56 truncate">
										{supplier.email || '—'}
									</Table.Cell>
								{/if}
								{#if !views.suppliers.hidden.has('phone')}
									<Table.Cell class="tabular-nums">
										{phoneText(supplier.phone) || '—'}
									</Table.Cell>
								{/if}
								{#if !views.suppliers.hidden.has('note')}
									<Table.Cell class="max-w-64 truncate">
										{supplier.note || '—'}
									</Table.Cell>
								{/if}
								<Table.Cell class="row-actions">
									<RowMenu
										onduplicate={() => startDuplicatingSupplier(supplier)}
										ondelete={() => confirmDeletion(supplierDeletion(supplier))}
									/>
								</Table.Cell>
							</Table.Row>
						{:else}
							<EmptyRow
								columns={6 - views.suppliers.hidden.size}
								icon={StoreIcon}
								label={m.supplier_none()}
								onclear={suppliers.items.length ? clear : undefined}
							/>
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination list="suppliers" view={views.suppliers} />
			</div>
		</Tabs.Content>
	</Tabs.Root>
</div>

<Dialog.Root open={creating !== null} onOpenChange={(isOpen) => !isOpen && (creating = null)}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>
				{#if creating?.copy}{m.duplicate()}{:else if creating}{addLabels[creating.kind]()}{/if}
			</Dialog.Title>
			<Dialog.Description>
				{creating?.copy ? m.duplicate_description() : m.create_essentials()}
			</Dialog.Description>
			{#if hasFilamentConflict}<Field.Error>{m.filament_taken()}</Field.Error>{/if}
		</Dialog.Header>
		<Dialog.Body>
			<Field.Group>
				{#if creating?.kind === 'pieces'}
					<PieceFields bind:piece={draft as PieceForm} />
					{#if creating.pieceSource}
						<Field.Field orientation="horizontal">
							<Checkbox id="duplicate-piece-profiles" bind:checked={copyProfiles} />
							<Field.Label for="duplicate-piece-profiles">
								{m.piece_version_copy_profiles()}
							</Field.Label>
						</Field.Field>
						{#if creating.pieceSource.file_id}
							<Field.Field orientation="horizontal">
								<Checkbox id="duplicate-piece-file" bind:checked={copyFile} />
								<Field.Label for="duplicate-piece-file">{m.piece_duplicate_file()}</Field.Label>
							</Field.Field>
						{/if}
					{/if}
				{:else if creating?.kind === 'materials'}
					<MaterialFields bind:material={draft as MaterialForm} onchange={() => {}} />
				{:else if creating?.kind === 'filaments'}
					<FilamentFields
						bind:filament={draft as FilamentForm}
						bind:choices={filamentChoices}
						onchange={() => {}}
					/>
				{:else if creating?.kind === 'suppliers'}
					<SupplierFields bind:supplier={draft as SupplierForm} bind:invalid={draftInvalid} />
				{/if}
				{#if creating?.offerSource}
					<Field.Field orientation="horizontal">
						<Checkbox id="duplicate-offers" bind:checked={copyOffers} />
						<Field.Label for="duplicate-offers">{m.duplicate_offers()}</Field.Label>
					</Field.Field>
					{#if offerUnitMismatch}<Field.Error>{m.duplicate_offers_unit()}</Field.Error>{/if}
				{/if}
			</Field.Group>
		</Dialog.Body>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={create} disabled={!ready}>{m.create()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root open={profiled !== null} onOpenChange={(isOpen) => !isOpen && (profiled = null)}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{m.profile_add()}</Dialog.Title>
			<Dialog.Description>{profiled?.reference}</Dialog.Description>
		</Dialog.Header>
		<Dialog.Body>
			<Field.Group><ProfileFields bind:profile models={profileModels} /></Field.Group>
		</Dialog.Body>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={addProfile} disabled={!profileReady(profile)}>
				{m.create()}
			</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

{#if confirmation}
	<DeletionDialog bind:open={confirming} {...confirmation} />
{/if}
