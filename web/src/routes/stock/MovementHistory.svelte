<script lang="ts">
	import HistoryIcon from '@lucide/svelte/icons/history';
	import Big from 'big.js';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import * as Table from '#lib/components/ui/table/index.js';
	import { euros, exactly } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { TableView } from '#lib/table-view.svelte.js';
	import { severities } from './defects.js';
	import { operations as movementLabels } from './movements.js';
	import { getAbortSignal, untrack } from 'svelte';
	import { snapshot } from '$app/navigation';
	import type { components, operations } from '#lib/api/schema.js';
	import Section from '#lib/components/Section.svelte';
	import ListControls from '#lib/components/ListControls.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import * as Select from '#lib/components/ui/select/index.js';
	import { settled } from '#lib/autosave.svelte.js';
	import { quantity, stockResource, stockRows } from './stock.svelte.js';

	type Query = NonNullable<operations['list_stock_movements']['parameters']['query']>;
	let {
		query,
		initial,
		refresh = 0
	}: {
		query: Query;
		initial?: components['schemas']['StockMovementRecordPage'];
		refresh?: number;
	} = $props();
	const date = new Intl.DateTimeFormat(getLocale(), {
		dateStyle: 'medium',
		timeStyle: 'short',
		timeZone: 'Europe/Paris'
	});

	let total = $state(0);
	const view = new TableView({ total: () => initial?.total ?? total }, {}, 'table');
	const optional = { date: m.stock_date(), change: m.stock_change(), balance: m.stock_after() };
	const columns = $derived((initial ? 4 : 5) - view.hidden.size);
	const selected = $derived(view.filters.operation as Query['operation']);
	if (untrack(() => !initial)) {
		view.rememberHiddenColumns('stock.movements', Object.keys(optional));
		snapshot({
			id: untrack(() => 'movements.' + query.environment_id),
			capture: () => ({
				search: view.search,
				operation: selected,
				sort: $state.snapshot(view.sort),
				perPage: view.perPage,
				page: view.page,
				total
			}),
			restore: (s) => {
				total = s.total;
				view.search = s.search;
				view.filter('operation', s.operation ?? '');
				view.sort = s.sort;
				view.perPage = s.perPage;
				view.page = s.page;
			}
		});
	}
	const movements = $derived.by(() => {
		void refresh;
		const signal = getAbortSignal();
		const selection: Query = {
			...query,
			search: view.search.trim() || undefined,
			operation: selected,
			sort: view.sort?.column as Query['sort'],
			descending: view.sort?.descending
		};
		function read(offset: number, limit: number) {
			return ApiError.unwrap(
				api.GET('/api/stock/movements', {
					params: { query: { ...selection, offset, limit } },
					signal
				})
			);
		}
		if (initial) return stockRows(initial.records, view, read);
		return loadPage(view.page, view.perPage, read, signal);
	});

	async function loadPage(
		page: number,
		size: number,
		read: (
			offset: number,
			limit: number
		) => Promise<components['schemas']['StockMovementRecordPage']>,
		signal: AbortSignal
	) {
		await settled(stockResource);
		const start = (page - 1) * size;
		const first = await read(start, size);
		if (!signal.aborted) total = first.total;
		const rows = first.records;
		let next = first.next;
		while (next !== undefined && rows.length < size) {
			const more = await read(next, size - rows.length);
			rows.push(...more.records);
			next = more.next;
		}
		return rows;
	}
</script>

<Section title={initial ? m.stock_history() : m.stock_movements()} framed={!!initial}>
	{#if !initial}
		<div class="mb-4 flex flex-wrap items-center gap-2">
			<SearchInput bind:value={view.search} />
			<ListControls {view} columns={optional}>
				<div class="grid gap-1.5">
					<span class="text-xs font-medium">{m.stock_movement()}</span>
					<Select.Root
						type="single"
						value={selected ?? ''}
						onValueChange={(op: string) => view.filter('operation', op)}
					>
						<Select.Trigger class="w-full" aria-label={m.stock_movement()}>
							{selected ? movementLabels[selected]() : m.list_all()}
						</Select.Trigger>
						<Select.Content>
							<Select.Item value="" label={m.list_all()} />
							{#each Object.entries(movementLabels) as [key, label] (key)}
								<Select.Item value={key} label={label()} />
							{/each}
						</Select.Content>
					</Select.Root>
				</div>
			</ListControls>
		</div>
	{/if}
	<div class={initial ? '' : 'rounded-lg border'}>
		<Table.Root>
			<Table.Header>
				<Table.Row>
					<SortableHead {view} column="date" label={m.stock_date()} />
					{#if !initial}<SortableHead {view} column="name" label={m.offer_item()} />{/if}
					<SortableHead {view} column="movement" label={m.stock_movement()} />
					<SortableHead {view} column="change" label={m.stock_change()} end />
					<SortableHead {view} column="balance" label={m.stock_after()} end />
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#await movements}
					<Table.Row>
						<Table.Cell colspan={columns} role="status">{m.stock_loading()}</Table.Cell>
					</Table.Row>
				{:then rows}
					{#each rows as row (row.id)}
						{const sign = $derived(row.change === null ? 0 : new Big(row.change).cmp(0))}
						<Table.Row>
							{#if !view.hidden.has('date')}<Table.Cell>
									<time datetime={row.occurred_at}>{date.format(new Date(row.occurred_at))}</time>
								</Table.Cell>{/if}
							{#if !initial}<Table.Cell class="min-w-36 wrap-anywhere whitespace-normal">
									{row.name}
									{#if row.sku}<span class="block text-xs text-muted-foreground">
											{row.sku}
										</span>{/if}
								</Table.Cell>{/if}
							<Table.Cell class="wrap-anywhere whitespace-normal">
								{movementLabels[row.operation]()}
								{#if row.operation === 'reserve' || row.operation === 'release'}
									· {quantity(row.quantity, row.unit)}
								{:else if row.severity}
									· {severities[row.severity]()}
								{/if}
								{#if row.other_environment_name}
									{sign > 0 ? '←' : '→'} {row.other_environment_name}
								{/if}
								{#if row.lot_cost !== null}
									· {m.stock_lot_cost()} {exactly(euros(), row.lot_cost)}
								{/if}
								{#if row.note}<span class="block text-xs text-muted-foreground">
										{row.note}
									</span>{/if}
							</Table.Cell>
							{#if !view.hidden.has('change')}<Table.Cell
									class="text-right tabular-nums {sign < 0
										? 'text-destructive'
										: sign > 0
											? 'text-success'
											: ''}"
								>
									{sign > 0 ? '+' : ''}{quantity(row.change, row.unit)}
								</Table.Cell>
							{/if}{#if !view.hidden.has('balance')}<Table.Cell class="text-right tabular-nums">
									{quantity(row.balance, row.unit)}
								</Table.Cell>{/if}
						</Table.Row>
					{:else}
						<EmptyRow
							{columns}
							icon={HistoryIcon}
							label={view.search || view.filters.operation
								? m.search_no_results()
								: m.stock_no_history()}
						/>
					{/each}
				{:catch error}
					<Table.Row>
						<Table.Cell colspan={columns} role="alert">{ApiError.message(error)}</Table.Cell>
					</Table.Row>
				{/await}
			</Table.Body>
		</Table.Root>
		<TablePagination {view} list="movements" />
	</div>
</Section>
