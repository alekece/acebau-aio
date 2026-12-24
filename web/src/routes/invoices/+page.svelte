<script lang="ts">
	import XIcon from '@lucide/svelte/icons/x';
	import { page } from '$app/state';
	import FileTextIcon from '@lucide/svelte/icons/file-text';
	import UploadIcon from '@lucide/svelte/icons/upload';
	import Big from 'big.js';
	import { onMount, tick } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';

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
	import { columnHeadings, columns, shown, status, settled, type Invoice } from './invoices.js';
	import InvoiceImport from './InvoiceImport.svelte';

	let adding = $state(false);
	let importButton = $state<HTMLButtonElement | null>(null);
	async function closeImport() {
		adding = false;
		await tick();
		importButton?.focus();
	}

	let records = $state.raw<Invoice[]>();
	let error = $state('');
	const filters = $derived({
		activity: columnHeadings.activity(),
		source: m.invoice_source(),
		status: columnHeadings.status()
	});
	const optionalColumns = columns.filter((column) => column !== 'reference');
	const compact = new MediaQuery('(width < 75rem)');
	const compactColumns = ['customer', 'issue_date', 'gross', 'status', 'collection_date'] as const;
	const query = page.url.searchParams;
	let outstanding = $state(query.has('outstanding'));
	const period = query.get('period') ?? '';
	const invoices = $derived(
		outstanding
			? records?.filter((row) => !settled(row) && row.issued.issue_date.startsWith(period))
			: records
	);
	const view = new TableView<Invoice>(() => invoices ?? [], {
		reference: (r) => r.issued.reference,
		customer: (r) => r.issued.customer,
		activity: (r) => r.issued.activity,
		source: (r) => r.issued.source,
		status: (r) => status(r).label,
		issue_date: { key: (r) => r.issued.issue_date, text: (r) => shown(r, 'issue_date') },
		due_date: { key: (r) => r.issued.due_date, text: (r) => shown(r, 'due_date') },
		collection_date: {
			key: (r) => (r.receipts.length === 1 ? r.receipts[0].collection_date : ''),
			text: (r) => shown(r, 'collection_date')
		},
		net: { key: (r) => new Big(r.issued.net), text: (r) => shown(r, 'net') },
		vat: { key: (r) => new Big(r.issued.vat), text: (r) => shown(r, 'vat') },
		gross: { key: (r) => new Big(r.issued.gross), text: (r) => shown(r, 'gross') }
	});
	const defaultSort = { column: 'issue_date', descending: true };
	view.sort = defaultSort;
	if (query.has('overdue')) view.filter('status', m.invoice_overdue());
	const activity = query.get('activity');
	if (activity) view.filter('activity', activity);
	view.rememberHiddenColumns('invoices', optionalColumns);
	const compactStart = $derived(
		!view.hidden.has('issue_date')
			? 'issue_date'
			: !view.hidden.has('customer')
				? 'customer'
				: 'reference'
	);
	const compactEnd = $derived(
		!view.hidden.has('gross') ? 'gross' : !view.hidden.has('status') ? 'status' : null
	);
	const showCollection = $derived(!view.hidden.has('collection_date'));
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
			outstanding,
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
			outstanding = state.outstanding;
			view.search = state.search;
			view.filters = state.filters;
			view.perPage = state.perPage;
			view.page = state.page;
			view.sort =
				state.sort && !Object.hasOwn(columnHeadings, state.sort.column) ? defaultSort : state.sort;
		}
	};
</script>

<svelte:head><title>{m.invoices()} · {m.app_name()}</title></svelte:head>

{#snippet paymentStatus(row: Invoice)}
	{@const state = status(row)}
	<Badge
		variant={state.variant}
		class="h-auto rounded-md border-none px-2 py-0.5 text-xs font-normal whitespace-normal"
	>
		{state.label}
	</Badge>
{/snippet}

<PageHeader><h1 class="truncate text-sm font-medium">{m.invoices()}</h1></PageHeader>
<div class="flex min-w-0 flex-col gap-4 p-4 md:p-6">
	{#if error}
		<p role="alert">{error}</p>
	{:else if records}
		<div class="flex flex-wrap items-center gap-2">
			<SearchInput bind:value={view.search} />
			{#if outstanding}
				<Button
					variant="secondary"
					onclick={() => {
						outstanding = false;
						view.page = 1;
					}}
				>
					{m.overview_outstanding()}
					{period}<XIcon />
				</Button>
			{/if}
			<ListControls
				{view}
				{filters}
				columns={Object.fromEntries(
					(compact.current ? compactColumns : optionalColumns).map((key) => [
						key,
						columnHeadings[key]()
					])
				)}
			/>
			<Button bind:ref={importButton} class="ml-auto" onclick={() => (adding = true)}>
				<UploadIcon />{m.invoice_import()}
			</Button>
		</div>
		{#if adding}<InvoiceImport
				invoices={records}
				onimport={(invoice: Invoice) => {
					records = [...(records ?? []), invoice];
				}}
				onclose={closeImport}
			/>{/if}
		<div class="min-w-0 rounded-lg border">
			<Table.Root class={compact.current && showCollection ? 'table-fixed' : undefined}>
				<Table.Header>
					<Table.Row class="bg-muted/50">
						{#if compact.current}
							<SortableHead {view} column={compactStart} label={columnHeadings[compactStart]()} />
							{#if compactEnd}
								<SortableHead
									{view}
									column={compactEnd}
									label={columnHeadings[compactEnd]()}
									end
									class={showCollection ? 'w-[32%]' : 'w-[45%]'}
								/>
							{/if}
							<SortableHead
								{view}
								column="collection_date"
								label={columnHeadings.collection_date()}
								end
								class="w-[34%] px-1 [&_button]:mx-0 [&_button]:h-auto [&_button]:max-w-full [&_button]:px-0 [&_button]:text-right [&_button]:wrap-anywhere [&_button]:whitespace-normal"
							/>
						{:else}
							{#each columns as column (column)}
								<SortableHead
									{view}
									{column}
									label={columnHeadings[column]()}
									end={column === 'net' || column === 'vat' || column === 'gross'}
									class="px-2"
								/>
							{/each}
						{/if}
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each view.rows as row (row.id)}
						{@const href = resolve('/invoices/[id]', { id: String(row.id) })}
						<Table.Row
							class="cursor-pointer focus-within:bg-muted/50"
							onclick={(event: MouseEvent) => {
								if (isRowClick(event)) void goto(href);
							}}
						>
							{#if compact.current}
								<Table.Cell class="h-[3.875rem] wrap-anywhere whitespace-normal">
									<RowLink {href}>
										{#if view.hidden.has('customer')}
											{row.issued.reference}
										{:else}
											{row.issued.customer}<span class="sr-only"> · {row.issued.reference}</span>
										{/if}
									</RowLink>
									{#if !view.hidden.has('issue_date')}
										<div class="mt-1 text-xs text-muted-foreground tabular-nums">
											{shown(row, 'issue_date')}
										</div>
									{/if}
								</Table.Cell>
								{#if compactEnd}
									<Table.Cell class="text-right">
										{#if !view.hidden.has('gross')}
											<div class="font-medium tabular-nums">{shown(row, 'gross')}</div>
										{/if}
										{#if !view.hidden.has('status')}
											<div class="mt-1">{@render paymentStatus(row)}</div>
										{/if}
									</Table.Cell>
								{/if}
								{#if showCollection}
									<Table.Cell class="text-right text-xs whitespace-normal tabular-nums">
										{shown(row, 'collection_date')}
									</Table.Cell>
								{/if}
							{:else}
								{#each columns as column (column)}
									{#if !view.hidden.has(column)}
										<Table.Cell
											class={[
												'px-2',
												(column === 'net' || column === 'vat' || column === 'gross') &&
													'text-right tabular-nums',
												(column === 'customer' ||
													column === 'activity' ||
													column === 'collection_date') &&
													'wrap-anywhere whitespace-normal'
											]}
										>
											{#if column === 'reference'}
												<RowLink {href}>{row.issued.reference}</RowLink>
											{:else if column === 'status'}
												{@render paymentStatus(row)}
											{:else}
												{shown(row, column)}
											{/if}
										</Table.Cell>
									{/if}
								{/each}
							{/if}
						</Table.Row>
					{:else}
						<EmptyRow
							columns={compact.current
								? 1 + Number(Boolean(compactEnd)) + Number(showCollection)
								: columns.length - view.hidden.size}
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
