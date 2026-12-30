<script lang="ts">
	import EyeIcon from '@lucide/svelte/icons/eye';
	import PaperclipIcon from '@lucide/svelte/icons/paperclip';
	import TrashIcon from '@lucide/svelte/icons/trash-2';
	import CheckIcon from '@lucide/svelte/icons/check';
	import EmptyState from '#lib/components/EmptyState.svelte';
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
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import IconButton from '#lib/components/IconButton.svelte';
	import { savesEnded } from '#lib/autosave.svelte.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { IsMobile } from '#lib/hooks/is-mobile.svelte.js';
	import { m } from '#lib/paraglide/messages.js';
	import PurchaseStatus from './PurchaseStatus.svelte';
	import PurchasePreview from './PurchasePreview.svelte';
	import PurchaseAttach from './PurchaseAttach.svelte';
	import { TableView } from '#lib/table-view.svelte.js';
	import Book from './Book.svelte';
	import { money } from './book.js';
	import BookFilter from './BookFilter.svelte';
	import PurchaseSelection from './PurchaseSelection.svelte';
	import PurchaseForm from './PurchaseForm.svelte';
	import { fields, isAmount, statuses, valueOfPurchase, type PurchaseRow } from './purchases.js';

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
		if (key === 'gross' && !header) return 'font-semibold';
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
	let fileInput = $state<HTMLInputElement>();
	let attaching = $state<File>();
	let preview = $state<PurchaseRow>();
	let deleting = $state<PurchaseRow>();
	let confirming = $state(false);
	const missing = $derived((all ?? []).filter((row) => !row.evidence_ids.length));
	let revision = $state(0);
	function reload() {
		editing = false;
		attaching = undefined;
		all = undefined;
		revision++;
	}
	const active = $derived(Object.values(selected).filter(Boolean).length);
	const view = new TableView<PurchaseRow>(
		() => book?.page.records ?? [],
		Object.fromEntries(
			columns.map((key) => [
				key,
				(r: PurchaseRow) => {
					if (key === 'evidence') return r.evidence_ids.length ? 1 : 0;
					if (key === 'deduction_month') return r.claimed_month ?? '';
					if (key === 'vat_status') return r.review_status;
					if (key === 'retained_vat') return new Big(r.proposed_vat);
					const value = r.payment[key] ?? '';
					return isAmount(key) && value ? new Big(value) : value;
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
		savesEnded();
		void revision;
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

{#snippet justified()}
	<EmptyState icon={CheckIcon} label={m.purchase_all_justified()}>
		<Button
			variant="outline"
			size="sm"
			onclick={() => {
				reset();
				void goto(resolve('/accounting?tab=purchases'), { replace: true });
			}}
		>
			{m.purchase_see_all()}
		</Button>
	</EmptyState>
{/snippet}

<Book
	list="purchases"
	{view}
	complete={selected.missing_evidence === 'true' &&
	!search &&
	active === 1 &&
	all?.length &&
	!missing.length
		? justified
		: undefined}
	columns={displayed}
	{fields}
	{primary}
	{isAmount}
	{active}
	{error}
	detail={book ? '' : undefined}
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
	selectLabel={(row: PurchaseRow) =>
		m.purchase_select({ reference: row.payment.reference ?? row.payment.supplier })}
>
	{#snippet toolbarActions()}
		<input
			hidden
			type="file"
			aria-label={m.purchase_new_proof()}
			accept=".pdf,.png,.jpeg,.jpg"
			bind:this={fileInput}
			onchange={(e) => {
				attaching = e.currentTarget.files?.[0];
				e.currentTarget.value = '';
			}}
		/>
		<Button variant="outline" disabled={!missing.length} onclick={() => fileInput?.click()}>
			<PaperclipIcon />{m.purchase_new_proof()}
		</Button>
	{/snippet}
	{#snippet rowActions(row: PurchaseRow)}
		{#if row.evidence_ids.length}
			<IconButton label={m.file_library_preview()} onclick={() => (preview = row)}>
				<EyeIcon />
			</IconButton>
		{:else}
			<IconButton label={m.purchase_attach()} href={href(row) + '#proof'}>
				<PaperclipIcon />
			</IconButton>
		{/if}
		<IconButton
			label={m.delete()}
			tone="destructive"
			onclick={() => {
				deleting = row;
				confirming = true;
			}}
		>
			<TrashIcon />
		</IconButton>
	{/snippet}
	{#snippet searchInput()}
		<SearchInput
			placeholder={m.purchase_search()}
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
		{const payment = $derived(row.payment)}
		{#if key === 'supplier'}
			<RowLink href={href(row)}>
				<span class="block max-w-48 truncate max-md:max-w-24">{payment.supplier}</span>
			</RowLink>
			{#if !view.hidden.has('payment_date')}<div class="text-xs text-muted-foreground md:hidden">
					{valueOfPurchase(payment, 'payment_date')}
				</div>{/if}
		{:else if key === 'deduction_month'}
			{row.claimed_month?.slice(0, 7) ?? '—'}
		{:else if key === 'evidence'}
			{row.evidence_ids.length ? m.purchase_attached() : m.purchase_missing()}
		{:else if key === 'vat_status'}
			<PurchaseStatus {row} />
		{:else if key === 'retained_vat'}
			{payment.vat == null ? '—' : money(row.proposed_vat)}
		{:else}
			{valueOfPurchase(payment, key)}
			{#if key === 'gross' && !view.hidden.has('vat_status')}<div class="md:hidden">
					<PurchaseStatus {row} />
				</div>{/if}
		{/if}
	{/snippet}
</Book>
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
	<PurchaseForm rows={all} onsaved={reload} onclose={() => (editing = false)} />
{/if}
{#if attaching}
	<PurchaseAttach
		file={attaching}
		rows={missing}
		onsaved={reload}
		onclose={() => (attaching = undefined)}
	/>
{/if}
{#if preview}
	<PurchasePreview row={preview} onclose={() => (preview = undefined)} />
{/if}
{#if deleting}
	<DeleteDialog
		bind:open={confirming}
		title={m.delete_title({ name: deleting.payment.supplier })}
		description={m.purchase_remove()}
		action={async () => {
			if (!deleting) return;
			const purchase_id = deleting.id;
			await ApiError.unwrap(
				api.DELETE('/api/purchases/{purchase_id}', { params: { path: { purchase_id } } })
			);
			checked.delete(purchase_id);
			reload();
		}}
	/>
{/if}
