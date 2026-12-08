<script lang="ts">
	import PlusIcon from '@lucide/svelte/icons/plus';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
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
		bestProfile,
		blank,
		duration,
		filamentName,
		filaments,
		materials,
		models,
		pieces,
		profilesOf,
		suppliedBy,
		suppliers,
		units,
		type Filament,
		type Item,
		type Kind,
		type Material,
		type Piece,
		type Profile,
		type Supplier
	} from './example.svelte.js';
	import FilamentFields from './FilamentFields.svelte';
	import MaterialFields from './MaterialFields.svelte';
	import PieceFields from './PieceFields.svelte';
	import ProfileFields from './ProfileFields.svelte';
	import SupplierFields from './SupplierFields.svelte';

	const euro = new Intl.NumberFormat(getLocale(), { style: 'currency', currency: 'EUR' });
	const preciseEuro = new Intl.NumberFormat(getLocale(), {
		style: 'currency',
		currency: 'EUR',
		maximumFractionDigits: 3
	});
	const gram = new Intl.NumberFormat(getLocale(), { style: 'unit', unit: 'gram' });

	const lists: Record<Kind, Item[]> = { pieces, materials, filaments, suppliers };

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
	let draft = $state<Item>(blank('pieces'));
	let deletion = $state<{
		title: string;
		description: string;
		alsoDeleted?: string[];
		remove: () => void;
	} | null>(null);
	let deleting = $state(false);
	let profiled = $state<Piece | null>(null);
	let profile = $state<Profile>({
		model: '',
		nozzle: '',
		minutes: '',
		grams: '',
		perPlate: '1',
		quality: 3
	});

	const views = {
		pieces: new TableView(() => pieces, {
			reference: (piece) => piece.reference,
			version: (piece) => piece.current,
			profiles: (piece) => profilesOf(piece).length,
			time: (piece) => Number(bestProfile(piece)?.minutes ?? Infinity),
			filament: (piece) => Number(bestProfile(piece)?.grams ?? Infinity)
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
		suppliers: new TableView(() => suppliers, {
			name: (supplier) => supplier.name,
			site: (supplier) => supplier.site,
			email: (supplier) => supplier.email,
			phone: (supplier) => supplier.phone,
			note: (supplier) => supplier.note
		})
	};

	/** Opens the item's own page, where all its fields are edited. */
	function pageOf(kind: Kind, item: Item) {
		return resolve('/components/[kind]/[index]', {
			kind,
			index: String(lists[kind].indexOf(item))
		});
	}

	function open(kind: Kind, item: Item, section?: string) {
		void goto(pageOf(kind, item)).then(() =>
			section ? document.getElementById(section)?.scrollIntoView() : undefined
		);
	}

	/** Adds the first profile of a piece from the list, without opening the piece. */
	function startProfile(piece: Piece) {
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
		if (piece) profilesOf(piece).push(added);
		setTimeout(() => (profiled = null), 500);
	}

	function startCreating(kind: Kind) {
		draft = blank(kind);
		creating = { kind, copy: false };
	}

	/** Prefills the dialog with the item's fields, so the copy can be adjusted or cancelled before it exists. */
	function startDuplicating(kind: Kind, item: Item) {
		const copy = structuredClone<Item>($state.snapshot(item));

		if ('reference' in copy) copy.reference = m.copy_of({ name: copy.reference });
		else if ('color' in copy) copy.color = m.copy_of({ name: copy.color });
		else copy.name = m.copy_of({ name: copy.name });

		draft = copy;
		creating = { kind, copy: true };
	}

	/** Creates the item, then opens it to fill in the rest. */
	async function create() {
		const kind = creating?.kind;
		const item = $state.snapshot(draft);

		await new Promise((resolve) => setTimeout(resolve, 600));
		setTimeout(() => {
			if (!kind) return;

			const list = lists[kind];

			list.push(item);
			open(kind, list[list.length - 1]);
			creating = null;
		}, 500);
	}

	function askDeletion(target: NonNullable<typeof deletion>) {
		deletion = target;
		deleting = true;
	}

	async function remove() {
		const target = deletion;

		await new Promise((resolve) => setTimeout(resolve, 800));

		if (!target) return;

		target.remove();
	}

	function without<Entry>(items: Entry[], item: Entry) {
		return () => items.splice(items.indexOf(item), 1);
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
								onclick={(event: MouseEvent) => isRowClick(event) && open('pieces', piece)}
							>
								<Table.Cell class="font-mono text-xs">
									<RowLink href={pageOf('pieces', piece)}>{piece.reference}</RowLink>
								</Table.Cell>
								<Table.Cell><Badge variant="secondary">v{piece.current}</Badge></Table.Cell>
								<Table.Cell class="text-right tabular-nums">{profilesOf(piece).length}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{@const best = bestProfile(piece)}
									{best ? duration(Number(best.minutes)) : '—'}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{@const best = bestProfile(piece)}
									{best ? gram.format(Number(best.grams)) : '—'}
								</Table.Cell>
								<Table.Cell>
									<RowMenu
										warning={profilesOf(piece).length
											? undefined
											: {
													label: m.piece_no_profile_short(),
													onclick: () => startProfile(piece)
												}}
										onduplicate={() => startDuplicating('pieces', piece)}
										ondelete={() =>
											askDeletion({
												title: m.delete_title({ name: piece.reference }),
												description: m.piece_delete_description(),
												remove: without(pieces, piece)
											})}
									/>
								</Table.Cell>
							</Table.Row>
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
							<SortableHead view={views.suppliers} column="site" label={m.supplier_site()} />
							<SortableHead view={views.suppliers} column="email" label={m.supplier_email()} />
							<SortableHead view={views.suppliers} column="phone" label={m.supplier_phone()} />
							<SortableHead view={views.suppliers} column="note" label={m.supplier_note()} />
							<Table.Head class="w-28"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.suppliers.rows as supplier (supplier)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) => isRowClick(event) && open('suppliers', supplier)}
							>
								<Table.Cell>
									<RowLink href={pageOf('suppliers', supplier)}>{supplier.name}</RowLink>
								</Table.Cell>
								<Table.Cell class="max-w-48 truncate">{supplier.site || '—'}</Table.Cell>
								<Table.Cell class="max-w-56 truncate">{supplier.email || '—'}</Table.Cell>
								<Table.Cell class="tabular-nums">{supplier.phone || '—'}</Table.Cell>
								<Table.Cell class="max-w-64 truncate">{supplier.note || '—'}</Table.Cell>
								<Table.Cell>
									<RowMenu
										onduplicate={() => startDuplicating('suppliers', supplier)}
										ondelete={() => {
											const supplied = suppliedBy(supplier);

											askDeletion({
												title: m.delete_title({ name: supplier.name }),
												description: supplied.length
													? m.supplier_delete_cascade_description()
													: m.supplier_delete_description(),
												alsoDeleted: supplied,
												remove: without(suppliers, supplier)
											});
										}}
									/>
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination view={views.suppliers} />
			</div>
		</Tabs.Content>
	</Tabs.Root>

	<p class="text-xs text-muted-foreground">{m.example_data()}</p>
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
				<PieceFields bind:piece={draft as Piece} creating={!creating.copy} />
			{:else if creating?.kind === 'materials'}
				<MaterialFields bind:material={draft as Material} onchange={() => {}} />
			{:else if creating?.kind === 'filaments'}
				<FilamentFields bind:filament={draft as Filament} />
			{:else if creating?.kind === 'suppliers'}
				<SupplierFields bind:supplier={draft as Supplier} />
			{/if}
		</Field.Group>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={create}>{m.create()}</ActionButton>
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
