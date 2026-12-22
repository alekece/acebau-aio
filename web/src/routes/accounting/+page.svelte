<script lang="ts">
	import BookOpenIcon from '@lucide/svelte/icons/book-open';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import Big from 'big.js';
	import { SvelteMap, SvelteSet } from 'svelte/reactivity';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import ListControls from '#lib/components/ListControls.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import TabbedHeader from '#lib/components/TabbedHeader.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';
	import { UrlTab } from '#lib/url-tab.svelte.js';
	import {
		fields,
		keys,
		amounts,
		isAmount,
		money,
		valueOfReceipt,
		type RecordRow
	} from './receipts.js';
	import ReceiptDetail from './ReceiptDetail.svelte';
	import ReceiptForm from './ReceiptForm.svelte';

	const tab = new UrlTab({ receipts: m.receipts });
	const columns = keys.filter((key) => key !== 'issue_date' && key !== 'vat_date');
	const filters = {
		activity: m.receipt_activity,
		month: m.receipt_month,
		payment_method: m.receipt_payment,
		origin: m.receipt_origin,
		nature: m.receipt_nature
	};
	const filterKeys = Object.keys(filters) as (keyof typeof filters)[];
	let search = $state('');
	let selectedFilters = $state<Partial<Record<keyof typeof filters, string>>>({});
	let revision = $state(0);
	let book = $state.raw<components['schemas']['ReceiptBook']>();
	let all = $state.raw<RecordRow[]>([]);
	let error = $state('');
	let opened = $state<RecordRow>();
	let editing = $state(false);
	const selected = new SvelteSet<number>();
	let invoices = $state.raw<Map<number, components['schemas']['InvoiceRecord']>>();
	let invoiceError = $state('');
	function reference(row: RecordRow) {
		return row.reference ?? invoices?.get(row.id)?.issued.reference ?? '';
	}
	$effect(() => {
		const controller = new AbortController();
		const signal = controller.signal;
		ApiError.unwrap(api.GET('/api/invoices', { signal }))
			.then((list) => {
				const linked = new SvelteMap<number, components['schemas']['InvoiceRecord']>();
				for (const invoice of list) for (const id of invoice.receipt_ids) linked.set(id, invoice);
				invoices = linked;
			})
			.catch((e) => {
				if (!signal.aborted) invoiceError = ApiError.message(e);
			});
		return () => controller.abort();
	});
	const view = new TableView<RecordRow>(() => book?.page.records ?? [], {
		collection_date: (r) => r.collection_date,
		customer: (r) => r.customer,
		origin: (r) => r.origin,
		nature: (r) => r.nature,
		activity: (r) => r.activity,
		payment_method: (r) => r.payment_method,
		reference,
		net: (r) => new Big(r.net),
		vat: (r) => new Big(r.vat),
		gross: (r) => new Big(r.gross)
	});
	function choices(key: keyof typeof filters) {
		const values = all.map((row) => (key === 'month' ? row.collection_date.slice(0, 7) : row[key]));
		return [...new SvelteSet(values)].sort((a, b) => a.localeCompare(b));
	}
	const active = $derived(Object.values(selectedFilters).filter(Boolean).length);
	const count = $derived(view.matching.filter((r) => selected.has(r.id)).length);

	$effect(() => {
		void revision;
		const { month, ...rest } = selectedFilters;
		const query = {
			...rest,
			search: search.trim() || undefined,
			from: month ? month + '-01' : undefined,
			to: month
				? new Date(Date.UTC(Number(month.slice(0, 4)), Number(month.slice(5)), 0))
						.toISOString()
						.slice(0, 10)
				: undefined
		};
		const unfiltered = !query.search && !active;
		const controller = new AbortController();
		const signal = controller.signal;
		error = '';
		book = undefined;
		ApiError.unwrap(api.GET('/api/receipts', { params: { query }, signal }))
			.then((data) => {
				if (signal.aborted) return;
				book = data;
				if (unfiltered) all = data.page.records;
			})
			.catch((e) => {
				if (!signal.aborted) error = ApiError.message(e);
			});
		return () => controller.abort();
	});
	function reset() {
		selectedFilters = {};
		view.page = 1;
	}
	function saved(row: RecordRow) {
		editing = false;
		opened = undefined;
		all = [row, ...all.filter((r) => r.id !== row.id)];
		revision++;
	}
</script>

<TabbedHeader title={m.accounting()} href={resolve('/accounting')} {tab} />
<div class="flex min-w-0 flex-col gap-4 p-4 md:p-6">
	<Tabs.Root value={tab.current} onValueChange={(value: string) => tab.open(value)}>
		<Tabs.List><Tabs.Trigger value="receipts">{m.receipts()}</Tabs.Trigger></Tabs.List>
		<div class="mt-2 flex flex-wrap items-center gap-2">
			<SearchInput
				bind:value={
					() => search,
					(v) => {
						search = v;
						view.page = 1;
					}
				}
			/>
			<ListControls
				{view}
				columns={Object.fromEntries(
					columns.filter((k) => k !== 'customer').map((k) => [k, fields[k]()])
				)}
				{active}
				onreset={reset}
			>
				{#each filterKeys as key (key)}
					<div class="grid gap-1.5">
						<span class="text-xs font-medium">{filters[key]()}</span>
						<Select.Root
							type="single"
							value={selectedFilters[key] ?? ''}
							onValueChange={(v: string) => {
								selectedFilters[key] = v || undefined;
								view.page = 1;
							}}
						>
							<Select.Trigger class="w-full min-w-0" aria-label={filters[key]()}>
								<span class="truncate">{selectedFilters[key] || m.list_all()}</span>
							</Select.Trigger>
							<Select.Content>
								<Select.Item value="" label={m.list_all()} />
								{#each choices(key) as choice (choice)}<Select.Item
										value={choice}
										label={choice}
									/>{/each}
							</Select.Content>
						</Select.Root>
					</div>
				{/each}
			</ListControls>
			{#if selected.size}<Button variant="secondary" onclick={() => selected.clear()}>
					{m.receipt_selected({ count: selected.size })} ×
				</Button>{/if}
			<Button class="ml-auto" onclick={() => (editing = true)}>
				<PlusIcon />{m.receipt_add()}
			</Button>
		</div>
		<Tabs.Content value="receipts" class="mt-2">
			{#if error || invoiceError}<p role="alert">{error || invoiceError}</p>
			{:else if book && invoices}
				<div class="min-w-0 rounded-lg border">
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<Table.Head>
									<Checkbox
										aria-label={m.receipt_all()}
										disabled={!view.matching.length}
										checked={count > 0 && count === view.matching.length}
										indeterminate={count > 0 && count < view.matching.length}
										onCheckedChange={(checked) => {
											for (const r of view.matching)
												if (checked) selected.add(r.id);
												else selected.delete(r.id);
										}}
									/>
								</Table.Head>
								{#each columns as key (key)}
									<SortableHead {view} column={key} label={fields[key]()} end={isAmount(key)} />
								{/each}
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each view.rows as row (row.id)}
								<Table.Row
									class="cursor-pointer"
									onclick={(e: MouseEvent) => {
										if (isRowClick(e)) opened = row;
									}}
								>
									<Table.Cell>
										<Checkbox
											aria-label={m.receipt_select({ customer: row.customer })}
											checked={selected.has(row.id)}
											onCheckedChange={(checked) =>
												checked ? selected.add(row.id) : selected.delete(row.id)}
										/>
									</Table.Cell>
									{#each columns as key (key)}
										{#if !view.hidden.has(key)}
											<Table.Cell class={isAmount(key) ? 'text-right tabular-nums' : ''}>
												{#if key === 'customer'}<Button
														variant="link"
														class="h-auto p-0"
														onclick={() => (opened = row)}
													>
														{row.customer}
													</Button>
												{:else if key === 'reference'}{reference(row) || '—'}
												{:else}{valueOfReceipt(row, key)}{/if}
											</Table.Cell>
										{/if}
									{/each}
								</Table.Row>
							{:else}
								<EmptyRow
									columns={columns.length + 1}
									icon={BookOpenIcon}
									label={m.receipt_empty()}
									filtered={!!active}
									onclear={active || search
										? () => {
												search = '';
												reset();
											}
										: undefined}
								/>
							{/each}
						</Table.Body>
					</Table.Root>
					<TablePagination
						{view}
						list="receipts"
						detail={amounts
							.map((key) => fields[key]() + ' ' + money(book!.totals[key]))
							.join(' · ')}
					/>
				</div>
			{:else}<p>{m.action_pending()}</p>{/if}
		</Tabs.Content>
	</Tabs.Root>
</div>
{#if editing}
	<ReceiptForm row={opened} onsaved={saved} onclose={() => (editing = false)} />
{:else if opened}
	<ReceiptDetail
		row={opened}
		invoice={invoices?.get(opened.id)}
		onedit={() => (editing = true)}
		onclose={() => (opened = undefined)}
	/>
{/if}
