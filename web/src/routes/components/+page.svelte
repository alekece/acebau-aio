<script lang="ts">
	import BoxIcon from '@lucide/svelte/icons/box';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import StoreIcon from '@lucide/svelte/icons/store';
	import { untrack } from 'svelte';
	import { toast } from 'svelte-sonner';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import { ApiList } from '#lib/api-list.svelte.js';
	import { savesEnded } from '#lib/autosave.svelte.js';
	import { euros } from '#lib/format.js';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import RowLink from '#lib/components/RowLink.svelte';
	import RowMenu from '#lib/components/RowMenu.svelte';
	import TabbedHeader from '#lib/components/TabbedHeader.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import SwatchDot from '#lib/components/SwatchDot.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { UrlTab } from '#lib/url-tab.svelte.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';

	import {
		bestOf,
		blank,
		duration,
		filamentName,
		filaments,
		materials,
		models,
		printedProfiles,
		setPrintedProfiles,
		units,
		type ExampleKind,
		type Filament,
		type Item,
		type Kind,
		type Material,
		type Profile
	} from './example.svelte.js';
	import FilamentFields from './FilamentFields.svelte';
	import MaterialFields from './MaterialFields.svelte';
	import PieceFields from './PieceFields.svelte';
	import {
		listPieces,
		pieceDescription,
		pieceForm,
		uploadFile,
		type PieceDraft,
		type PieceForm,
		type PrintedPiece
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

	const euro = euros();
	const preciseEuro = new Intl.NumberFormat(getLocale(), {
		style: 'currency',
		currency: 'EUR',
		maximumFractionDigits: 3
	});
	const gram = new Intl.NumberFormat(getLocale(), { style: 'unit', unit: 'gram' });

	const lists: Record<ExampleKind, Item[]> = { materials, filaments };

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
	let creating = $state<{ kind: Kind; copy: boolean } | null>(null);
	let draft = $state<Item | SupplierForm | PieceDraft>(blank('materials'));
	let draftInvalid = $state(false);
	let deletion = $state<{
		title: string;
		description: string;
		alsoDeleted?: string[];
		remove: () => unknown;
	} | null>(null);
	let deleting = $state(false);
	let profiled = $state<PrintedPiece | null>(null);
	let profile = $state<Profile>({
		model: '',
		nozzle: '',
		minutes: '',
		grams: '',
		perPlate: '1',
		quality: 3
	});

	const pieces = new ApiList(listPieces);
	const suppliers = new ApiList(listSuppliers);

	const views = {
		pieces: new TableView(() => pieces.items, {
			reference: (piece) => piece.reference,
			version: (piece) => piece.current_version ?? 0,
			profiles: (piece) => profilesOf(piece).length,
			time: (piece) => Number(bestOf(profilesOf(piece))?.minutes ?? Infinity),
			filament: (piece) => Number(bestOf(profilesOf(piece))?.grams ?? Infinity)
		}),
		materials: new TableView(() => materials, {
			name: (material) => material.name,
			category: (material) => material.category,
			price: (material) => material.unitPrice,
			offers: (material) => material.offers.length
		}),
		filaments: new TableView(() => filaments, {
			brand: (filament) => filament.brand,
			type: (filament) => filament.type,
			color: (filament) => filament.color,
			price: (filament) => filament.price,
			offers: (filament) => filament.offers.length
		}),
		suppliers: new TableView(() => suppliers.items, {
			name: (supplier) => supplier.name,
			website: (supplier) => supplier.website ?? '',
			email: (supplier) => supplier.email ?? '',
			phone: (supplier) => phoneText(supplier.phone),
			note: (supplier) => supplier.note ?? ''
		})
	};

	/** Opens the item's own page, where all its fields are edited. */
	function pageOf(kind: ExampleKind, item: Item) {
		return resolve('/components/[kind]/[index]', {
			kind,
			index: String(lists[kind].indexOf(item))
		});
	}

	function open(kind: ExampleKind, item: Item, section?: string) {
		void goto(pageOf(kind, item)).then(() =>
			section ? document.getElementById(section)?.scrollIntoView() : undefined
		);
	}

	/** The page of the piece or supplier from the API, where all its fields are edited, found by its identifier. */
	function recordPage(kind: 'pieces' | 'suppliers', record: { id: number }) {
		return resolve('/components/[kind]/[index]', { kind, index: String(record.id) });
	}

	function openRecord(kind: 'pieces' | 'suppliers', record: { id: number }) {
		void goto(recordPage(kind, record));
	}

	/** The profiles of the piece's current version. */
	function profilesOf(piece: PrintedPiece) {
		return printedProfiles(piece.id, piece.current_version);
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

	// Lists the pieces and suppliers again in the background once a save ends, by this page or one left since.
	$effect(() => {
		void savesEnded();
		untrack(() => {
			void reload(pieces);
			void reload(suppliers);
		});
	});

	/** Adds the first profile of a piece from the list, without opening the piece. */
	function startProfile(piece: PrintedPiece) {
		profiled = piece;
		profile = {
			model: models[0],
			nozzle: '0.4',
			minutes: '',
			grams: '',
			perPlate: '1',
			quality: 3
		};
	}

	async function addProfile() {
		const piece = profiled;
		const added = $state.snapshot(profile);

		await new Promise((resolve) => setTimeout(resolve, 600));
		if (piece?.current_version) {
			setPrintedProfiles(piece.id, piece.current_version, [...profilesOf(piece), added]);
		}
		setTimeout(() => (profiled = null), 500);
	}

	function startCreating(kind: Kind) {
		if (kind === 'pieces') draft = { reference: '', description: '', file: null };
		else draft = kind === 'suppliers' ? supplierForm({ name: '' }) : blank(kind);
		draftInvalid = false;
		creating = { kind, copy: false };
	}

	/** Prefills the dialog with the supplier's fields, so the copy can be adjusted or cancelled before it exists. */
	function startDuplicatingSupplier(supplier: Supplier) {
		draft = { ...supplierForm(supplier), name: m.copy_of({ name: supplier.name }) };
		draftInvalid = false;
		creating = { kind: 'suppliers', copy: true };
	}

	/** Prefills the dialog with the piece's fields; the copy starts without versions. */
	function startDuplicatingPiece(piece: PrintedPiece) {
		const form = pieceForm(piece);

		draft = { ...form, reference: m.copy_of({ name: form.reference }), file: null };
		creating = { kind: 'pieces', copy: true };
	}

	/** Prefills the dialog with the item's fields, so the copy can be adjusted or cancelled before it exists. */
	function startDuplicating(kind: ExampleKind, item: Item) {
		const copy = structuredClone<Item>($state.snapshot(item));

		if ('color' in copy) copy.color = m.copy_of({ name: copy.color });
		else copy.name = m.copy_of({ name: copy.name });

		draft = copy;
		creating = { kind, copy: true };
	}

	/** Creates the item, then opens it to fill in the rest. */
	async function create() {
		const kind = creating?.kind;
		const item = $state.snapshot(draft);

		if (kind === 'suppliers') {
			const body = supplierBody(item as SupplierForm);
			const created = await ApiError.unwrap(api.POST('/api/suppliers', { body })).catch(failed);

			creating = null;
			openRecord('suppliers', created);

			return;
		}

		if (kind === 'pieces') {
			const { file, ...form } = item as PieceDraft;
			const created = await createPiece(form, file).catch(failed);

			creating = null;
			openRecord('pieces', created);

			return;
		}

		await new Promise((resolve) => setTimeout(resolve, 600));
		setTimeout(() => {
			if (!kind) return;

			const list = lists[kind];

			list.push(item as Item);
			open(kind, list[list.length - 1]);
			creating = null;
		}, 500);
	}

	function askDeletion(target: NonNullable<typeof deletion>) {
		deletion = target;
		deleting = true;
	}

	async function remove() {
		await deletion?.remove();
	}

	function without<Entry>(items: Entry[], item: Entry) {
		return async () => {
			await new Promise((resolve) => setTimeout(resolve, 800));
			items.splice(items.indexOf(item), 1);
		};
	}

	/** Creates the piece, with `file` as its first version when there is one. */
	async function createPiece(form: PieceForm, file: File | null) {
		const stored = file ? await uploadFile(file) : undefined;
		const body = {
			reference: form.reference,
			description: pieceDescription(form),
			file_id: stored?.id
		};

		return ApiError.unwrap(api.POST('/api/printed-pieces', { body }));
	}

	/** Deletes the piece for good, with its versions and their files, then lists what remains. */
	async function deletePiece(piece: PrintedPiece) {
		const request = api.DELETE('/api/printed-pieces/{id}', {
			params: { path: { id: piece.id } }
		});

		await ApiError.unwrap(request).catch(failed);
		pieces.deleted(piece.id);
		await reload(pieces);
	}

	/** Deletes the supplier for good, then lists what remains. */
	async function deleteSupplier(supplier: Supplier) {
		const request = api.DELETE('/api/suppliers/{id}', { params: { path: { id: supplier.id } } });

		await ApiError.unwrap(request).catch(failed);
		suppliers.deleted(supplier.id);
		await reload(suppliers);
	}
</script>

<svelte:head>
	<title>{m.components_title()} · {m.app_name()}</title>
</svelte:head>

<TabbedHeader title={m.components_title()} href={resolve('/components')} {tab} />

<main class="flex flex-col gap-4 p-6">
	<Tabs.Root value={tab.current} onValueChange={(value: string) => tab.open(value)}>
		<div class="flex items-center justify-between gap-4">
			<Tabs.List>
				<Tabs.Trigger value="pieces">{m.components_tab_pieces()}</Tabs.Trigger>
				<Tabs.Trigger value="materials">{m.components_tab_materials()}</Tabs.Trigger>
				<Tabs.Trigger value="filaments">{m.components_tab_filaments()}</Tabs.Trigger>
				<Tabs.Trigger value="suppliers">{m.components_tab_suppliers()}</Tabs.Trigger>
			</Tabs.List>
			<div class="flex items-center gap-2">
				<SearchInput bind:value={views[tab.current].search} />
				<Button onclick={() => startCreating(tab.current)}>
					<PlusIcon />{addLabels[tab.current]()}
				</Button>
			</div>
		</div>

		<Tabs.Content value="pieces" class="mt-4">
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
							<Table.Head class="w-36"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.pieces.rows as piece (piece)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) => isRowClick(event) && openRecord('pieces', piece)}
							>
								<Table.Cell class="font-mono text-xs">
									<RowLink href={recordPage('pieces', piece)}>{piece.reference}</RowLink>
								</Table.Cell>
								<Table.Cell>
									{#if piece.current_version}
										<Badge variant="secondary">v{piece.current_version}</Badge>
									{:else}
										<span class="text-muted-foreground">{m.piece_no_file()}</span>
									{/if}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">{profilesOf(piece).length}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{@const best = bestOf(profilesOf(piece))}
									{best ? duration(Number(best.minutes)) : '—'}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{@const best = bestOf(profilesOf(piece))}
									{best ? gram.format(Number(best.grams)) : '—'}
								</Table.Cell>
								<Table.Cell>
									<RowMenu
										warning={!piece.current_version || profilesOf(piece).length
											? undefined
											: {
													label: m.piece_no_profile_short(),
													onclick: () => startProfile(piece)
												}}
										onduplicate={() => startDuplicatingPiece(piece)}
										ondelete={() =>
											askDeletion({
												title: m.delete_title({ name: piece.reference }),
												description: m.piece_delete_description(),
												remove: () => deletePiece(piece)
											})}
									/>
								</Table.Cell>
							</Table.Row>
						{:else}
							<EmptyRow columns={6} icon={BoxIcon} label={m.piece_none()} />
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination view={views.pieces} />
			</div>
		</Tabs.Content>

		<Tabs.Content value="materials" class="mt-4">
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
							<Table.Head class="w-28"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.materials.rows as material (material)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) => isRowClick(event) && open('materials', material)}
							>
								<Table.Cell>
									<RowLink href={pageOf('materials', material)}>{material.name}</RowLink>
								</Table.Cell>
								<Table.Cell>{material.category}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{preciseEuro.format(material.unitPrice)}{units[material.unit].per()}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">{material.offers.length}</Table.Cell>
								<Table.Cell>
									<RowMenu
										warning={material.category
											? undefined
											: { label: m.to_complete(), onclick: () => open('materials', material) }}
										onduplicate={() => startDuplicating('materials', material)}
										ondelete={() =>
											askDeletion({
												title: m.delete_title({ name: material.name }),
												description: m.material_delete_description(),
												remove: without(materials, material)
											})}
									/>
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination view={views.materials} />
			</div>
		</Tabs.Content>

		<Tabs.Content value="filaments" class="mt-4">
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<SortableHead view={views.filaments} column="brand" label={m.filament_brand()} />
							<SortableHead view={views.filaments} column="type" label={m.filament_type()} />
							<SortableHead view={views.filaments} column="color" label={m.filament_color()} />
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
							<Table.Head class="w-28"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.filaments.rows as filament (filament)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) => isRowClick(event) && open('filaments', filament)}
							>
								<Table.Cell>
									<RowLink href={pageOf('filaments', filament)}>{filament.brand}</RowLink>
								</Table.Cell>
								<Table.Cell>{filament.type}</Table.Cell>
								<Table.Cell>
									<span class="flex items-center gap-2">
										<SwatchDot color={filament.swatch} />{filament.color}
									</span>
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{euro.format(filament.price)}{m.per_kilogram()}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">{filament.offers.length}</Table.Cell>
								<Table.Cell>
									<RowMenu
										onduplicate={() => startDuplicating('filaments', filament)}
										ondelete={() =>
											askDeletion({
												title: m.delete_title({ name: filamentName(filament) }),
												description: m.filament_delete_description(),
												remove: without(filaments, filament)
											})}
									/>
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination view={views.filaments} />
			</div>
		</Tabs.Content>

		<Tabs.Content value="suppliers" class="mt-4">
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<SortableHead view={views.suppliers} column="name" label={m.supplier_name()} />
							<SortableHead view={views.suppliers} column="website" label={m.supplier_site()} />
							<SortableHead view={views.suppliers} column="email" label={m.supplier_email()} />
							<SortableHead view={views.suppliers} column="phone" label={m.supplier_phone()} />
							<SortableHead view={views.suppliers} column="note" label={m.note()} />
							<Table.Head class="w-28"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.suppliers.rows as supplier (supplier.id)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) =>
									isRowClick(event) && openRecord('suppliers', supplier)}
							>
								<Table.Cell>
									<RowLink href={recordPage('suppliers', supplier)}>{supplier.name}</RowLink>
								</Table.Cell>
								<Table.Cell class="max-w-48 truncate">{supplier.website || '—'}</Table.Cell>
								<Table.Cell class="max-w-56 truncate">{supplier.email || '—'}</Table.Cell>
								<Table.Cell class="tabular-nums">{phoneText(supplier.phone) || '—'}</Table.Cell>
								<Table.Cell class="max-w-64 truncate">{supplier.note || '—'}</Table.Cell>
								<Table.Cell>
									<RowMenu
										onduplicate={() => startDuplicatingSupplier(supplier)}
										ondelete={() =>
											askDeletion({
												title: m.delete_title({ name: supplier.name }),
												description: m.supplier_delete_description(),
												remove: () => deleteSupplier(supplier)
											})}
									/>
								</Table.Cell>
							</Table.Row>
						{:else}
							<EmptyRow columns={6} icon={StoreIcon} label={m.supplier_none()} />
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination view={views.suppliers} />
			</div>
		</Tabs.Content>
	</Tabs.Root>

	{#if tab.current !== 'suppliers'}
		<p class="text-xs text-muted-foreground">{m.example_data()}</p>
	{/if}
</main>

<Dialog.Root open={creating !== null} onOpenChange={(isOpen) => !isOpen && (creating = null)}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>
				{#if creating?.copy}{m.duplicate()}{:else if creating}{addLabels[creating.kind]()}{/if}
			</Dialog.Title>
			<Dialog.Description>
				{creating?.copy ? m.duplicate_description() : m.create_essentials()}
			</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			{#if creating?.kind === 'pieces'}
				<PieceFields
					bind:piece={draft as PieceDraft}
					creating={!creating.copy}
					onfile={(file: File) => ((draft as PieceDraft).file = file)}
				/>
			{:else if creating?.kind === 'materials'}
				<MaterialFields bind:material={draft as Material} onchange={() => {}} />
			{:else if creating?.kind === 'filaments'}
				<FilamentFields bind:filament={draft as Filament} />
			{:else if creating?.kind === 'suppliers'}
				<SupplierFields bind:supplier={draft as SupplierForm} bind:invalid={draftInvalid} />
			{/if}
		</Field.Group>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={create} disabled={creating?.kind === 'suppliers' && draftInvalid}>
				{m.create()}
			</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root open={profiled !== null} onOpenChange={(isOpen) => !isOpen && (profiled = null)}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{m.profile_add()}</Dialog.Title>
			<Dialog.Description>{profiled?.reference}</Dialog.Description>
		</Dialog.Header>
		<Field.Group><ProfileFields bind:profile /></Field.Group>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={addProfile}>{m.create()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<DeleteDialog
	bind:open={deleting}
	title={deletion?.title ?? ''}
	description={deletion?.description ?? ''}
	alsoDeleted={deletion?.alsoDeleted}
	action={remove}
/>
