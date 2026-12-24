<script lang="ts">
	import CopyIcon from '@lucide/svelte/icons/copy';
	import { resolve } from '$app/paths';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { exactly } from '#lib/format.js';
	import { isRowClick } from '#lib/row-click.js';
	import { bookDate, money } from '../../accounting/book.js';
	import { copyAmount, periodLabel } from '../declarations.js';
	import { boxes, order, warnings, sourceName, type Calculation } from './ca3.js';
	import type { Lines } from './urssaf.js';
	import Source from './Source.svelte';

	let {
		calculation,
		lines,
		filed = false
	}: { calculation: Calculation; lines?: Lines | null; filed?: boolean } = $props();
	const euro = new Intl.NumberFormat(getLocale(), {
		style: 'currency',
		currency: 'EUR',
		minimumFractionDigits: 0
	});
	const fields = $derived(
		[...calculation.fields].sort((a, b) => order.indexOf(a.field) - order.indexOf(b.field))
	);
	const estimate = $derived(calculation.estimate);
	const totals = $derived([
		[m.ca3_due(), estimate.vat_due],
		[m.ca3_deductible(), estimate.deductible_vat],
		[m.ca3_credit(), estimate.available_credit],
		[estimate.balance?.startsWith('-') ? m.ca3_excess() : m.ca3_balance(), estimate.balance]
	]);
	let expanded = $state<string>();
</script>

{#snippet detail(box: Calculation['fields'][number])}
	{#if box.source === 'credit' && calculation.previous}
		<Button variant="link" href={resolve('/declarations/[id]', { id: String(box.declaration_id) })}>
			{periodLabel(calculation.previous.period)} · 27 · {money(box.amount)}
		</Button>
	{:else if box.source === 'sales'}
		{#if box.vat}<div class="p-3 font-semibold">{m.settings_vat()} · {money(box.vat)}</div>{/if}
		{#each box.activities as group (group.activity)}
			<div class="p-2">
				<div class="flex flex-wrap justify-between gap-1 font-semibold">
					<span class="wrap-anywhere">{group.activity}</span>{money(group.net)}
					{m.receipt_net()}{#if box.vat}
						· {money(group.vat)} {m.settings_vat()}{/if}
				</div>
				{#each group.lines as line, i (i)}
					<Source
						source={line.source}
						receiptId={line.receipt_id}
						{calculation}
						{lines}
						label={sourceName(line.source) + ' · ' + bookDate(line.tax_date)}
						amount={money(line.net) +
							(box.vat ? ' · ' + money(line.vat) + ' ' + m.settings_vat() : '')}
					/>
				{/each}
			</div>
		{/each}
	{:else if box.source === 'purchases'}
		{#each box.activities as group (group.activity)}
			<div class="p-2">
				<div class="flex flex-wrap justify-between gap-1 font-semibold">
					<span class="wrap-anywhere">{group.activity ?? m.purchase_shared()}</span>{money(
						group.vat
					)}
					{m.settings_vat()}
				</div>
				{#each group.lines as line (line.entry_id)}
					<Source
						source={line}
						{calculation}
						{lines}
						label={sourceName(line) +
							' · ' +
							bookDate(line.payment_date) +
							' · ' +
							periodLabel(line.original_month)}
						amount={money(line.retained_vat)}
					/>
				{/each}
			</div>
		{/each}
	{/if}
{/snippet}

{#if fields.length}
	<div class="overflow-hidden rounded-lg border">
		<Table.Root>
			<Table.Header>
				<Table.Row class="bg-muted/40">
					<Table.Head class="w-20 max-sm:hidden">{m.ca3_box()}</Table.Head>
					<Table.Head>{m.ca3_label()}</Table.Head>
					<Table.Head class="text-right whitespace-normal">
						{filed ? m.declaration_filed() : m.ca3_copy()}
					</Table.Head>
					{#if !filed}<Table.Head class="w-10 p-0"></Table.Head>{/if}
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each fields as box (box.field)}
					{@const open = expanded === box.field}
					{@const toggle = () => (expanded = open ? undefined : box.field)}
					<Table.Row
						class="cursor-pointer"
						onclick={(e: MouseEvent) => {
							if (isRowClick(e)) toggle();
						}}
					>
						<Table.Cell class="h-11 max-sm:hidden">
							<Badge variant="secondary" class="w-10 rounded-md">{box.field}</Badge>
						</Table.Cell>
						<Table.Cell class="h-11 whitespace-normal max-sm:px-2">
							<Button
								variant="link"
								class="inline h-auto p-0 text-left font-normal whitespace-normal text-foreground"
								aria-expanded={open}
								onclick={toggle}
							>
								<span class="mr-1 text-muted-foreground sm:sr-only">{box.field}</span>{boxes[
									box.field
								]()}
							</Button>
						</Table.Cell>
						<Table.Cell class="h-11 text-right tabular-nums max-sm:px-1">
							<span class="text-xs text-muted-foreground">
								{box.unit === 'HT' ? m.receipt_net() : m.settings_vat()}
							</span> <strong class="inline-block min-w-20">{exactly(euro, box.amount)}</strong>
						</Table.Cell>
						{#if !filed}<Table.Cell class="h-11 py-1 pr-2 pl-0">
								<Button
									variant="ghost"
									size="icon-sm"
									aria-label={m.declaration_copy({ category: box.field })}
									onclick={() => copyAmount(box.amount)}
								>
									<CopyIcon />
								</Button>
							</Table.Cell>{/if}
					</Table.Row>
					{#if open}<Table.Row>
							<Table.Cell
								colspan={filed ? 3 : 4}
								class="divide-y bg-muted/25 whitespace-normal max-sm:px-1"
							>
								{@render detail(box)}
							</Table.Cell>
						</Table.Row>{/if}
				{/each}
			</Table.Body>
		</Table.Root>
	</div>
{/if}

<section class="space-y-2">
	<h2 class="font-semibold">{m.ca3_estimate()}</h2>
	<dl
		class="grid grid-cols-2 gap-3 rounded-lg border p-4 tabular-nums md:grid-cols-4 [&_dd]:font-semibold [&_dt]:text-muted-foreground"
	>
		{#each totals as [label, value] (label)}
			<div>
				<dt>{label}</dt>
				<dd>{value == null ? '—' : money(value)}</dd>
			</div>
		{/each}
	</dl>
	{#each calculation.warnings as warning (warning)}<Badge
			variant="warning"
			class="mr-2 h-auto whitespace-normal"
		>
			{warnings[warning]()}
		</Badge>{/each}
</section>
