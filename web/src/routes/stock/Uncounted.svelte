<script lang="ts">
	import ClipboardListIcon from '@lucide/svelte/icons/clipboard-list';
	import PackageIcon from '@lucide/svelte/icons/package';
	import XIcon from '@lucide/svelte/icons/x';
	import { onMount, tick, untrack } from 'svelte';
	import { snapshot, goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { ApiError } from '#lib/api/errors.js';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import IconButton from '#lib/components/IconButton.svelte';
	import ListControls from '#lib/components/ListControls.svelte';
	import RowLink from '#lib/components/RowLink.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import SwatchDot from '#lib/components/SwatchDot.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import Thumbnail from '#lib/components/Thumbnail.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';
	import { photoOf } from '../products/products.js';
	import MovementDialog from './MovementDialog.svelte';
	import { catalogue, key, nameOf } from './movements.js';
	import { labels, type StockItem } from './stock.svelte.js';

	let { environmentId, onclose }: { environmentId: number; onclose: () => void } = $props();

	let selection = $state.raw<{ item: StockItem; trigger: HTMLElement }>();
	let search = $state<{ clear: () => void }>();
	const columns = { category: m.material_category() };
	const view = new TableView(() => rows, {
		name: ({ item }) => nameOf(item),
		category: ({ tab }) => labels[tab]()
	});
	type Entry = Awaited<ReturnType<typeof catalogue>>[string];
	let rows = $state.raw<Entry[]>([]);
	let error = $state<string>();
	let loaded = $state(false);
	async function load() {
		try {
			rows = Object.values(await catalogue(environmentId)).filter(
				({ item }) => item.physical === null
			);
			loaded = true;
		} catch (e) {
			error = ApiError.message(e);
		}
	}
	onMount(() => void load());
	view.rememberHiddenColumns('stock.uncounted', Object.keys(columns));
	snapshot({
		id: untrack(() => 'uncounted.' + environmentId),
		capture: () => ({
			search: view.search,
			filters: $state.snapshot(view.filters),
			sort: $state.snapshot(view.sort),
			page: view.page,
			perPage: view.perPage
		}),
		restore: (state) => {
			view.search = state.search;
			view.filters = state.filters;
			view.sort = state.sort;
			view.perPage = state.perPage;
			view.page = state.page;
		}
	});
	async function close(saved = false) {
		const selected = selection;
		selection = undefined;
		if (saved) await load();
		await tick();
		if (selected?.trigger.isConnected) selected.trigger.focus();
		else document.getElementById('uncounted-title')?.focus();
	}
</script>

<div class="flex items-center justify-between gap-2">
	<h2 id="uncounted-title" tabindex="-1" class="text-sm font-semibold">
		{m.stock_uncounted_list()}
	</h2>
	<Button variant="ghost" onclick={onclose}><XIcon />{m.close()}</Button>
</div>
<div class="flex flex-wrap items-center gap-2">
	<SearchInput bind:value={view.search} bind:this={search} />
	<ListControls {view} {columns} filters={columns} onreset={() => search?.clear()} />
</div>
{#if error}<p role="alert">{error}</p>
{:else if !loaded}<p role="status">{m.stock_loading()}</p>
{:else}
	<div class="rounded-lg border">
		<Table.Root>
			<Table.Header>
				<Table.Row>
					<SortableHead {view} column="name" label={m.offer_item()} />
					<SortableHead {view} column="category" label={columns.category} />
					<Table.Head class="text-right">{m.row_actions()}</Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each view.rows as { item, tab } (key(item))}
					{const href = $derived(
						resolve(
							`/stock/[tab]/[id]?environment=${environmentId}${item.filament_id ? '&filament=' + item.filament_id : ''}`,
							{ tab, id: String(item.id) }
						)
					)}
					<Table.Row
						class="cursor-pointer"
						onclick={(event: MouseEvent) => isRowClick(event) && goto(href)}
					>
						<Table.Cell>
							<span class="flex min-w-32 items-center gap-2 wrap-anywhere whitespace-normal">
								{#if item.shade && tab === 'filaments'}<SwatchDot color={item.shade} />
								{:else if tab === 'materials'}<PackageIcon
										class="size-4 shrink-0 text-muted-foreground"
									/>
								{:else}<Thumbnail src={photoOf(item)} alt="" class="size-7" />{/if}
								<RowLink {href}>
									{item.name}{#if item.sku}<span class="block text-xs text-muted-foreground">
											{item.sku}
										</span>{/if}
								</RowLink>
							</span>
						</Table.Cell>
						{#if !view.hidden.has('category')}<Table.Cell class="whitespace-normal">
								{labels[tab]()}
							</Table.Cell>{/if}
						<Table.Cell class="text-right">
							<IconButton
								label={m.atelier_stock_count({ name: item.name })}
								onclick={(event: MouseEvent) => {
									if (event.currentTarget instanceof HTMLElement)
										selection = { item, trigger: event.currentTarget };
								}}
							>
								<ClipboardListIcon />
							</IconButton>
						</Table.Cell>
					</Table.Row>
				{:else}<EmptyRow
						columns={3}
						icon={ClipboardListIcon}
						label={rows.length ? m.search_no_results() : m.stock_all_counted()}
					/>
				{/each}
			</Table.Body>
		</Table.Root>
		<TablePagination {view} list="stock" />
	</div>
{/if}
{#if selection}
	<MovementDialog
		items={[selection.item]}
		{environmentId}
		missingOnly
		missingChoices={Object.fromEntries(rows.map((entry) => [key(entry.item), entry]))}
		onclose={() => close()}
		onsaved={() => close(true)}
	/>
{/if}
