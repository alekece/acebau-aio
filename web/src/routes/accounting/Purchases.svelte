<script lang="ts">
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';
	import Big from 'big.js';
	import { SvelteSet } from 'svelte/reactivity';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { money } from './book.js';
	import { TableView } from '#lib/table-view.svelte.js';
	import Book from './Book.svelte';
	import BookFilter from './BookFilter.svelte';
	import PurchaseDetail from './PurchaseDetail.svelte';
	import PurchaseForm from './PurchaseForm.svelte';
	import {
		fields,
		isAmount,
		statuses,
		totals,
		valueOfPurchase,
		type PurchaseRow
	} from './purchases.js';

	const columns = [
		'payment_date',
		'supplier',
		'evidence',
		'vat_status',
		'deduction_month',
		'reference',
		'activity',
		'category',
		'payment_method',
		'issue_date',
		...totals
	] as const;
	const primary = 'supplier';
	const bounds = ['from', 'to'] as const;
	const filters = ['activity', 'category', 'payment_method', 'deduction_month'] as const;
	let search = $state('');
	let selected = $state<
		Partial<
			Record<(typeof filters)[number] | 'from' | 'to' | 'shared' | 'missing_evidence', string>
		> & { vat_status?: keyof typeof statuses }
	>({});
	let revision = $state(0);
	let book = $state.raw<components['schemas']['PurchaseBook']>();
	let all = $state.raw<PurchaseRow[]>([]);
	let error = $state('');
	let opened = $state<PurchaseRow>();
	let editing = $state(false);
	const active = $derived(Object.values(selected).filter(Boolean).length);
	const view = new TableView<PurchaseRow>(
		() => book?.page.records ?? [],
		Object.fromEntries(
			columns.map((key) => [
				key,
				(r: PurchaseRow) => {
					if (key === 'evidence') return r.evidence_ids.length ? 1 : 0;
					const value = r.payment[key] ?? '';
					return isAmount(key) ? new Big(value) : value;
				}
			])
		)
	);
	view.rememberHiddenColumns(
		'purchases',
		columns.filter((column) => column !== primary)
	);

	function choices(key: (typeof filters)[number]) {
		return [...new SvelteSet(all.map(({ payment }) => payment[key] ?? ''))]
			.filter(Boolean)
			.sort((a, b) => a.localeCompare(b));
	}
	function reset() {
		selected = {};
		view.page = 1;
	}
	function saved(row: PurchaseRow) {
		editing = false;
		opened = opened ? undefined : row;
		all = [row, ...all.filter((r) => r.id !== row.id)];
		revision++;
	}
	$effect(() => {
		void revision;
		const { from, to, shared, missing_evidence, ...rest } = selected;
		const query = {
			...rest,
			search: search.trim() || undefined,
			missing_evidence: missing_evidence ? missing_evidence === 'true' : undefined,
			from: from || undefined,
			to: to || undefined,
			shared: shared ? shared === 'true' : undefined
		};
		const unfiltered = !query.search && !active;
		const controller = new AbortController();
		const signal = controller.signal;
		error = '';
		book = undefined;
		ApiError.unwrap(api.GET('/api/purchases', { params: { query }, signal }))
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
</script>

<Book
	list="purchases"
	{view}
	{columns}
	{fields}
	{primary}
	{isAmount}
	{active}
	{error}
	detail={book
		? totals.map((key) => fields[key]() + ' ' + money(book!.totals[key])).join(' · ')
		: undefined}
	onreset={reset}
	onclear={active || search
		? () => {
				search = '';
				reset();
			}
		: undefined}
	onadd={() => (editing = true)}
	onopen={(row: PurchaseRow) => (opened = row)}
	selectLabel={(row: PurchaseRow) => m.purchase_select({ reference: row.payment.reference })}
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
		{#each bounds as key (key)}
			<label class="grid gap-1.5 text-xs font-medium">
				{key === 'from' ? m.purchase_from() : m.purchase_to()}
				<Input type="date" bind:value={selected[key]} oninput={() => (view.page = 1)} />
			</label>
		{/each}
		<BookFilter
			label={m.purchase_evidence()}
			value={selected.missing_evidence}
			choices={['true', 'false']}
			display={(v: string) => (v === 'true' ? m.purchase_missing() : m.purchase_attached())}
			onchange={(v: string | undefined) => {
				selected.missing_evidence = v;
				view.page = 1;
			}}
		/>
		<BookFilter
			label={m.purchase_status()}
			value={selected.vat_status}
			choices={Object.keys(statuses)}
			display={(v: string) => statuses[v as keyof typeof statuses]()}
			onchange={(v: string | undefined) => {
				selected.vat_status = v as keyof typeof statuses | undefined;
				view.page = 1;
			}}
		/>
		<BookFilter
			label={m.purchase_scope()}
			value={selected.shared}
			choices={['true', 'false']}
			display={(v: string) => (v === 'true' ? m.purchase_shared() : m.purchase_specific())}
			onchange={(v: string | undefined) => {
				selected.shared = v;
				if (v === 'true') selected.activity = undefined;
				view.page = 1;
			}}
		/>
		{#each filters as key (key)}
			<BookFilter
				label={fields[key]()}
				value={selected[key]}
				choices={choices(key)}
				display={key === 'deduction_month' ? (value: string) => value.slice(0, 7) : undefined}
				onchange={(v: string | undefined) => {
					selected[key] = v;
					if (key === 'activity' && v) selected.shared = undefined;
					view.page = 1;
				}}
			/>
		{/each}
	{/snippet}
	{#snippet cell(row: PurchaseRow, key: (typeof columns)[number])}
		{#if key === 'evidence'}
			{#if row.evidence_ids.length}
				<Button variant="link" class="h-auto p-0" onclick={() => (opened = row)}>
					{m.purchase_evidence()}
				</Button>
			{:else}
				<Button variant="link" class="h-auto p-0 text-destructive" onclick={() => (opened = row)}>
					<TriangleAlertIcon />{m.purchase_missing()}
				</Button>
			{/if}
		{:else}
			{valueOfPurchase(row.payment, key)}
		{/if}
	{/snippet}
</Book>
{#if editing}
	<PurchaseForm row={opened} onsaved={saved} onclose={() => (editing = false)} />
{:else if opened}
	<PurchaseDetail
		row={opened}
		onedit={() => (editing = true)}
		onclose={() => (opened = undefined)}
		onupload={(row: PurchaseRow) => {
			opened = row;
			revision++;
		}}
	/>
{/if}
