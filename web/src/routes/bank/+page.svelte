<script lang="ts">
	import CheckIcon from '@lucide/svelte/icons/check';
	import EyeIcon from '@lucide/svelte/icons/eye';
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
	import BookFilter from '../accounting/BookFilter.svelte';
	import { bookDate } from '../accounting/book.js';
	import type { Snapshot } from './$types';
	import {
		classify,
		canPurchase,
		type Classification,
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
	import StatementImport from './StatementImport.svelte';

	const autosave = new Autosave(() => Promise.resolve());
	let bank = $state.raw<Bank>();
	let error = $state('');
	let selected = $state<number>();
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
					match.invoice?.issued.reference ?? ''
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
	view.perPage = 10;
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
	function save(row: Transaction, link: Classification) {
		if (saving) return;
		selected = undefined;
		void autosave.save(async () => {
			if (link === 'unclassified' && row.suggestion) {
				dismissed.push(row.id);
				return;
			}
			await classify(row.id, link);
			if (link === 'unclassified' && row.match.status !== 'ignored' && !dismissed.includes(row.id))
				dismissed.push(row.id);
			await refresh();
		});
	}
</script>

{#snippet statusBadge(status: (typeof statuses)[keyof typeof statuses])}
	<Badge variant={status.variant} class="rounded-md border-none text-xs font-normal">
		{status.label()}
	</Badge>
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
<div class={[debit ? 'hidden' : 'flex', 'min-w-0 flex-col gap-6 p-4 md:p-6 md:pt-12']}>
	{#if error}<p role="alert">{error}</p>
	{:else if bank}
		<section>
			<h2 class="mb-2 text-sm font-semibold">{m.bank_accounts()}</h2>
			<div class="grid gap-4 xl:grid-cols-2">
				{#each bank.accounts as item (account(item))}
					{@const count = item.movement_count}
					<div class="flex flex-wrap items-center gap-3 rounded-lg border px-4 py-3 text-sm">
						<WalletIcon class="size-5 text-muted-foreground" />
						<div class="min-w-0 font-semibold wrap-anywhere">
							{item.iban}
							<p class="text-xs font-normal text-muted-foreground">{item.currency}</p>
						</div>
						<span class="ml-auto text-xs text-muted-foreground">
							{count === 0
								? m.bank_none()
								: count === 1
									? m.bank_one({ count })
									: m.bank_other({ count })}
						</span>
					</div>
				{:else}<p class="text-sm text-muted-foreground">{m.bank_none()}</p>{/each}
			</div>
		</section>
		<section class="min-w-0">
			<h2 class="mb-2 text-sm font-semibold">{m.bank_transactions()}</h2>
			<div class="mb-4 flex flex-wrap items-center gap-2">
				<SearchInput bind:value={view.search} placeholder={m.bank_search()} />
				<ListControls {view} columns={{}}>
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
				<StatementImport onimported={imported} />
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
			</div>
			<div class="rounded-lg border">
				<Table.Root
					class="table-fixed max-xl:block [&_tbody]:max-xl:block [&_td]:max-xl:h-auto [&_thead]:max-xl:hidden"
				>
					<Table.Header>
						<Table.Row class="bg-muted/50">
							<Table.Head class="w-[14%] max-xl:hidden">{m.bank_date()}</Table.Head>
							<Table.Head>{m.bank_description()}</Table.Head>
							<Table.Head class="w-[24%] max-xl:hidden">{m.bank_match()}</Table.Head>
							<Table.Head class="w-[14%] max-xl:hidden">{m.bank_status()}</Table.Head>
							<Table.Head class="w-[41%] text-right xl:w-[15%]">{m.bank_amount()}</Table.Head>
							<Table.Head class="w-24 text-right max-xl:hidden">{m.row_actions()}</Table.Head>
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
									<Table.Cell class="max-xl:hidden">{bookDate(row.booked_on)}</Table.Cell>
									<Table.Cell class="min-w-0 py-2.5 wrap-anywhere whitespace-normal">
										<span class="block text-xs xl:hidden">{bookDate(row.booked_on)}</span>
										<Dialog.Trigger id={`transaction-${row.id}`}>
											{#snippet child({ props })}<Button
													{...props}
													variant="ghost"
													class="h-auto max-w-full justify-start border-0 p-0 text-left font-semibold wrap-anywhere whitespace-normal hover:bg-transparent"
												>
													{row.description}
												</Button>{/snippet}
										</Dialog.Trigger>
										<div class="text-xs text-muted-foreground">{account(row)}</div>
									</Table.Cell>
									<Table.Cell
										data-row-click-ignore
										class="min-w-0 max-xl:col-start-1 max-xl:row-start-2 max-xl:pt-0"
									>
										<MatchSelector {row} {create} {save} disabled={saving} />
									</Table.Cell>
									<Table.Cell class="max-xl:hidden">
										{@render statusBadge(status)}
									</Table.Cell>
									<Table.Cell
										class="text-right font-semibold wrap-anywhere whitespace-normal tabular-nums max-xl:col-start-2 max-xl:row-start-1 max-xl:max-w-36"
									>
										{amount(row)}
										<div class="mt-1 text-xs font-normal xl:hidden">
											{@render statusBadge(status)}
										</div>
									</Table.Cell>
									<Table.Cell data-row-click-ignore class="max-xl:pt-0">
										<div class="flex justify-end gap-0.5">
											{#if row.match.status === 'ignored'}
												<IconButton
													class="text-foreground"
													label={m.bank_restore()}
													disabled={saving}
													onclick={() => save(row, 'unclassified')}
												>
													<EyeIcon />
												</IconButton>
											{:else if row.classification === 'unclassified'}
												{#if row.suggestion}
													{@const suggestion = row.suggestion}
													<IconButton
														class="text-foreground"
														label={m.bank_confirm()}
														disabled={saving}
														onclick={() => save(row, suggestion.link)}
													>
														<CheckIcon />
													</IconButton>
												{/if}
												<IconButton
													class="text-foreground"
													label={m.bank_ignore()}
													disabled={saving}
													onclick={() => save(row, { category: 'ignored' })}
												>
													<XIcon />
												</IconButton>
											{/if}
										</div>
									</Table.Cell>
								</Table.Row>
								<TransactionDetail {row} {create} {save} {saving} />
							</Dialog.Root>
						{:else}
							<EmptyRow
								columns={6}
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
