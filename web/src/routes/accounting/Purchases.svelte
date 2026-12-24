<script lang="ts">
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';
	import Big from 'big.js';
	import { untrack } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';

	import { page } from '$app/state';
	import { goto, snapshot } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import RowLink from '#lib/components/RowLink.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { IsMobile } from '#lib/hooks/is-mobile.svelte.js';
	import { m } from '#lib/paraglide/messages.js';
	import { money } from './book.js';
	import { TableView } from '#lib/table-view.svelte.js';
	import Book from './Book.svelte';
	import BookFilter from './BookFilter.svelte';
	import PurchaseSelection from './PurchaseSelection.svelte';
	import PurchaseForm from './PurchaseForm.svelte';
	import {
		fields,
		isAmount,
		statuses,
		totals,
		valueOfPurchase,
		type PurchaseRow
	} from './purchases.js';

	const extra = [
		'reference',
		'activity',
		'payment_method',
		'issue_date',
		'other_taxes',
		'retained_vat',
		'evidence'
	] as const;
	const columns = [
		'payment_date',
		'supplier',
		'category',
		'net',
		'vat',
		'gross',
		'vat_status',
		'deduction_month',
		...extra
	] as const;
	type Column = (typeof columns)[number];
	const mobile = new IsMobile();
	const compact = ['payment_date', 'supplier', 'gross', 'vat_status'] as const;
	const remaining = columns.filter((key) => !compact.some((column) => column === key));
	const displayed = $derived(mobile.current ? [...compact, ...remaining] : columns);
	function columnClass(key: Column, header: boolean) {
		if (key === 'supplier') {
			if (header && !view.hidden.has('payment_date'))
				return 'max-md:sr-only max-md:focus-within:not-sr-only';
			return 'max-md:w-full max-md:pr-1';
		}
		if (key === 'payment_date') return header ? 'max-md:w-full' : 'max-md:hidden';
		if (key === 'gross') return 'max-md:font-semibold';
		if (key === 'vat_status' && !view.hidden.has('gross')) return 'max-md:hidden';
		return '';
	}
	const primary = 'supplier';
	const bounds = ['from', 'to'] as const;
	const filters = ['activity', 'category', 'payment_method', 'deduction_month'] as const;
	let search = $state('');
	let selected = $state<
		Partial<
			Record<(typeof filters)[number] | 'from' | 'to' | 'shared' | 'missing_evidence', string>
		> & { vat_status?: keyof typeof statuses }
	>({
		missing_evidence: (page.shallow?.url ?? page.url).searchParams.has('missing_evidence')
			? 'true'
			: undefined
	});
	const checked = new SvelteSet<number>();
	let book = $state.raw<components['schemas']['PurchaseBook']>();
	let all = $state.raw<PurchaseRow[]>();
	let error = $state('');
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
		columns.filter((column) => column !== primary),
		mobile.current ? remaining : extra
	);

	view.sort = { column: 'payment_date', descending: true };
	snapshot({
		capture: () => ({
			search,
			selected: $state.snapshot(selected),
			page: view.page,
			sort: $state.snapshot(view.sort),
			perPage: view.perPage,
			checked: [...checked]
		}),
		restore: (state) => {
			search = state.search;
			selected = state.selected;
			view.perPage = state.perPage;
			view.page = state.page;
			view.sort = state.sort;
			checked.clear();
			for (const id of state.checked) checked.add(id);
		}
	});
	function href(row: PurchaseRow) {
		return resolve('/accounting/purchases/[id]', { id: String(row.id) });
	}
	function filtersChanged() {
		checked.clear();
		view.page = 1;
	}
	function choices(key: (typeof filters)[number]) {
		return [...new SvelteSet((all ?? []).map(({ payment }) => payment[key] ?? ''))]
			.filter(Boolean)
			.sort((a, b) => a.localeCompare(b));
	}
	function reset() {
		selected = {};
		filtersChanged();
	}
	const query = $derived.by(() => {
		const { from, to, shared, missing_evidence, ...rest } = selected;
		return {
			...rest,
			search: search.trim() || undefined,
			missing_evidence: missing_evidence ? missing_evidence === 'true' : undefined,
			from: from || undefined,
			to: to || undefined,
			shared: shared ? shared === 'true' : undefined
		};
	});
	const chosen = $derived(view.matching.filter((row) => checked.has(row.id)));
	$effect(() => {
		const unfiltered = !query.search && !active;
		const controller = new AbortController();
		const signal = controller.signal;
		error = '';
		book = undefined;
		async function load() {
			if (!unfiltered && untrack(() => !all)) {
				const options = await ApiError.unwrap(api.GET('/api/purchases', { signal }));
				if (!signal.aborted) all = options.page.records;
			}
			return ApiError.unwrap(api.GET('/api/purchases', { params: { query }, signal }));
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
</script>

<Book
	list="purchases"
	{view}
	columns={displayed}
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
	onopen={(row: PurchaseRow) => void goto(href(row))}
	selected={checked}
	{columnClass}
	selectLabel={(row: PurchaseRow) => m.purchase_select({ reference: row.payment.reference })}
>
	{#snippet searchInput()}
		<SearchInput
			bind:value={
				() => search,
				(v) => {
					search = v;
					filtersChanged();
				}
			}
		/>
	{/snippet}
	{#snippet filtersInput()}
		{#each bounds as key (key)}
			<label class="grid gap-1.5 text-xs font-medium">
				{key === 'from' ? m.purchase_from() : m.purchase_to()}
				<Input type="date" bind:value={selected[key]} oninput={filtersChanged} />
			</label>
		{/each}
		<BookFilter
			label={m.purchase_evidence()}
			value={selected.missing_evidence}
			choices={['true', 'false']}
			display={(v: string) => (v === 'true' ? m.purchase_missing() : m.purchase_attached())}
			onchange={(v: string | undefined) => {
				selected.missing_evidence = v;
				filtersChanged();
			}}
		/>
		<BookFilter
			label={m.purchase_status()}
			value={selected.vat_status}
			choices={Object.keys(statuses)}
			display={(v: string) => statuses[v as keyof typeof statuses]()}
			onchange={(v: string | undefined) => {
				selected.vat_status = v as keyof typeof statuses | undefined;
				filtersChanged();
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
				filtersChanged();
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
					filtersChanged();
				}}
			/>
		{/each}
	{/snippet}
	{#snippet cell(row: PurchaseRow, key: Column)}
		{@const payment = row.payment}
		{#if key === 'supplier'}
			<div class="flex items-center gap-1">
				<RowLink href={href(row)}>
					<span class="block max-w-48 truncate max-md:max-w-36">{payment.supplier}</span>
				</RowLink>
				{#if !row.evidence_ids.length}
					<Button
						variant="ghost"
						size="icon-xs"
						class="text-muted-foreground [&_svg]:size-4!"
						aria-label={m.purchase_missing()}
						title={m.purchase_missing()}
						href={href(row) + '#proof'}
					>
						<TriangleAlertIcon />
					</Button>
				{/if}
			</div>
			{#if !view.hidden.has('payment_date')}<div class="text-xs text-muted-foreground md:hidden">
					{valueOfPurchase(payment, 'payment_date')}
				</div>{/if}
			{#if view.hidden.has('reference')}<div
					class="max-w-48 truncate text-xs text-muted-foreground max-md:hidden"
				>
					{payment.reference}
				</div>{/if}
		{:else if key === 'category'}
			{payment.category}
			{#if view.hidden.has('activity')}<div class="text-xs text-muted-foreground">
					{valueOfPurchase(payment, 'activity')}
				</div>{/if}
		{:else if key === 'evidence'}
			{row.evidence_ids.length ? m.purchase_attached() : m.purchase_missing()}
		{:else if key === 'vat_status'}
			{@render status(row)}
		{:else}
			{valueOfPurchase(payment, key)}
			{#if key === 'gross' && !view.hidden.has('vat_status')}<div class="md:hidden">
					{@render status(row)}
				</div>{/if}
		{/if}
	{/snippet}
</Book>
{#snippet status(row: PurchaseRow)}
	{@const value = row.payment.vat_status}
	<Badge
		class="rounded-md text-xs"
		variant={value === 'pending' ? 'warning' : value === 'retained' ? 'success' : 'muted'}
	>
		{statuses[value]()}
	</Badge>
{/snippet}
{#if chosen.length}
	<PurchaseSelection
		rows={chosen}
		{query}
		all={chosen.length === view.matching.length}
		onselect={() => {
			for (const row of view.matching) checked.add(row.id);
		}}
		onclear={() => checked.clear()}
	/>
{/if}
{#if editing}
	<PurchaseForm
		onsaved={(row: PurchaseRow) => void goto(href(row))}
		onclose={() => (editing = false)}
	/>
{/if}
