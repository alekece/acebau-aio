<script lang="ts">
	import EyeIcon from '@lucide/svelte/icons/eye';
	import IconButton from '#lib/components/IconButton.svelte';
	import CopyIcon from '@lucide/svelte/icons/copy';
	import { resolve } from '$app/paths';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import { isRowClick } from '#lib/row-click.js';
	import { bookDate, money } from '../../accounting/book.js';
	import { copyAmount, periodLabel } from '../declarations.js';
	import { displayBoxes, warnings, sourceName, type Calculation } from './ca3.js';
	import type { Lines } from './urssaf.js';
	import Source from './Source.svelte';

	let {
		calculation,
		lines,
		filed = false
	}: { calculation: Calculation; lines?: Lines | null; filed?: boolean } = $props();
	const fields = $derived(displayBoxes(calculation));
	const estimate = $derived(calculation.estimate);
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

<section class="space-y-4">
	<h2 class="font-semibold">{m.ca3_title()}</h2>
	<div class="overflow-hidden rounded-lg border">
		<Table.Root>
			<Table.Header>
				<Table.Row>
					<Table.Head class="w-28 max-sm:hidden">{m.ca3_box()} CA3</Table.Head>
					<Table.Head>{m.ca3_label()}</Table.Head>
					<Table.Head class="text-right whitespace-normal">
						{filed ? m.declaration_filed() : m.bank_amount()}
					</Table.Head>
					<Table.Head class="w-28 text-right max-sm:w-12 max-sm:px-1">{m.row_actions()}</Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each fields as { box, label, key, amount } (key)}
					{@const open = expanded === key}
					{@const toggle = () => (expanded = open ? undefined : key)}
					{@const canInspect =
						(box.source === 'sales' && key !== '08') ||
						(box.source === 'purchases' && filed) ||
						box.source === 'credit'}
					<Table.Row
						class={canInspect ? 'cursor-pointer' : ''}
						onclick={(e: MouseEvent) => {
							if (canInspect && isRowClick(e)) toggle();
						}}
					>
						<Table.Cell class="max-sm:hidden">
							<Badge variant="secondary" class="min-w-10 rounded-md text-xs">{box.field}</Badge>
						</Table.Cell>
						<Table.Cell class="whitespace-normal max-sm:px-2">
							<span class="mr-1 text-muted-foreground sm:hidden">{box.field}</span>{label}
						</Table.Cell>
						<Table.Cell class="text-right font-semibold tabular-nums max-sm:px-1">
							{money(amount)}
						</Table.Cell>
						<Table.Cell class="text-right max-sm:px-1">
							{#if canInspect}
								<IconButton
									label={m.declaration_detail({ label: box.field + ' · ' + label })}
									aria-expanded={open}
									onclick={toggle}
								>
									<EyeIcon />
								</IconButton>
							{/if}
							{#if !filed}
								<IconButton
									label={m.declaration_copy({ category: box.field + ' · ' + label })}
									onclick={() => copyAmount(amount)}
								>
									<CopyIcon />
								</IconButton>
							{/if}
						</Table.Cell>
					</Table.Row>
					{#if open}<Table.Row>
							<Table.Cell colspan={4} class="divide-y bg-muted/25 whitespace-normal max-sm:px-1">
								{@render detail(box)}
							</Table.Cell>
						</Table.Row>{/if}
				{/each}
			</Table.Body>
			<Table.Footer>
				<Table.Row class="font-semibold">
					<Table.Cell class="max-sm:hidden">
						<Badge variant="secondary" class="min-w-10 rounded-md text-xs">TD</Badge>
					</Table.Cell>
					<Table.Cell class="whitespace-normal">
						{estimate.balance?.startsWith('-') ? m.ca3_excess() : m.ca3_balance()}
					</Table.Cell>
					<Table.Cell class="text-right tabular-nums">
						{estimate.balance == null ? '—' : money(estimate.balance)}
					</Table.Cell>
					<Table.Cell class="text-right text-xs text-muted-foreground">
						{m.declaration_calculated()}
					</Table.Cell>
				</Table.Row>
			</Table.Footer>
		</Table.Root>
	</div>
	{#each calculation.warnings as warning (warning)}
		{#if warning !== 'unresolved_sales' && warning !== 'unresolved_purchases'}
			<Badge variant="warning" class="mr-2 h-auto rounded-md text-xs whitespace-normal">
				{warnings[warning]()}
			</Badge>
		{/if}
	{/each}
</section>
