<script lang="ts">
	import { today, getLocalTimeZone } from '@internationalized/date';
	import { accountingPeriod } from '#lib/finance.js';
	import { goto, snapshot } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { tick, untrack } from 'svelte';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import RowLink from '#lib/components/RowLink.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { isRowClick } from '#lib/row-click.js';
	import { periodLabel } from '../declarations/declarations.js';
	import { fields, isAmount, valueOfReceipt } from './receipts.js';
	import Indicators from './Indicators.svelte';
	import PendingActions from './PendingActions.svelte';
	import MonthlyChart from './MonthlyChart.svelte';

	type Overview = components['schemas']['AccountingOverview'];
	const compact = ['collection_date', 'customer', 'gross'];
	const columns = [
		'collection_date',
		'reference',
		'customer',
		'activity',
		'net',
		'vat',
		'gross'
	] as const;
	const opening = accountingPeriod() === 'month' ? today(getLocalTimeZone()).toString() : '';
	let year = $state(opening.slice(0, 4));
	let month = $state(opening.slice(5, 7));
	let activity = $state('');
	let metric = $state('turnover');
	let focus = '';
	snapshot({
		capture: () => ({
			year,
			month,
			activity,
			metric,
			focus:
				document.activeElement?.closest('[id^="overview-"]')?.id ??
				document.activeElement?.closest<HTMLElement>('[data-overview-focus]')?.dataset.overviewFocus
		}),
		restore: (state) => {
			({ year, month, activity, metric } = state);
			focus = state.focus ?? '';
		}
	});
	const period = $derived(month ? year + '-' + month : year);
	let monthly = $state.raw<Overview['monthly']>([]);
	let history = $state.raw<Overview>();
	let selection = $state.raw<Overview>();
	let error = $state('');
	let pending = $state(true);
	const years = $derived(
		[...new Set(history?.monthly.map((row) => row.period.slice(0, 4)))].reverse()
	);
	const activities = $derived(
		[...new Set(history?.monthly.flatMap((row) => row.activities.map((a) => a.activity)))].sort()
	);
	const months = $derived(
		history?.monthly
			.filter((row) => row.period.startsWith(year))
			.map((row) => row.period.slice(5, 7)) ?? []
	);
	const monthLabel = (value: string) => periodLabel(year + '-' + value + '-01', true);
	function choose(date: string) {
		year = date.slice(0, 4);
		month = date.slice(5, 7);
	}

	$effect(() => {
		const controller = new AbortController();
		const signal = controller.signal;
		const query = {
			year: year ? Number(year) : undefined,
			month: month ? Number(month) : undefined,
			activity: activity || undefined
		};
		const request = (params: typeof query | { activity?: string } = {}) =>
			ApiError.unwrap(api.GET('/api/accounting', { params: { query: params }, signal }));
		pending = true;
		error = '';
		const all = untrack(() => history) ?? request();
		const series = activity ? request({ activity }) : all;
		Promise.all([all, series, year ? request(query) : series]).then(
			async ([initial, chart, result]) => {
				if (signal.aborted) return;
				history = initial;
				monthly = query.year ? chart.monthly : chart.yearly;
				selection = result;
				pending = false;
				if (focus) {
					await tick();
					const target = document.getElementById(focus);
					(target?.querySelector('a') ?? target)?.focus();
					focus = '';
				}
			},
			(reason: unknown) => {
				if (!signal.aborted) {
					error = ApiError.message(reason);
					pending = false;
				}
			}
		);
		return () => controller.abort();
	});
	function href({ id, invoice_id }: Overview['recent'][number]) {
		if (invoice_id != null) return resolve('/invoices/[id]', { id: String(invoice_id) });
		return resolve('/accounting/receipts/[id]?from=overview', { id: String(id) });
	}
</script>

{#snippet filter(
	label: string,
	placeholder: string,
	value: string,
	choices: string[],
	change: (v: string) => void,
	display = (v: string) => v,
	disabled = false
)}
	<Select.Root type="single" {value} onValueChange={change} {disabled}>
		<Select.Trigger
			aria-label={label}
			class="max-w-full min-w-0 data-placeholder:text-foreground md:min-w-40"
		>
			<span class="truncate">{value ? display(value) : placeholder}</span>
		</Select.Trigger>
		<Select.Content>
			<Select.Item value="" label={placeholder} />{#each choices as choice (choice)}<Select.Item
					value={choice}
					label={display(choice)}
				/>{/each}
		</Select.Content>
	</Select.Root>
{/snippet}

<div class="flex flex-wrap gap-2">
	{@render filter(m.declaration_year(), m.overview_since(), year, years, choose)}
	{@render filter(
		m.declaration_month(),
		m.overview_year(),
		month,
		months,
		(v) => (month = v),
		monthLabel,
		!year
	)}
	{@render filter(
		m.receipt_activity(),
		m.overview_activities(),
		activity,
		activities,
		(v) => (activity = v)
	)}
</div>
{#if error}
	<p role="alert">{error}</p>
{:else if selection}
	<div
		inert={pending}
		aria-busy={pending}
		class={['space-y-4', pending && 'pointer-events-none opacity-60']}
	>
		<Indicators data={selection} {activity} {period} />
		<div class="grid gap-4 lg:grid-cols-[28%_minmax(0,1fr)]">
			<PendingActions actions={selection.actions} />
			<MonthlyChart {monthly} {activity} {activities} {period} bind:metric {choose} />
		</div>
		<div class="flex items-center justify-between pt-2 text-sm">
			<h2 class="font-semibold">{m.overview_recent()}</h2>
			<Button
				id="overview-book"
				variant="ghost"
				href={resolve('/accounting') +
					'?' +
					new URLSearchParams({ tab: 'invoices', collected: period || 'all', activity }).toString()}
			>
				{m.overview_book()}
			</Button>
		</div>
		<div class="rounded-lg border">
			<Table.Root>
				<Table.Header>
					<Table.Row class="bg-muted/50">
						{#each columns as key (key)}
							<Table.Head
								class={[
									!compact.includes(key) && 'max-sm:hidden',
									isAmount(key) && 'text-right',
									'text-xs text-muted-foreground'
								]}
							>
								{key === 'collection_date' ? m.receipt_collected() + ' ↓' : fields[key]()}
							</Table.Head>
						{/each}
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each selection.recent as row (row.id)}
						<Table.Row
							id={'overview-receipt-' + row.id}
							class="h-13 cursor-pointer"
							onclick={(e: MouseEvent) => {
								if (isRowClick(e)) void goto(href(row));
							}}
						>
							{#each columns as key (key)}
								<Table.Cell
									class={[
										!compact.includes(key) && 'max-sm:hidden',
										isAmount(key) && 'text-right tabular-nums',
										'max-w-48 truncate'
									]}
								>
									{#if key === 'customer'}<RowLink href={href(row)}>
											{row.customer}
										</RowLink>{:else}{valueOfReceipt(row, key)}{/if}
								</Table.Cell>
							{/each}
						</Table.Row>
					{:else}<Table.Row>
							<Table.Cell colspan={columns.length}>{m.receipt_empty()}</Table.Cell>
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		</div>
	</div>
{:else}<p role="status">{m.action_pending()}</p>{/if}
