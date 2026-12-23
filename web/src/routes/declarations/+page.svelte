<script lang="ts">
	import ClipboardListIcon from '@lucide/svelte/icons/clipboard-list';
	import Big from 'big.js';
	import { onMount } from 'svelte';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import ListControls from '#lib/components/ListControls.svelte';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import RowLink from '#lib/components/RowLink.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';
	import type { Snapshot } from './$types';
	import {
		columns,
		headings,
		periodLabel,
		shown,
		statuses,
		type Declaration
	} from './declarations.js';

	let records = $state.raw<Declaration[]>();
	let error = $state('');
	const filters = $derived({
		month: m.declaration_month(),
		year: m.declaration_year(),
		authority: headings.authority(),
		status: headings.status()
	});
	const optionalColumns = columns.filter((column) => column !== 'period');
	const view = new TableView<Declaration>(() => records ?? [], {
		period: { key: (r) => r.period, text: (r) => [shown(r, 'period'), r.period.slice(0, 7)] },
		month: (r) => periodLabel(r.period, true),
		year: (r) => r.period.slice(0, 4),
		authority: (r) => shown(r, 'authority'),
		status: (r) => shown(r, 'status'),
		filing_date: { key: (r) => r.filing_date ?? '', text: (r) => shown(r, 'filing_date') },
		payment_date: { key: (r) => r.payment_date ?? '', text: (r) => shown(r, 'payment_date') },
		amount: {
			key: (r) => (r.amount == null ? '' : new Big(r.amount)),
			text: (r) => shown(r, 'amount')
		}
	});
	view.rememberHiddenColumns('declarations', optionalColumns);

	onMount(() => {
		const controller = new AbortController();
		const signal = controller.signal;
		ApiError.unwrap(api.POST('/api/declarations', { body: {}, signal })).then(
			({ declarations }) => {
				if (!signal.aborted) records = declarations;
			},
			(reason: unknown) => {
				if (!signal.aborted) error = ApiError.message(reason);
			}
		);
		return () => controller.abort();
	});

	function capture() {
		return {
			search: view.search,
			filters: $state.snapshot(view.filters),
			page: view.page,
			perPage: view.perPage,
			sort: $state.snapshot(view.sort)
		};
	}

	export const snapshot: Snapshot<ReturnType<typeof capture>> = {
		capture,
		restore: (state) => {
			view.search = state.search;
			view.filters = state.filters;
			view.perPage = state.perPage;
			view.page = state.page;
			view.sort = state.sort;
		}
	};
</script>

<svelte:head><title>{m.declarations()} · {m.app_name()}</title></svelte:head>

<PageHeader><h1 class="truncate text-sm font-medium">{m.declarations()}</h1></PageHeader>
<div class="flex min-w-0 flex-col gap-4 p-4 md:p-6">
	{#if error}
		<p role="alert">{error}</p>
	{:else if records}
		<div class="flex flex-wrap items-center gap-2">
			<SearchInput bind:value={view.search} />
			<ListControls
				{view}
				{filters}
				columns={Object.fromEntries(optionalColumns.map((key) => [key, headings[key]()]))}
			/>
		</div>
		<div class="min-w-0 rounded-lg border">
			<Table.Root>
				<Table.Header>
					<Table.Row>
						{#each columns as column (column)}
							<SortableHead {view} {column} label={headings[column]()} end={column === 'amount'} />
						{/each}
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each view.rows as row (row.id)}
						{@const href = resolve('/declarations/[id]', { id: String(row.id) })}
						<Table.Row
							class="cursor-pointer"
							onclick={(event: MouseEvent) => {
								if (isRowClick(event)) void goto(href);
							}}
						>
							{#each columns as column (column)}
								{#if !view.hidden.has(column)}
									<Table.Cell class={column === 'amount' ? 'text-right tabular-nums' : ''}>
										{#if column === 'period'}
											<RowLink {href}>
												{shown(row, column)}<span class="sr-only">
													· {shown(row, 'authority')}
												</span>
											</RowLink>
										{:else if column === 'status'}
											<Badge variant={statuses[row.status].variant}>{shown(row, column)}</Badge>
										{:else}
											{shown(row, column)}
										{/if}
									</Table.Cell>
								{/if}
							{/each}
						</Table.Row>
					{:else}
						<EmptyRow
							columns={columns.length - view.hidden.size}
							icon={ClipboardListIcon}
							label={m.declaration_empty()}
							filtered={Boolean(Object.keys(view.filters).length)}
							onclear={view.search || Object.keys(view.filters).length
								? () => {
										view.search = '';
										view.resetFilters();
									}
								: undefined}
						/>
					{/each}
				</Table.Body>
			</Table.Root>
			<TablePagination {view} list="declarations" />
		</div>
	{:else}
		<p role="status">{m.action_pending()}</p>
	{/if}
</div>
