<script lang="ts">
	import Collect from '@lucide/svelte/icons/banknote';
	import View from '@lucide/svelte/icons/eye';
	import Remove from '@lucide/svelte/icons/trash-2';
	import More from '@lucide/svelte/icons/ellipsis';
	import Pencil from '@lucide/svelte/icons/pencil';
	import Download from '@lucide/svelte/icons/download';
	import * as Menu from '#lib/components/ui/dropdown-menu/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import IconButton from '#lib/components/IconButton.svelte';
	import BookFilter from '../accounting/BookFilter.svelte';
	import { periodLabel } from '../declarations/declarations.js';
	import InvoicePreview from './InvoicePreview.svelte';
	import InvoicePayment from './InvoicePayment.svelte';
	import InvoiceExport from './InvoiceExport.svelte';
	import { page } from '$app/state';
	import FileTextIcon from '@lucide/svelte/icons/file-text';
	import UploadIcon from '@lucide/svelte/icons/upload';
	import Big from 'big.js';
	import { onMount, tick } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';

	import { goto, snapshot } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api/client.js';
	import { fresh } from '#lib/autosave.svelte.js';
	import { ApiError } from '#lib/api/errors.js';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import ListControls from '#lib/components/ListControls.svelte';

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

	import { headings, columns, shown, status, settled, periods, type Invoice } from './invoices.js';
	import InvoiceImport from './InvoiceImport.svelte';

	let adding = $state<File[]>();
	let input = $state<HTMLInputElement | null>(null);
	let preview = $state<Invoice>();
	let collecting = $state<Invoice>();
	let exporting = $state(false);
	let removing = $state<Invoice>();
	let removingPending = $state(false);
	let failure = $state('');
	async function remove() {
		if (!removing || removingPending) return;
		removingPending = true;
		failure = '';
		const invoice_id = removing.id;
		try {
			await ApiError.unwrap(
				api.DELETE('/api/invoices/{invoice_id}', { params: { path: { invoice_id } } })
			);
			records = records?.filter((row) => row.id !== invoice_id);
			removing = undefined;
		} catch (reason) {
			failure = ApiError.message(reason);
		} finally {
			removingPending = false;
		}
	}
	let importButton = $state<HTMLButtonElement | null>(null);
	async function closeImport() {
		adding = undefined;
		await tick();
		importButton?.focus();
	}

	let records = $state.raw<Invoice[]>();
	let error = $state('');
	const optionalColumns = columns.filter((column) => column !== 'reference');
	const compact = new MediaQuery('(width < 64rem)');
	const compactColumns = ['customer', 'issue_date', 'gross', 'status', 'collection_date'] as const;
	const query = page.url.searchParams;
	let selectedStatus = $state(
		query.has('overdue') ? m.invoice_overdue() : query.has('outstanding') ? m.invoice_open() : ''
	);
	let issued = $state(query.get('period') ?? '');
	let collected = $state(query.get('collected') ?? '');
	const invoices = $derived(
		records?.filter(
			(row) =>
				(!selectedStatus ||
					(selectedStatus === m.invoice_open()
						? !settled(row)
						: status(row).label === selectedStatus)) &&
				(!issued || row.issued.issue_date.startsWith(issued)) &&
				(!collected ||
					row.receipts.some(
						(receipt) => collected === 'all' || receipt.collection_date.startsWith(collected)
					))
		)
	);
	const choices = $derived([...new Set((records ?? []).map((row) => status(row).label))]);
	function reset() {
		selectedStatus = '';
		issued = '';
		collected = '';
		view.resetFilters();
	}
	function period(value: string) {
		return value === 'all'
			? m.invoice_paid()
			: value.length === 4
				? value
				: periodLabel(value + '-01');
	}
	const view = new TableView<Invoice>(() => invoices ?? [], {
		reference: (r) => r.issued.reference,
		customer: (r) => r.issued.customer,
		activity: (r) => r.issued.activity,
		sales_channel: (r) => r.issued.sales_channel ?? '',
		status: (r) => status(r).label,
		issue_date: { key: (r) => r.issued.issue_date, text: (r) => shown(r, 'issue_date') },
		due_date: { key: (r) => r.issued.due_date ?? '', text: (r) => shown(r, 'due_date') },
		collection_date: {
			key: (r) => (r.receipts.length === 1 ? r.receipts[0].collection_date : ''),
			text: (r) => shown(r, 'collection_date')
		},
		net: { key: (r) => new Big(r.issued.net), text: (r) => shown(r, 'net') },
		vat: { key: (r) => new Big(r.issued.vat), text: (r) => shown(r, 'vat') },
		gross: { key: (r) => new Big(r.issued.gross), text: (r) => shown(r, 'gross') }
	});
	const active = $derived(
		Object.keys(view.filters).length + [selectedStatus, issued, collected].filter(Boolean).length
	);
	const defaultSort = { column: 'issue_date', descending: true };
	view.sort = defaultSort;

	const activity = query.get('activity');
	if (activity) view.filter('activity', activity);
	view.rememberHiddenColumns('invoices', optionalColumns, ['net', 'vat', 'due_date', 'activity']);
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
		fresh(() => ApiError.unwrap(api.GET('/api/invoices', { signal }))).then(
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
			selectedStatus,
			issued,
			collected,
			search: view.search,
			filters: $state.snapshot(view.filters),
			page: view.page,
			perPage: view.perPage,
			sort: $state.snapshot(view.sort)
		};
	}

	snapshot({
		capture,
		restore: (saved) => {
			({ selectedStatus, issued, collected } = saved);
			view.search = saved.search;
			view.filters = saved.filters;
			view.perPage = saved.perPage;
			view.page = saved.page;
			view.sort =
				saved.sort && !Object.hasOwn(headings, saved.sort.column) ? defaultSort : saved.sort;
		}
	});
</script>

{#snippet paymentStatus(row: Invoice)}
	{const state = $derived(status(row))}
	<Badge
		variant={state.variant}
		class="h-auto rounded-md border-none px-2 py-0.5 text-xs font-normal whitespace-normal"
	>
		{state.label}
	</Badge>
{/snippet}

{#snippet actions(row: Invoice)}
	{const reference = $derived(row.issued.reference)}
	<div class="flex justify-end gap-0.5">
		{#if !settled(row)}
			<IconButton
				label={m.invoice_payment_action_label({ reference })}
				onclick={() => (collecting = row)}
			>
				<Collect />
			</IconButton>
		{/if}
		{#if row.original_ids.length}
			<IconButton label={m.invoice_view({ reference })} onclick={() => (preview = row)}>
				<View />
			</IconButton>
		{/if}
		<IconButton
			label={m.invoice_delete({ reference })}
			tone="destructive"
			onclick={() => {
				failure = '';
				removing = row;
			}}
		>
			<Remove />
		</IconButton>
	</div>
{/snippet}
<div class="grid min-w-0 gap-4 text-sm">
	{#if error}
		<p role="alert">{error}</p>
	{:else if records}
		<div class="flex flex-wrap items-center gap-2">
			<SearchInput bind:value={view.search} placeholder={m.invoice_client_search()} />
			<ListControls
				{view}
				{active}
				onreset={reset}
				columns={Object.fromEntries(
					(compact.current ? compactColumns : optionalColumns).map((key) => [key, headings[key]()])
				)}
			>
				<BookFilter
					label={m.invoice_status()}
					value={selectedStatus}
					choices={[...new Set([m.invoice_open(), ...choices])]}
					onchange={(v: string | undefined) => {
						selectedStatus = v ?? '';
						view.page = 1;
					}}
				/>
				<BookFilter
					label={m.invoice_issue_month()}
					value={issued}
					display={period}
					choices={periods(records.map((row) => row.issued.issue_date))}
					onchange={(v: string | undefined) => {
						issued = v ?? '';
						view.page = 1;
					}}
				/>
				<BookFilter
					label={m.receipt_month()}
					value={collected}
					display={period}
					choices={[
						'all',
						...periods(records.flatMap((row) => row.receipts.map((r) => r.collection_date)))
					]}
					onchange={(v: string | undefined) => {
						collected = v ?? '';
						view.page = 1;
					}}
				/>
				{#each ['activity', 'sales_channel'] as const as key (key)}
					<BookFilter
						label={key === 'activity' ? m.receipt_activity() : m.invoice_channel()}
						value={view.filters[key]}
						choices={view.choices(key)}
						onchange={(v: string | undefined) => view.filter(key, v ?? '')}
					/>
				{/each}
			</ListControls>
			<div class="ml-auto flex items-center gap-2">
				<Menu.Root>
					<Menu.Trigger>
						{#snippet child({ props })}
							<Button
								{...props}
								variant="outline"
								size="icon"
								aria-label={m.invoice_actions()}
								title={m.invoice_actions()}
							>
								<More />
							</Button>
						{/snippet}
					</Menu.Trigger>
					<Menu.Content align="end" class="w-max">
						<Menu.Item onSelect={() => (adding = [])}><Pencil />{m.invoice_enter()}</Menu.Item>
						<Menu.Item onSelect={() => (exporting = true)}>
							<Download />{m.invoice_export()}
						</Menu.Item>
					</Menu.Content>
				</Menu.Root>
				{#if !adding}
					<Input
						type="file"
						class="hidden"
						bind:ref={input}
						multiple
						accept=".pdf,.jpg,.jpeg,.png"
						aria-label={m.invoice_browse()}
						onchange={(event: Event & { currentTarget: HTMLInputElement }) => {
							const target = event.currentTarget;
							if (target.files?.length) adding = Array.from(target.files);
						}}
					/>
				{/if}
				<Button bind:ref={importButton} onclick={() => input?.click()}>
					<UploadIcon />{m.invoice_import()}
				</Button>
			</div>
		</div>
		{#if collecting}
			<InvoicePayment
				invoice={collecting}
				onclose={() => (collecting = undefined)}
				onsaved={(updated: Invoice) => {
					records = records?.map((row) => (row.id === updated.id ? updated : row));
					collecting = undefined;
				}}
			/>
		{/if}
		{#if preview}<InvoicePreview invoice={preview} onclose={() => (preview = undefined)} />{/if}
		{#if exporting}<InvoiceExport {collected} onclose={() => (exporting = false)} />{/if}
		{#if removing}
			<Dialog.Root
				open
				onOpenChange={(open) => {
					if (!open && !removingPending) removing = undefined;
				}}
			>
				<Dialog.Content>
					<Dialog.Header>
						<Dialog.Title>
							{m.invoice_delete({ reference: removing.issued.reference })}
						</Dialog.Title><Dialog.Description>{m.invoice_delete_confirm()}</Dialog.Description>
					</Dialog.Header>
					{#if failure}<p role="alert" class="text-destructive">{failure}</p>{/if}
					<Dialog.Footer>
						<Button
							variant="outline"
							disabled={removingPending}
							onclick={() => (removing = undefined)}
						>
							{m.cancel()}
						</Button>
						<Button variant="destructive" disabled={removingPending} onclick={remove}>
							{m.delete()}
						</Button>
					</Dialog.Footer>
				</Dialog.Content>
			</Dialog.Root>
		{/if}
		{#if adding}<InvoiceImport
				files={adding}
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
							<SortableHead {view} column={compactStart} label={headings[compactStart]()} />
							{#if compactEnd}
								<SortableHead
									{view}
									column={compactEnd}
									label={headings[compactEnd]()}
									end
									class={showCollection ? 'w-[32%]' : 'w-[45%]'}
								/>
							{/if}
							<SortableHead
								{view}
								column="collection_date"
								label={headings.collection_date()}
								end
								class="w-[34%] px-1 [&_button]:mx-0 [&_button]:h-auto [&_button]:max-w-full [&_button]:px-0 [&_button]:text-right [&_button]:wrap-anywhere [&_button]:whitespace-normal"
							/>
						{:else}
							{#each columns as column (column)}
								<SortableHead
									{view}
									{column}
									label={headings[column]()}
									end={column === 'net' || column === 'vat' || column === 'gross'}
									class="px-3.5 [&_button>svg.opacity-65]:hidden"
								/>
							{/each}
							<Table.Head class="text-right">{m.row_actions()}</Table.Head>
						{/if}
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each view.rows as row (row.id)}
						{const href = $derived(resolve('/invoices/[id]', { id: String(row.id) }))}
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
											{row.issued.customer}<span
												class="block text-xs font-normal text-muted-foreground"
											>
												{row.issued.reference}
											</span>
										{/if}
									</RowLink>
									{#if !view.hidden.has('issue_date')}
										<div class="mt-1 text-xs text-muted-foreground tabular-nums">
											{shown(row, 'issue_date')}
										</div>
									{/if}
									<div class="-ml-2 flex">{@render actions(row)}</div>
								</Table.Cell>
								{#if compactEnd}
									<Table.Cell class="text-right">
										{#if !view.hidden.has('gross')}
											<div class="font-medium tabular-nums">{shown(row, 'gross')}</div>
										{/if}
										{#if !view.hidden.has('status') && (!showCollection || status(row).variant !== 'success')}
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
												column === 'gross' && 'font-semibold',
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
								{/each}<Table.Cell>{@render actions(row)}</Table.Cell>
							{/if}
						</Table.Row>
					{:else}
						<EmptyRow
							columns={compact.current
								? 1 + Number(Boolean(compactEnd)) + Number(showCollection)
								: columns.length + 1 - view.hidden.size}
							icon={FileTextIcon}
							label={m.invoice_empty()}
							filtered={!!active}
							onclear={view.search || active
								? () => {
										view.search = '';
										reset();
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
