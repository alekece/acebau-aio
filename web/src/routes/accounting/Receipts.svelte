<script lang="ts">
	import Big from 'big.js';
	import { SvelteMap, SvelteSet } from 'svelte/reactivity';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { money } from './book.js';
	import { TableView } from '#lib/table-view.svelte.js';
	import Book from './Book.svelte';
	import BookFilter from './BookFilter.svelte';
	import { fields, keys, amounts, isAmount, valueOfReceipt, type RecordRow } from './receipts.js';
	import ReceiptDetail from './ReceiptDetail.svelte';
	import ReceiptForm from './ReceiptForm.svelte';

	const primary = 'customer';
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
	view.rememberHiddenColumns(
		'receipts',
		columns.filter((column) => column !== primary)
	);
	function choices(key: keyof typeof filters) {
		const values = all.map((row) => (key === 'month' ? row.collection_date.slice(0, 7) : row[key]));
		return [...new SvelteSet(values)].sort((a, b) => a.localeCompare(b));
	}
	const active = $derived(Object.values(selectedFilters).filter(Boolean).length);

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

<Book
	list="receipts"
	{view}
	{columns}
	{fields}
	{primary}
	{isAmount}
	{active}
	error={error || invoiceError}
	detail={book && invoices
		? amounts.map((key) => fields[key]() + ' ' + money(book!.totals[key])).join(' · ')
		: undefined}
	onreset={reset}
	onclear={active || search
		? () => {
				search = '';
				reset();
			}
		: undefined}
	onadd={() => (editing = true)}
	onopen={(row: RecordRow) => (opened = row)}
	selectLabel={(row: RecordRow) => m.receipt_select({ customer: row.customer })}
>
	{#snippet searchInput()}
		<SearchInput
			bind:value={
				() => search,
				(v) => {
					search = v;
					view.page = 1;
				}
			}
		/>
	{/snippet}
	{#snippet filtersInput()}
		{#each filterKeys as key (key)}
			<BookFilter
				label={filters[key]()}
				value={selectedFilters[key]}
				choices={choices(key)}
				onchange={(v: string | undefined) => {
					selectedFilters[key] = v;
					view.page = 1;
				}}
			/>
		{/each}
	{/snippet}
	{#snippet cell(row: RecordRow, key: (typeof columns)[number])}
		{key === 'reference' ? reference(row) || '—' : valueOfReceipt(row, key)}
	{/snippet}
</Book>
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
