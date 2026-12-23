<script lang="ts">
	import Big from 'big.js';
	import { untrack } from 'svelte';
	import { SvelteMap, SvelteSet } from 'svelte/reactivity';

	import { goto, snapshot } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import RowLink from '#lib/components/RowLink.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import { IsMobile } from '#lib/hooks/is-mobile.svelte.js';
	import { m } from '#lib/paraglide/messages.js';
	import { money } from './book.js';
	import { TableView } from '#lib/table-view.svelte.js';
	import Book from './Book.svelte';
	import BookFilter from './BookFilter.svelte';
	import { fields, amounts, isAmount, valueOfReceipt, type RecordRow } from './receipts.js';
	import ReceiptForm from './ReceiptForm.svelte';

	const primary = 'customer';
	const columns = [
		'collection_date',
		'reference',
		'customer',
		'activity',
		'nature',
		'payment_method',
		...amounts
	] as const;
	type Column = (typeof columns)[number];
	const headings = {
		...fields,
		collection_date: m.receipt_collected,
		payment_method: m.receipt_method
	};
	const mobile = new IsMobile();
	const compact = ['collection_date', 'customer', 'gross', 'reference'] as const;
	const remaining = columns.filter((key) => !compact.some((column) => column === key));
	const displayed = $derived(mobile.current ? [...compact, ...remaining] : columns);
	function columnClass(key: Column, header: boolean) {
		if (key === 'customer') {
			if (header && !view.hidden.has('collection_date')) return 'max-md:hidden';
			return 'max-md:min-w-[47vw] max-md:max-w-[47vw] whitespace-normal wrap-anywhere';
		}
		if (key === 'collection_date') return header ? 'max-md:min-w-[47vw]' : 'max-md:hidden';
		if (key === 'reference' && !view.hidden.has('gross'))
			return 'max-md:hidden whitespace-normal wrap-anywhere';
		if (key === 'gross' || key === 'reference')
			return 'max-md:min-w-[calc(53vw-4rem)] max-md:max-w-[calc(53vw-4rem)] max-md:font-semibold max-md:text-right';
		return 'whitespace-normal wrap-anywhere max-md:min-w-32';
	}
	function href(row: RecordRow) {
		return resolve('/accounting/receipts/[id]', { id: String(row.id) });
	}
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
	let all = $state.raw<RecordRow[]>();
	let error = $state('');
	const checked = new SvelteSet<number>();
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
	view.sort = { column: 'collection_date', descending: true };
	snapshot({
		capture: () => ({
			search,
			selectedFilters: $state.snapshot(selectedFilters),
			page: view.page,
			sort: $state.snapshot(view.sort),
			perPage: view.perPage,
			checked: [...checked]
		}),
		restore: (state) => {
			search = state.search;
			selectedFilters = state.selectedFilters;
			view.perPage = state.perPage;
			view.page = state.page;
			view.sort = state.sort;
			checked.clear();
			for (const id of state.checked) checked.add(id);
		}
	});
	function choices(key: keyof typeof filters) {
		const values = (all ?? []).map((row) =>
			key === 'month' ? row.collection_date.slice(0, 7) : row[key]
		);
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
		async function load() {
			if (!unfiltered && untrack(() => !all)) {
				const options = await ApiError.unwrap(api.GET('/api/receipts', { signal }));
				if (!signal.aborted) all = options.page.records;
			}
			return ApiError.unwrap(api.GET('/api/receipts', { params: { query }, signal }));
		}
		load()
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
		if (all) all = [row, ...all];
		revision++;
	}
</script>

<Book
	list="receipts"
	{view}
	columns={displayed}
	fields={headings}
	{columnClass}
	selected={checked}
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
	onopen={(row: RecordRow) => void goto(href(row))}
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
	{#snippet cell(row: RecordRow, key: Column)}
		{#if key === 'customer'}
			<RowLink href={href(row)}>{row.customer}</RowLink>
			{#if mobile.current && !view.hidden.has('collection_date')}<div
					class="text-xs text-muted-foreground"
				>
					{valueOfReceipt(row, 'collection_date')}
				</div>{/if}
		{:else if key === 'reference'}
			{reference(row) || '—'}
		{:else}
			{valueOfReceipt(row, key)}
			{#if mobile.current && key === 'gross' && !view.hidden.has('reference')}<div
					class="text-xs font-normal wrap-anywhere whitespace-normal text-muted-foreground"
				>
					{reference(row) || '—'}
				</div>{/if}
		{/if}
	{/snippet}
</Book>
{#if editing}
	<ReceiptForm onsaved={saved} onclose={() => (editing = false)} />
{/if}
