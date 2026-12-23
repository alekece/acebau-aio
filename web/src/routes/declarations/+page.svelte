<script lang="ts">
	import { today } from '@internationalized/date';
	import ClipboardListIcon from '@lucide/svelte/icons/clipboard-list';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import Big from 'big.js';
	import { onMount } from 'svelte';

	import { goto } from '$app/navigation';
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
	import type { Snapshot } from './$types';
	import {
		authorities,
		columns,
		headings,
		periodLabel,
		shown,
		statuses,
		type Declaration
	} from './declarations.js';

	type MissingSetting = components['schemas']['MissingSetting'];
	type PreparedDeclarations = components['schemas']['PreparedDeclarations'];

	const missingSettingLabels: Record<MissingSetting, () => string> = {
		business_start: m.declaration_missing_business_start,
		vat_liability: m.declaration_missing_vat_liability
	};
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
		status: headings.status()
	});
	const optionalColumns = columns.filter((column) => column !== 'period');
	const view = new TableView<Declaration>(() => records ?? [], {
		period: { key: (r) => r.period, text: (r) => [shown(r, 'period'), r.period.slice(0, 7)] },
		month: (r) => periodLabel(r.period, true),
		year: (r) => r.period.slice(0, 4),
		authority: (r) => shown(r, 'authority'),
		status: (r) => shown(r, 'status'),
		filing_date: { key: (r) => r.filing_date ?? '', text: (r) => shown(r, 'filing_date') },
		payment_date: { key: (r) => r.payment_date ?? '', text: (r) => shown(r, 'payment_date') },
		amount: {
			key: (r) => (r.amount == null ? '' : new Big(r.amount)),
			text: (r) => shown(r, 'amount')
		}
	});
	view.rememberHiddenColumns('declarations', optionalColumns);

	onMount(() => {
		void prepareCurrent();
		return () => requests.abort();
	});

	async function prepareCurrent() {
		loading = true;
		error = '';
		try {
			const prepared = await ApiError.unwrap(api.POST('/api/declarations', { body: {}, signal }));
			if (signal.aborted) return;
			records = prepared.declarations;
			missing = prepared.missing_settings;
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
			if (prepared.declarations.length === 1 && !prepared.missing_settings.length) {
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
			search: view.search,
			filters: $state.snapshot(view.filters),
			page: view.page,
			perPage: view.perPage,
			sort: $state.snapshot(view.sort)
		};
	}

	export const snapshot: Snapshot<ReturnType<typeof capture>> = {
		capture,
		restore: (state) => {
			view.search = state.search;
			view.filters = state.filters;
			view.perPage = state.perPage;
			view.page = state.page;
			view.sort = state.sort;
		}
	};
</script>

<svelte:head><title>{m.declarations()} · {m.app_name()}</title></svelte:head>

<PageHeader><h1 class="truncate text-sm font-medium">{m.declarations()}</h1></PageHeader>
<div class="flex min-w-0 flex-col gap-4 p-4 md:p-6">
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
		<div class="flex flex-wrap items-center gap-2">
			<SearchInput bind:value={view.search} />
			<ListControls
				{view}
				{filters}
				columns={Object.fromEntries(optionalColumns.map((key) => [key, headings[key]()]))}
			/>
			<Dialog.Root open={adding} onOpenChange={toggleAdding}>
				<Dialog.Trigger>
					{#snippet child({ props })}
						<Button variant="outline" disabled={loading} {...props}>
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
							{:else if !result.missing_settings.length}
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
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each view.rows as row (row.id)}
						{@const href = returnHref(row)}
						<Table.Row
							class="cursor-pointer"
							onclick={(event: MouseEvent) => {
								if (isRowClick(event)) void goto(href);
							}}
						>
							{#each columns as column (column)}
								{#if !view.hidden.has(column)}
									<Table.Cell class={column === 'amount' ? 'text-right tabular-nums' : ''}>
										{#if column === 'period'}
											<RowLink {href}>
												{shown(row, column)}<span class="sr-only">
													· {shown(row, 'authority')}
												</span>
											</RowLink>
										{:else if column === 'status'}
											<Badge variant={statuses[row.status].variant}>{shown(row, column)}</Badge>
										{:else}
											{shown(row, column)}
										{/if}
									</Table.Cell>
								{/if}
							{/each}
						</Table.Row>
					{:else}
						<EmptyRow
							columns={columns.length - view.hidden.size}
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

{#snippet missingSettings(settings: MissingSetting[])}
	{#if settings.length}
		<div role="status">
			<ul class="grid gap-1 text-sm text-muted-foreground">
				{#each settings as setting (setting)}
					<li>{missingSettingLabels[setting]()}</li>
				{/each}
			</ul>
		</div>
	{/if}
{/snippet}
