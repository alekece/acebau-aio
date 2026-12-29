<script lang="ts">
	import CheckIcon from '@lucide/svelte/icons/check';
	import EyeIcon from '@lucide/svelte/icons/eye';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import UndoIcon from '@lucide/svelte/icons/undo-2';
	import WalletIcon from '@lucide/svelte/icons/wallet';
	import XIcon from '@lucide/svelte/icons/x';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import { toast } from 'svelte-sonner';
	import { ApiError } from '#lib/api/errors.js';
	import { Autosave } from '#lib/autosave.svelte.js';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import IconButton from '#lib/components/IconButton.svelte';
	import ListControls from '#lib/components/ListControls.svelte';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';
	import BookEntry from '../accounting/BookEntry.svelte';
	import type { PurchaseRow } from '../accounting/purchases.js';
	import PurchaseForm from '../accounting/PurchaseForm.svelte';
	import InvoiceTerm from '../invoices/InvoiceTerm.svelte';
	import BookFilter from '../accounting/BookFilter.svelte';
	import { bookDate } from '../accounting/book.js';
	import type { Snapshot } from './$types';
	import {
		classify,
		canPurchase,
		type Match,
		type Collectible,
		collect,
		type Movement,
		loadBank,
		amount,
		account,
		statuses,
		type Bank,
		type Transaction
	} from './bank.js';
	import MatchSelector from './MatchSelector.svelte';
	import TransactionDetail from './TransactionDetail.svelte';
	import BankBalances from './BankBalances.svelte';
	import PayoutDetail from './PayoutDetail.svelte';
	import PayoutImport from './PayoutImport.svelte';
	import Original from '../accounting/Original.svelte';
	import StatementImport from './StatementImport.svelte';

	const autosave = new Autosave(() => Promise.resolve());
	let bank = $state.raw<Bank>();
	let error = $state('');
	let selected = $state<number>();
	let statement = $state<Transaction>();
	let dismissed = $state<number[]>([]);
	const rows = $derived(
		bank?.rows.map((row) =>
			row.suggestion && dismissed.includes(row.id)
				? { ...row, suggestion: undefined, match: { status: 'unclassified', label: '' } as const }
				: row
		) ?? []
	);
	const view: TableView<Transaction> = new TableView(() => rows, {
		description: (row) => row.description,
		match: {
			key: (row) => row.match.label,
			text: (row) =>
				[row.match, ...row.choices.map((choice) => choice.details)].flatMap((match) => [
					match.label,
					match.purchase?.payment.reference ?? ''
				])
		},
		account: { key: account, text: () => '', filter: account },
		status: {
			key: (row) => row.match.status,
			text: () => '',
			filter: (row) =>
				view.filters.status === 'unclassified' && row.suggestion ? 'unclassified' : row.match.status
		}
	});
	const columns = $derived({
		date: m.bank_date(),
		account: m.bank_account(),
		match: m.bank_match(),
		status: m.bank_status()
	});
	view.rememberHiddenColumns('bank', ['date', 'account', 'match', 'status'], ['account']);
	const controller = new AbortController();
	onMount(() => {
		loadBank(controller.signal).then(
			(result) => (bank = result),
			(reason) => (error = ApiError.message(reason))
		);
		return () => {
			controller.abort();
			toast.dismiss('bank-import-reload');
		};
	});

	async function reloadImported() {
		try {
			bank = await loadBank(controller.signal);
			toast.dismiss('bank-import-reload');
		} catch {
			if (controller.signal.aborted) return;
			toast.warning(m.bank_import_saved_reload(), {
				id: 'bank-import-reload',
				duration: Infinity,
				action: { label: m.bank_import_reload(), onClick: () => void reloadImported() }
			});
		}
	}

	if (page.url.searchParams.has('unclassified')) view.filter('status', 'unclassified');

	async function imported() {
		view.search = '';
		view.resetFilters();
		view.filter('status', 'unclassified');
		await reloadImported();
		if (!controller.signal.aborted) await autosave.save();
	}

	function capture() {
		return {
			search: view.search,
			filters: $state.snapshot(view.filters),
			page: view.page,
			perPage: view.perPage,
			dismissed: $state.snapshot(dismissed),
			selected
		};
	}
	export const snapshot: Snapshot<ReturnType<typeof capture>> = {
		capture,
		restore: (state) => {
			view.search = state.search;
			view.filters = state.filters;
			view.perPage = state.perPage;
			view.page = state.page;
			selected = state.selected;
			dismissed = state.dismissed;
		}
	};

	function statusLabel(status: string) {
		if (status === 'suggestion') return m.bank_suggestions();
		return statuses[status as keyof typeof statuses].label();
	}

	const saving = $derived(autosave.status === 'saving');
	const debit = $derived(rows.find((row) => row.id === page.state.bankDebit && canPurchase(row)));
	// Forward can restore a purchase entry after its debit has been classified.
	$effect(() => {
		if (bank && page.state.bankDebit !== undefined && !debit) {
			void goto(resolve('/bank'), { shallow: true, replace: true });
		}
	});
	async function create(row: Transaction) {
		selected = undefined;
		await goto(resolve('/accounting?tab=purchases'), {
			shallow: true,
			state: { bankDebit: row.id }
		});
		document.getElementById('purchase-supplier')?.focus();
	}
	async function refresh() {
		try {
			bank = await loadBank(controller.signal);
		} catch (reason) {
			error = ApiError.message(reason);
		}
	}
	function purchased(_: PurchaseRow, source?: Movement) {
		if (debit && debit.id === source?.id) history.back();
		void autosave.save(refresh);
	}
	let collection = $state.raw<{ row: Transaction; invoice: Collectible }>();
	let method = $state('');
	async function recordPayment() {
		if (!collection || !method || saving) return;
		const { row, invoice } = collection;
		collection = undefined;
		await autosave.save(async () => {
			await collect(row, invoice, method);
			await refresh();
		});
	}
	function save(row: Transaction, link: Match) {
		if (saving) return;
		selected = undefined;
		if (link !== 'unclassified' && 'kind' in link) {
			method = '';
			collection = { row, invoice: link };
			return;
		}
		void autosave.save(async () => {
			if (link === 'unclassified' && row.suggestion) {
				dismissed.push(row.id);
				return;
			}
			await classify(row, link);
			if (link === 'unclassified' && row.match.status !== 'ignored' && !dismissed.includes(row.id))
				dismissed.push(row.id);
			await refresh();
		});
	}
</script>

{#snippet statusBadge(status: (typeof statuses)[keyof typeof statuses])}
	{#if status === statuses.unclassified}
		<span class="text-muted-foreground" aria-hidden="true">—</span><span class="sr-only">
			{status.label()}
		</span>
	{:else}
		<Badge variant={status.variant} class="rounded-md text-xs">{status.label()}</Badge>
	{/if}
{/snippet}

<svelte:head><title>{debit ? m.purchase_add() : m.bank()} · {m.app_name()}</title></svelte:head>
{#if debit}
	<BookEntry book="purchases" title={m.purchase_add()}>
		<div class="min-w-0 p-4 text-sm md:p-6">
			<PurchaseForm {debit} onsaved={purchased} onclose={() => history.back()} />
		</div>
	</BookEntry>
{:else}
	<PageHeader {autosave}><h1 class="truncate text-sm font-medium">{m.bank()}</h1></PageHeader>
{/if}
<div class={[debit ? 'hidden' : 'flex', 'min-w-0 flex-col gap-5 p-4 md:px-6']}>
	{#if error}<p role="alert">{error}</p>
	{:else if bank}
		<BankBalances accounts={bank.accounts} history={bank.history} />
		<section class="min-w-0">
			<h2 class="sr-only">{m.bank_transactions()}</h2>
			<div class="mb-4 flex flex-wrap items-center gap-2">
				<SearchInput bind:value={view.search} placeholder={m.bank_search()} />
				<ListControls {view} {columns}>
					<BookFilter
						label={m.bank_account()}
						value={view.filters.account}
						choices={bank.accounts.map(account)}
						onchange={(value: string | undefined) => view.filter('account', value ?? '')}
					/>
					<BookFilter
						label={m.bank_status()}
						value={view.filters.status}
						choices={Object.keys(statuses)}
						display={statusLabel}
						onchange={(value: string | undefined) => view.filter('status', value ?? '')}
					/>
				</ListControls>
				{#each Object.entries(view.filters) as [key, value] (key)}
					<Button
						size="sm"
						variant="outline"
						class="max-w-full"
						onclick={() => view.filter(key, '')}
					>
						<span class="truncate">{key === 'status' ? statusLabel(value) : value}</span><XIcon />
					</Button>
				{/each}
				<div class="ml-auto flex flex-wrap justify-end gap-2">
					<PayoutImport onchange={refresh} />
					<StatementImport onimported={imported} />
				</div>
			</div>
			<div class="rounded-lg border">
				<Table.Root
					class="table-fixed max-xl:block [&_tbody]:max-xl:block [&_td]:max-xl:h-auto [&_thead]:max-xl:hidden"
				>
					<Table.Header>
						<Table.Row class="bg-muted/50">
							{#if !view.hidden.has('date')}<Table.Head class="w-[13%]">
									{m.bank_date()}
								</Table.Head>{/if}
							<Table.Head>{m.bank_description()}</Table.Head>
							{#if !view.hidden.has('account')}<Table.Head class="w-[12%]">
									{m.bank_account()}
								</Table.Head>{/if}
							<Table.Head class="w-[15%] text-right">{m.bank_amount()}</Table.Head>
							{#if !view.hidden.has('match')}<Table.Head class="w-[22%]">
									{m.bank_match()}
								</Table.Head>{/if}
							{#if !view.hidden.has('status')}<Table.Head class="w-[14%]">
									{m.bank_status()}
								</Table.Head>{/if}
							<Table.Head class="w-32 text-right">{m.row_actions()}</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each view.rows as row (row.id)}
							{@const status = statuses[row.match.status]}
							<Dialog.Root
								open={selected === row.id}
								onOpenChange={(open) => (selected = open ? row.id : undefined)}
							>
								<Table.Row
									class="cursor-pointer max-xl:grid max-xl:grid-cols-[minmax(0,1fr)_auto] max-xl:items-center"
									onclick={(event: MouseEvent) => {
										if (isRowClick(event)) selected = row.id;
									}}
								>
									{#if !view.hidden.has('date')}
										<Table.Cell class="max-xl:hidden">{bookDate(row.booked_on)}</Table.Cell>
									{/if}
									<Table.Cell class="min-w-0 py-2.5 wrap-anywhere whitespace-normal">
										{#if !view.hidden.has('date')}<span class="block text-xs xl:hidden">
												{bookDate(row.booked_on)}
											</span>{/if}
										<Dialog.Trigger id={`transaction-${row.id}`}>
											{#snippet child({ props })}<Button
													{...props}
													variant="ghost"
													class="h-auto max-w-full justify-start border-0 p-0 text-left font-semibold wrap-anywhere whitespace-normal hover:bg-transparent"
												>
													{row.description}
												</Button>{/snippet}
										</Dialog.Trigger>
										{#if row.payout_id}
											<div data-row-click-ignore><PayoutDetail {row} onchange={refresh} /></div>
										{/if}
										{#if !view.hidden.has('account')}
											<div class="text-xs text-muted-foreground xl:hidden">{account(row)}</div>
										{/if}
									</Table.Cell>
									{#if !view.hidden.has('account')}
										<Table.Cell class="max-xl:hidden" title={account(row)}>
											•••• {row.iban.slice(-4)}
										</Table.Cell>
									{/if}
									<Table.Cell
										class="text-right font-semibold wrap-anywhere whitespace-normal tabular-nums max-xl:col-start-2 max-xl:row-start-1 max-xl:max-w-36"
									>
										<span class={row.amount.startsWith('-') ? 'text-destructive' : 'text-success'}>
											{amount(row)}
										</span>
										{#if !view.hidden.has('status')}
											<div class="mt-1 text-xs font-normal xl:hidden">
												{@render statusBadge(status)}
											</div>
										{/if}
									</Table.Cell>
									{#if !view.hidden.has('match')}
										<Table.Cell
											data-row-click-ignore
											class="min-w-0 max-xl:col-start-1 max-xl:row-start-2 max-xl:pt-0"
										>
											<MatchSelector {row} {create} {save} disabled={saving} />
										</Table.Cell>
									{/if}
									{#if !view.hidden.has('status')}
										<Table.Cell class="max-xl:hidden">{@render statusBadge(status)}</Table.Cell>
									{/if}
									<Table.Cell
										data-row-click-ignore
										class="max-xl:col-start-2 max-xl:row-start-2 max-xl:pt-0"
									>
										<div class="flex justify-end gap-0.5">
											{#if row.match.status === 'ignored'}
												<IconButton
													label={m.bank_restore()}
													disabled={saving}
													onclick={() => save(row, 'unclassified')}
												>
													<UndoIcon />
												</IconButton>
											{:else if row.suggestion}
												{@const suggestion = row.suggestion}
												<IconButton
													label={m.bank_confirm()}
													class="hover:bg-success/10 hover:text-success focus-visible:text-success"
													disabled={saving}
													onclick={() => save(row, suggestion.link)}
												>
													<CheckIcon />
												</IconButton>
												<IconButton
													tone="destructive"
													label={m.bank_reject()}
													disabled={saving}
													onclick={() => save(row, 'unclassified')}
												>
													<XIcon />
												</IconButton>
											{:else if canPurchase(row)}
												<IconButton
													label={m.bank_purchase_create()}
													disabled={saving}
													onclick={() => create(row)}
												>
													<PlusIcon />
												</IconButton>
											{/if}
											<IconButton label={m.bank_view_statement()} onclick={() => (statement = row)}>
												<EyeIcon />
											</IconButton>
										</div>
									</Table.Cell>
								</Table.Row>
								<TransactionDetail {row} {create} {save} {saving} />
							</Dialog.Root>
						{:else}
							<EmptyRow
								columns={7 - view.hidden.size}
								icon={WalletIcon}
								label={m.bank_none()}
								filtered
								onclear={bank.rows.length
									? () => {
											view.search = '';
											view.resetFilters();
										}
									: undefined}
							/>
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination {view} list="bank" />
			</div>
		</section>
	{:else}<p>{m.action_pending()}</p>{/if}
</div>

<Dialog.Root
	open={!!statement}
	onOpenChange={(open) => {
		if (!open) statement = undefined;
	}}
>
	<Dialog.Content class="sm:max-w-4xl">
		<Dialog.Title>{m.bank_statement()}</Dialog.Title>
		{#if statement}<Original id={statement.file_id} title={m.bank_statement()} controls />{/if}
	</Dialog.Content>
</Dialog.Root>

{#if collection}
	<Dialog.Root
		open
		onOpenChange={(open) => {
			if (!open) collection = undefined;
		}}
	>
		<Dialog.Content>
			<Dialog.Header>
				<Dialog.Title>{m.invoice_payment_title()}</Dialog.Title>
				<Dialog.Description>
					{collection.invoice.reference} · {collection.invoice.customer}
				</Dialog.Description>
			</Dialog.Header>
			<div class="flex flex-wrap justify-between gap-2">
				<span>{m.receipt_collected()} · {bookDate(collection.row.booked_on)}</span>
				<strong class="tabular-nums">
					{amount({ ...collection.row, amount: collection.invoice.amount })}
				</strong>
			</div>
			<InvoiceTerm kind="payment_method" preferred="Virement" bind:value={method} />
			<Dialog.Footer>
				<Button variant="outline" onclick={() => (collection = undefined)}>{m.cancel()}</Button>
				<Button disabled={!method || saving} onclick={recordPayment}>
					{m.invoice_payment_action()}
				</Button>
			</Dialog.Footer>
		</Dialog.Content>
	</Dialog.Root>
{/if}
