<script lang="ts">
	import { today } from '@internationalized/date';
	import ClipboardListIcon from '@lucide/svelte/icons/clipboard-list';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import Big from 'big.js';
	import { onMount } from 'svelte';

	import { goto, snapshot } from '$app/navigation';
	import { page } from '$app/state';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import ListControls from '#lib/components/ListControls.svelte';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import RowLink from '#lib/components/RowLink.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';

	import Confirmation from './[id]/Confirmation.svelte';
	import QuickReturns from './QuickReturns.svelte';
	import ReturnAction from './ReturnAction.svelte';
	import {
		authorities,
		columns,
		headings,
		periodLabel,
		shown,
		statuses,
		type Declaration,
		readReturn,
		type ReturnData
	} from './declarations.js';

	type MissingSetting = components['schemas']['MissingSetting'];
	type PreparedDeclarations = components['schemas']['PreparedDeclarations'];

	let quick = $state.raw<ReturnData[]>([]);
	let active = $state.raw<ReturnData>();
	let inactiveVat = $state(false);
	let opening = $state(false);

	const requests = new AbortController();
	const signal = requests.signal;
	let loading = $state(true);
	let records = $state.raw<Declaration[]>();
	let error = $state('');
	let missing = $state.raw<MissingSetting[]>([]);
	let adding = $state(false);
	let month = $state('');
	let preparing = $state(false);
	let monthError = $state('');
	let result = $state.raw<PreparedDeclarations>();
	const lastMonth = today('UTC').subtract({ months: 1 }).toString().slice(0, 7);
	const filters = $derived({
		month: m.declaration_month(),
		year: m.declaration_year(),
		authority: headings.authority(),
		status: headings.status(),
		paidMonth: m.declaration_payment_month(),
		paidYear: m.declaration_payment_year()
	});

	const view = new TableView<Declaration>(() => records ?? [], {
		period: { key: (r) => r.period, text: (r) => [shown(r, 'period'), r.period.slice(0, 7)] },
		month: (r) => periodLabel(r.period, true),
		year: (r) => r.period.slice(0, 4),
		paidMonth: (r) => (r.payment_date ? periodLabel(r.payment_date, true) : ''),
		paidYear: (r) => r.payment_date?.slice(0, 4) ?? '',
		authority: (r) => shown(r, 'authority'),
		status: (r) => shown(r, 'status'),
		filing_date: { key: (r) => r.filing_date ?? '', text: (r) => shown(r, 'filing_date') },
		payment_date: { key: (r) => r.payment_date ?? '', text: (r) => shown(r, 'payment_date') },
		amount: {
			key: (r) => (r.amount == null ? '' : new Big(r.amount)),
			text: (r) => shown(r, 'amount')
		}
	});
	const filtered = $derived(!!view.search.trim() || Object.keys(view.filters).length > 0);
	const paidLabel = $derived.by(() => {
		const { authority, status, paidMonth, paidYear } = view.filters;
		if (!authority || status !== statuses.paid.label() || !paidYear) return;
		return m.declaration_paid_period({
			authority,
			period: [paidMonth, paidYear].filter(Boolean).join(' ')
		});
	});
	function clearFilters() {
		view.search = '';
		view.resetFilters();
		if (page.url.search) void goto(resolve('/declarations'), { replaceState: true });
	}
	function applyQuery() {
		view.search = '';
		view.resetFilters();
		const query = page.url.searchParams;
		const authority = query.get('authority');
		const paid = query.get('paid');
		const period = paid || query.get('period');
		if (authority === 'tva' || authority === 'urssaf')
			view.filter('authority', authorities[authority]());
		if (query.get('status') === 'paid') view.filter('status', statuses.paid.label());
		if (period && /^\d{4}(-(0[1-9]|1[0-2]))?$/.test(period)) {
			view.filter(paid ? 'paidYear' : 'year', period.slice(0, 4));
			if (period.length === 7)
				view.filter(paid ? 'paidMonth' : 'month', periodLabel(period + '-01', true));
		}
	}

	applyQuery();
	onMount(() => {
		void prepareCurrent();
		return () => requests.abort();
	});

	async function prepareCurrent() {
		loading = true;
		error = '';
		try {
			const prepared = await ApiError.unwrap(
				api.POST('/api/declarations', { body: { period: lastMonth + '-01' }, signal })
			);
			if (signal.aborted) return;
			missing = prepared.missing_settings;

			const pending = prepared.declarations.filter(
				(row) => row.status === 'preparing' || row.status === 'payment_due'
			);
			const [history, tasks] = await Promise.all([
				ApiError.unwrap(api.GET('/api/declarations', { signal })),
				Promise.all(
					pending
						.toSorted((a, b) => b.authority.localeCompare(a.authority))
						.map((row) => readReturn(row.id, signal))
				)
			]);
			if (signal.aborted) return;
			records = history.toSorted(
				(a, b) => b.period.localeCompare(a.period) || b.authority.localeCompare(a.authority)
			);
			quick = tasks.filter(
				({ ca3, detail }) =>
					!ca3 ||
					detail.declaration.status === 'payment_due' ||
					(typeof ca3.current.vat_liability === 'object' &&
						ca3.current.vat_liability &&
						ca3.current.vat_liability.from.slice(0, 7) <= lastMonth)
			);
			inactiveVat =
				quick.length > 0 &&
				!prepared.declarations.some(
					(row) => row.authority === 'tva' && row.status !== 'preparing'
				) &&
				!quick.some(({ ca3 }) => ca3);
		} catch (reason) {
			if (signal.aborted) return;
			error = ApiError.message(reason);
			if (!records) {
				const retained = await ApiError.unwrap(api.GET('/api/declarations', { signal })).catch(
					() => undefined
				);
				if (!signal.aborted) records = retained;
			}
		} finally {
			loading = false;
		}
	}

	async function openAction(row: Declaration) {
		if (row.status !== 'preparing' && row.status !== 'payment_due') {
			await goto(returnHref(row));
			return;
		}
		if (opening) return;
		opening = true;
		error = '';
		try {
			active =
				quick.find(({ detail }) => detail.declaration.id === row.id) ??
				(await readReturn(row.id, signal));
		} catch (reason) {
			if (!signal.aborted) error = ApiError.message(reason);
		} finally {
			opening = false;
		}
	}

	function returnHref(row: Declaration) {
		return resolve('/declarations/[id]', { id: String(row.id) });
	}

	async function prepareMonth(event: SubmitEvent) {
		event.preventDefault();
		if (!month || preparing) return;
		preparing = true;
		monthError = '';
		result = undefined;
		const period = `${month}-01`;
		try {
			const prepared = await ApiError.unwrap(
				api.POST('/api/declarations', { body: { period }, signal })
			);
			if (signal.aborted) return;
			records = [
				...(records ?? []).filter((row) => row.period !== period),
				...prepared.declarations
			].sort((left, right) => right.period.localeCompare(left.period));
			if (
				prepared.declarations.length === 1 &&
				!prepared.missing_settings.includes('business_start')
			) {
				await goto(returnHref(prepared.declarations[0]));
			} else {
				result = prepared;
			}
		} catch (reason) {
			if (!signal.aborted) monthError = ApiError.message(reason);
		} finally {
			preparing = false;
		}
	}

	function toggleAdding(open: boolean) {
		if (preparing) return;
		adding = open;
		if (open) {
			month = '';
			monthError = '';
			result = undefined;
		}
	}

	function capture() {
		return {
			query: page.url.search,
			search: view.search,
			filters: $state.snapshot(view.filters),
			page: view.page,
			perPage: view.perPage,
			sort: $state.snapshot(view.sort)
		};
	}

	snapshot({
		capture,
		reset: applyQuery,
		restore: (state) => {
			if (state.query !== page.url.search) {
				applyQuery();
				return;
			}
			view.search = state.search;
			view.filters = state.filters;
			view.perPage = state.perPage;
			view.page = state.page;
			view.sort = state.sort;
		}
	});
</script>

<svelte:head><title>{m.declarations()} · {m.app_name()}</title></svelte:head>

<PageHeader><h1 class="truncate text-sm font-medium">{m.declarations()}</h1></PageHeader>
<div class="flex min-w-0 flex-col gap-4 p-4 md:px-6">
	{#if error}
		<div class="flex flex-wrap items-center gap-2">
			<p role="alert" class="text-sm text-destructive">{error}</p>
			<Button variant="outline" onclick={prepareCurrent} disabled={loading}>
				{m.declaration_retry()}
			</Button>
		</div>
	{/if}
	{@render missingSettings(missing)}
	{#if records}
		{#if filtered}
			<div class="flex flex-wrap items-center gap-2 text-sm">
				{#if paidLabel}<span class="font-medium">{paidLabel}</span>{/if}
				<Button variant="link" class="h-auto p-0" onclick={clearFilters}>
					{m.declaration_all_periods()}
				</Button>
			</div>
		{:else}
			<QuickReturns
				returns={quick}
				{inactiveVat}
				onaction={openAction}
				disabled={loading || opening}
			/>
		{/if}
		<div class="flex flex-wrap items-center gap-2">
			<SearchInput bind:value={view.search} placeholder={m.declaration_search()} />
			<ListControls {view} {filters} columns={{}} />
			<Dialog.Root open={adding} onOpenChange={toggleAdding}>
				<Dialog.Trigger>
					{#snippet child({ props })}
						<Button class="ml-auto" variant="outline" disabled={loading} {...props}>
							<PlusIcon />
							{m.declaration_add_month()}
						</Button>
					{/snippet}
				</Dialog.Trigger>
				<Dialog.Content>
					<Dialog.Header>
						<Dialog.Title>{m.declaration_add_month()}</Dialog.Title>
					</Dialog.Header>
					<form class="grid gap-4" onsubmit={prepareMonth} aria-busy={preparing}>
						<Field.Field>
							<Field.Label for="declaration-month" required>{m.declaration_month()}</Field.Label>
							<Input
								id="declaration-month"
								type="month"
								min="0001-01"
								max={lastMonth}
								required
								disabled={preparing}
								bind:value={month}
								oninput={() => {
									monthError = '';
									result = undefined;
								}}
							/>
						</Field.Field>
						{#if monthError}
							<p role="alert" class="text-destructive">{monthError}</p>
						{/if}
						{#if result}
							{@render missingSettings(result.missing_settings)}
							{#if result.declarations.length}
								<div class="flex flex-wrap gap-2">
									{#each result.declarations as row (row.id)}
										<Button variant="outline" href={returnHref(row)}>
											{m.declaration_open_authority({ authority: authorities[row.authority]() })}
										</Button>
									{/each}
								</div>
							{:else if !result.missing_settings.includes('business_start')}
								<p role="status">{m.declaration_none_for_month()}</p>
							{/if}
						{/if}
						<Dialog.Footer>
							<Button type="submit" disabled={preparing}>{m.add()}</Button>
						</Dialog.Footer>
					</form>
				</Dialog.Content>
			</Dialog.Root>
		</div>
		<div class="min-w-0 rounded-lg border">
			<Table.Root>
				<Table.Header>
					<Table.Row>
						{#each columns as column (column)}
							<SortableHead {view} {column} label={headings[column]()} end={column === 'amount'} />
						{/each}
						<Table.Head class="w-20 text-right">{m.row_actions()}</Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each view.rows as row (row.id)}
						{const href = $derived(returnHref(row))}
						<Table.Row
							class="cursor-pointer"
							onclick={(event: MouseEvent) => {
								if (isRowClick(event)) void goto(href);
							}}
						>
							{#each columns as column (column)}
								<Table.Cell
									class={[
										'h-13',
										column === 'amount' ? 'text-right font-semibold tabular-nums' : '',
										column === 'period' && 'first-letter:uppercase'
									]}
								>
									{#if column === 'period'}
										<RowLink {href}>
											{shown(row, column)}<span class="sr-only">
												· {shown(row, 'authority')}
											</span>
										</RowLink>
									{:else if column === 'status'}
										<Badge variant={statuses[row.status].variant} class="rounded-md text-xs">
											{shown(row, column)}
										</Badge>
									{:else}
										{shown(row, column)}
									{/if}
								</Table.Cell>
							{/each}
							<Table.Cell class="text-right">
								<ReturnAction {row} onaction={openAction} disabled={loading || opening} />
							</Table.Cell>
						</Table.Row>
					{:else}
						<EmptyRow
							columns={columns.length + 1}
							icon={ClipboardListIcon}
							label={m.declaration_empty()}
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
			<TablePagination {view} list="declarations" />
		</div>
	{:else if loading}
		<p role="status">{m.action_pending()}</p>
	{/if}
</div>

{#if active}
	<Confirmation
		row={active.detail.declaration}
		lines={active.detail.current}
		calculation={active.ca3?.current}
		onclose={() => (active = undefined)}
		onsaved={prepareCurrent}
	/>
{/if}

{#snippet missingSettings(settings: MissingSetting[])}
	{#if settings.includes('business_start')}
		<p role="status" class="text-sm text-muted-foreground">
			{m.declaration_missing_business_start()}
		</p>
	{/if}
{/snippet}
