<script lang="ts">
	import ArrowRightLeftIcon from '@lucide/svelte/icons/arrow-right-left';
	import CircleMinusIcon from '@lucide/svelte/icons/circle-minus';
	import ClipboardListIcon from '@lucide/svelte/icons/clipboard-list';
	import XIcon from '@lucide/svelte/icons/x';
	import { Button } from '#lib/components/ui/button/index.js';
	import PackageIcon from '@lucide/svelte/icons/package';
	import Big from 'big.js';
	import { tick, untrack } from 'svelte';
	import { toast } from 'svelte-sonner';
	import { SvelteSet, SvelteURLSearchParams } from 'svelte/reactivity';
	import { goto, snapshot } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { ApiError } from '#lib/api/errors.js';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import ExpandButton from '#lib/components/ExpandButton.svelte';
	import IconButton from '#lib/components/IconButton.svelte';
	import ListControls from '#lib/components/ListControls.svelte';
	import RowLink from '#lib/components/RowLink.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import SwatchDot from '#lib/components/SwatchDot.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import Thumbnail from '#lib/components/Thumbnail.svelte';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';
	import type { Environment } from '../machines/machines.js';
	import { photoOf } from '../products/products.js';
	import MovementDialog from './MovementDialog.svelte';
	import ResetDialog from './ResetDialog.svelte';
	import {
		availability,
		listStock,
		quantity,
		type StockGroup,
		type StockItem,
		type StockList,
		type Tab
	} from './stock.svelte.js';

	type Row = (StockItem & { parent?: StockGroup }) | StockGroup;
	let {
		tab,
		list,
		group,
		reorderOnly = false,
		onclose,
		environments
	}: {
		tab: Tab;
		list: StockList;
		group?: StockGroup;
		reorderOnly?: boolean;
		onclose?: () => void;
		environments: Environment[];
	} = $props();

	let current = $derived(list);
	const selectedGroup = $derived(group && current.groups.find((entry) => entry.key === group.key));
	let dialog = $state.raw<{
		item: StockItem;
		action: 'enter' | 'transfer' | 'reset';
		trigger: HTMLElement;
	}>();

	function start(event: MouseEvent, item: StockItem, action: NonNullable<typeof dialog>['action']) {
		if (event.currentTarget instanceof HTMLElement)
			dialog = { item, action, trigger: event.currentTarget };
	}

	async function close(refresh = false) {
		const trigger = dialog?.trigger;
		const row = trigger?.closest('tr');
		dialog = undefined;
		if (refresh) {
			try {
				current = await listStock(tab, list.environment_id);
			} catch (error) {
				toast.error(ApiError.message(error));
			}
		}
		await tick();
		(trigger?.isConnected ? trigger : row?.querySelector('a'))?.focus();
	}

	const names = {
		filaments: m.piece_reference,
		materials: m.material_kind_component,
		pieces: m.item_kind_printed_piece,
		products: m.item_kind_product
	};
	const grouped = $derived(!reorderOnly && !group && (tab === 'filaments' || tab === 'products'));
	const rows = $derived(
		reorderOnly
			? current.groups.flatMap((group) => group.items.filter((item) => item.reorder))
			: (selectedGroup?.items ??
					current.groups.map((entry) =>
						entry.total === 1 ? { ...entry.items[0], parent: entry } : entry
					))
	);
	const totals = $derived(selectedGroup ?? current);
	const filters = $derived({
		...(grouped ? { name: tab === 'products' ? m.item_kind_product() : m.stock_range() } : {}),
		status: m.stock_status()
	});
	const columns = $derived({
		bin: m.stock_bin(),
		physical: m.stock_physical(),
		reserved: m.stock_reserved(),
		...(tab === 'products' ? { defects: m.stock_defects() } : {}),
		available: m.stock_available()
	});
	const hidden: Record<Tab, string[]> = {
		filaments: ['bin'],
		materials: ['bin'],
		pieces: ['bin', 'physical', 'reserved'],
		products: ['bin', 'reserved']
	};
	const expanded = new SvelteSet<string>();
	let searchInput = $state<{ clear: () => void }>();

	function amount(row: Row, column: 'physical' | 'reserved' | 'available') {
		const unit = 'items' in row ? row.items[0].unit : row.unit;
		const partial = 'items' in row && row.uncounted > 0 && column !== 'reserved';
		return quantity(row[column], unit, partial);
	}

	const balance = (column: 'physical' | 'reserved' | 'available') => ({
		key: (row: Row) => new Big(row[column] ?? -1),
		text: (row: Row) => amount(row, column)
	});
	const view = new TableView<Row>(() => rows, {
		name: {
			key: (row) => row.name,
			filter: (row) => ('items' in row ? row.name : (row.parent?.name ?? row.name)),
			text: (row) =>
				'items' in row
					? [row.name, ...row.items.flatMap((item) => [item.name, item.sku ?? '', item.bin ?? ''])]
					: [row.name, row.sku ?? '']
		},
		bin: (row) => ('bin' in row ? (row.bin ?? '') : ''),
		physical: balance('physical'),
		reserved: balance('reserved'),
		available: balance('available'),
		defects: (row) => row.defects ?? -1,
		status: (row) =>
			('items' in row ? row.uncounted > 0 : row.physical === null)
				? m.stock_uncounted()
				: m.stock_counted()
	});
	untrack(() => view.rememberHiddenColumns('stock.' + tab, Object.keys(columns), hidden[tab]));
	snapshot({
		id: untrack(
			() => `stock.${list.environment_id}.${tab}.${reorderOnly ? 'reorder' : (group?.key ?? '')}`
		),
		capture: () => ({
			search: view.search,
			filters: $state.snapshot(view.filters),
			sort: $state.snapshot(view.sort),
			page: view.page,
			perPage: view.perPage,
			expanded: [...expanded]
		}),
		restore: (state) => {
			view.search = state.search;
			view.filters = state.filters;
			view.sort = state.sort;
			view.perPage = state.perPage;
			view.page = state.page;
			expanded.clear();
			for (const key of state.expanded) expanded.add(key);
		}
	});

	function clear() {
		view.resetFilters();
		searchInput?.clear();
	}

	function href(row: Row) {
		const query = new SvelteURLSearchParams({ environment: String(list.environment_id) });
		if ('items' in row) query.set('group', row.key);
		else if (row.filament_id != null) query.set('filament', String(row.filament_id));
		const id = 'items' in row ? 'group' : String(row.id);
		return resolve(`/stock/[tab]/[id]?${query.toString()}`, { tab, id });
	}

	function references(count: number) {
		if (tab === 'products')
			return count === 1 ? m.list_variants_one({ count }) : m.list_variants_other({ count });
		return count === 1 ? m.stock_colours_one({ count }) : m.stock_colours_other({ count });
	}

	const detail = $derived(
		!reorderOnly && view.matching.length === rows.length
			? [
					grouped && references(totals.total),
					totals.uncounted > 0 && m.stock_missing({ count: totals.uncounted })
				]
					.filter(Boolean)
					.join(' · ')
			: undefined
	);
</script>

{#snippet balances(row: Row)}
	{#if !view.hidden.has('bin')}
		<Table.Cell>{'bin' in row ? row.bin : ''}</Table.Cell>
	{/if}
	{#if !view.hidden.has('physical')}
		<Table.Cell class="text-right tabular-nums">{amount(row, 'physical')}</Table.Cell>
	{/if}
	{#if !view.hidden.has('reserved')}
		<Table.Cell class="text-right tabular-nums">{amount(row, 'reserved')}</Table.Cell>
	{/if}
	{#if tab === 'products' && !view.hidden.has('defects')}
		<Table.Cell class="text-right tabular-nums">
			{#if row.defects}
				{const product = $derived('items' in row ? row : row.parent)}
				<span class="text-primary hover:underline">
					<RowLink
						href={product
							? resolve('/stock') + '?tab=products&defects=' + encodeURIComponent(product.key)
							: href(row) + '#defects'}
					>
						<span class="sr-only">{m.stock_show_defects({ name: row.name })} </span>{row.defects}
					</RowLink>
				</span>
			{:else}
				—
			{/if}
		</Table.Cell>
	{/if}
	{#if !view.hidden.has('available')}
		<Table.Cell class="text-right tabular-nums {availability(row, tab)}">
			{amount(row, 'available')}
			{#if row.reorder}<span class="sr-only">{m.stock_reorder()}</span>{/if}
		</Table.Cell>
	{/if}
{/snippet}

{#snippet itemRow(item: StockItem, nested = false)}
	{const link = $derived(href(item))}
	<Table.Row
		class="cursor-pointer {nested ? 'bg-muted/30' : ''}"
		onclick={(event: MouseEvent) => isRowClick(event) && goto(link)}
	>
		{#if grouped}<Table.Cell />{/if}
		<Table.Cell>
			<span class="flex min-w-36 items-center gap-2 wrap-anywhere whitespace-normal">
				{#if item.kind === 'filament' && item.shade}
					<SwatchDot color={item.shade} />
				{:else if tab === 'pieces' || tab === 'products'}
					<Thumbnail src={photoOf(item)} alt="" class="size-7" />
				{/if}
				<RowLink href={link}>
					{#if nested || group}
						{#if item.sku}
							<span class="mr-2 font-mono text-xs">{item.sku}</span>
							<span class="font-normal text-muted-foreground">{item.label}</span>
						{:else}
							{item.label}
						{/if}
					{:else}
						{item.name}
						{#if item.sku}<span class="block text-xs font-normal text-muted-foreground">
								{item.sku}
							</span>{/if}
					{/if}
				</RowLink>
			</span>
		</Table.Cell>
		{@render balances(item)}
		<Table.Cell class="row-actions">
			<div class="flex justify-end gap-1">
				<IconButton
					label={item.physical === null ? m.stock_take_count() : m.stock_enter()}
					onclick={(event: MouseEvent) => start(event, item, 'enter')}
				>
					<ClipboardListIcon />
				</IconButton>
				{#if environments.length > 1}
					<IconButton
						label={m.stock_transfer_title()}
						onclick={(event: MouseEvent) => start(event, item, 'transfer')}
					>
						<ArrowRightLeftIcon />
					</IconButton>
				{/if}
				{#if item.physical !== null && new Big(item.physical).gt(0)}
					<IconButton
						label={m.stock_reset()}
						tone="destructive"
						onclick={(event: MouseEvent) => start(event, item, 'reset')}
					>
						<CircleMinusIcon />
					</IconButton>
				{/if}
			</div>
		</Table.Cell>
	</Table.Row>
{/snippet}

{#if reorderOnly}
	<div class="flex items-center justify-between gap-2">
		<h2 class="text-sm font-semibold">
			{tab === 'filaments' ? m.stock_reorder_filaments() : m.stock_reorder_materials()}
		</h2>
		<Button variant="ghost" onclick={onclose}><XIcon />{m.close()}</Button>
	</div>
{/if}
<div class="flex flex-wrap items-center gap-2">
	<SearchInput bind:value={view.search} bind:this={searchInput} />
	<ListControls {view} {columns} {filters} />
</div>

<div class="rounded-lg border">
	<Table.Root class="[&_td]:px-2.5 [&_th]:px-2.5">
		<Table.Header>
			<Table.Row>
				{#if grouped}<Table.Head class="w-12" />{/if}
				<SortableHead {view} column="name" label={names[tab]()} />
				<SortableHead {view} column="bin" label={m.stock_bin()} />
				<SortableHead {view} column="physical" label={m.stock_physical()} end />
				<SortableHead
					{view}
					column="reserved"
					label={m.stock_reserved()}
					hint={m.stock_reserved_hint()}
					end
				/>
				{#if tab === 'products'}
					<SortableHead {view} column="defects" label={m.stock_defects()} end />
				{/if}
				<SortableHead {view} column="available" label={m.stock_available()} end />
				<Table.Head class="row-actions w-px text-right">
					<span class="max-lg:sr-only">{m.row_actions()}</span>
				</Table.Head>
			</Table.Row>
		</Table.Header>
		<Table.Body>
			{#each view.rows as row ('items' in row ? row.key : href(row))}
				{#if 'items' in row}
					{const open = $derived(expanded.has(row.key))}
					{const link = $derived(href(row))}
					<Table.Row
						class="cursor-pointer"
						data-state={open ? 'selected' : undefined}
						onclick={(event: MouseEvent) => isRowClick(event) && goto(link)}
					>
						<Table.Cell>
							<ExpandButton
								label={tab === 'products'
									? m.product_show_variants({ name: row.name })
									: m.stock_show_colours({ name: row.name })}
								bind:open={
									() => expanded.has(row.key),
									(value) => (value ? expanded.add(row.key) : expanded.delete(row.key))
								}
							/>
						</Table.Cell>
						<Table.Cell class="min-w-40 wrap-anywhere whitespace-normal">
							<RowLink href={link}>{row.name}</RowLink>
							<span class="block text-xs text-muted-foreground">
								{references(row.total)}
								{#if row.uncounted}
									· {m.stock_missing({ count: row.uncounted })}{/if}
							</span>
						</Table.Cell>
						{@render balances(row)}
						<Table.Cell />
					</Table.Row>
					{#if open}
						{#each row.items as item (href(item))}
							{@render itemRow(item, true)}
						{/each}
					{/if}
				{:else}
					{@render itemRow(row)}
				{/if}
			{:else}
				<EmptyRow
					columns={(grouped ? 3 : 2) + Object.keys(columns).length - view.hidden.size}
					filtered={Boolean(Object.keys(view.filters).length)}
					icon={PackageIcon}
					label={m.stock_none()}
					onclear={rows.length ? clear : undefined}
				/>
			{/each}
		</Table.Body>
	</Table.Root>
	<TablePagination {view} list="stock" {detail} />
</div>
{#if view.matching.some((row) => 'items' in row && row.uncounted && row.physical !== null)}
	<p class="text-xs text-muted-foreground">{m.stock_partial_hint()}</p>
{/if}

{#if dialog?.action === 'reset'}
	<ResetDialog item={dialog.item} environmentId={list.environment_id} onclose={close} />
{:else if dialog}
	<MovementDialog
		items={[dialog.item]}
		environmentId={list.environment_id}
		{environments}
		transfer={dialog.action === 'transfer'}
		onclose={() => close()}
		onsaved={() => close(true)}
	/>
{/if}
