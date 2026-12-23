<script lang="ts">
	import FileTextIcon from '@lucide/svelte/icons/file-text';
	import PlusIcon from '@lucide/svelte/icons/plus';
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
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';
	import type { Snapshot } from './$types';
	import { columns, headings, shown, status, type Invoice } from './invoices.js';
	import InvoiceForm from './InvoiceForm.svelte';

	let adding = $state(false);
	let records = $state.raw<Invoice[]>();
	let error = $state('');
	const filters = $derived({
		activity: headings.activity(),
		source: headings.source(),
		status: headings.status()
	});
	const optionalColumns = columns.filter((column) => column !== 'reference');
	const view = new TableView<Invoice>(() => records ?? [], {
		reference: (r) => r.issued.reference,
		customer: (r) => r.issued.customer,
		activity: (r) => r.issued.activity,
		source: (r) => r.issued.source,
		status: (r) => status(r).label,
		issue_date: { key: (r) => r.issued.issue_date, text: (r) => shown(r, 'issue_date') },
		due_date: { key: (r) => r.issued.due_date, text: (r) => shown(r, 'due_date') },
		gross: { key: (r) => new Big(r.issued.gross), text: (r) => shown(r, 'gross') },
		outstanding: { key: (r) => new Big(r.outstanding), text: (r) => shown(r, 'outstanding') }
	});
	view.rememberHiddenColumns('invoices', optionalColumns);
	onMount(() => {
		const controller = new AbortController();
		const signal = controller.signal;
		ApiError.unwrap(api.GET('/api/invoices', { signal })).then(
			(rows) => {
				if (!signal.aborted) records = rows;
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

<svelte:head><title>{m.invoices()} · {m.app_name()}</title></svelte:head>

<PageHeader><h1 class="truncate text-sm font-medium">{m.invoices()}</h1></PageHeader>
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
			<Button class="ml-auto" onclick={() => (adding = true)}><PlusIcon />{m.invoice_add()}</Button>
		</div>
		{#if adding}<InvoiceForm invoices={records} onclose={() => (adding = false)} />{/if}
		<div class="min-w-0 rounded-lg border">
			<Table.Root>
				<Table.Header>
					<Table.Row>
						{#each columns as column (column)}
							<SortableHead
								{view}
								{column}
								label={headings[column]()}
								end={column === 'gross' || column === 'outstanding'}
							/>
						{/each}
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each view.rows as row (row.id)}
						{@const href = resolve('/invoices/[id]', { id: String(row.id) })}
						<Table.Row
							class="cursor-pointer"
							onclick={(event: MouseEvent) => {
								if (isRowClick(event)) void goto(href);
							}}
						>
							{#each columns as column (column)}
								{#if !view.hidden.has(column)}
									<Table.Cell
										class={column === 'gross' || column === 'outstanding'
											? 'text-right tabular-nums'
											: ''}
									>
										{#if column === 'reference'}
											<RowLink {href}>
												{shown(row, column)}<span class="sr-only">
													· {shown(row, 'source')}
												</span>
											</RowLink>
										{:else if column === 'status'}
											<Badge variant={status(row).variant}>{shown(row, column)}</Badge>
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
							icon={FileTextIcon}
							label={m.invoice_empty()}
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
			<TablePagination {view} list="invoices" />
		</div>
	{:else}
		<p role="status">{m.action_pending()}</p>
	{/if}
</div>
