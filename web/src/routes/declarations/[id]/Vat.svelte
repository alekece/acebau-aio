<script lang="ts">
	import Big from 'big.js';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { money } from '../../accounting/book.js';
	import { shown, statuses } from '../declarations.js';
	import type { Detail } from './urssaf.js';
	import { boxes, type Ca3, order, warnings } from './ca3.js';
	import Boxes from './Boxes.svelte';
	import Review from './Review.svelte';
	import Statement from './Statement.svelte';
	import Deductions from './Deductions.svelte';
	let { ca3, detail }: { ca3: Ca3; detail: Detail } = $props();
	const row = $derived(ca3.declaration);
	const refund = $derived(row.figures?.find((item) => item.field === '26')?.amount);
	const pending = $derived(
		row.status === 'credit_pending' && !ca3.filing_warnings.includes('uncertain_allocation')
	);
	const receive = $derived(pending && refund && new Big(refund).gt(0));
	const different = $derived(
		ca3.filed &&
			((row.amount &&
				ca3.filed.estimate.balance != null &&
				!new Big(row.amount).eq(ca3.filed.estimate.balance)) ||
				order.some((field) => {
					// The owner decides how to split a credit between refund and carry-forward.
					if (field === '26' || field === '27') return false;
					const declared = row.figures?.find((item) => item.field === field);
					const proposal = ca3.filed?.fields.find((item) => item.field === field);
					return !new Big(declared?.amount ?? '0').eq(proposal?.amount ?? '0');
				}))
	);
</script>

<div class="space-y-6 text-sm">
	<div class="flex flex-wrap items-center justify-between gap-3">
		<div class="flex flex-wrap items-center gap-3">
			<h1 class="text-xl font-semibold">{m.declaration_tva()} · CA3 · {shown(row, 'period')}</h1>
			<Badge
				variant={row.status === 'preparing' ? 'info' : statuses[row.status].variant}
				class="rounded-md text-xs"
			>
				{pending && !receive ? m.ca3_carried() : shown(row, 'status')}
			</Badge>
			{#if ca3.sales_review.length}<Badge variant="warning" class="rounded-md text-xs">
					{m.ca3_unresolved_sales()}
				</Badge>{/if}
			{#if ca3.purchases_review.length}<Badge variant="warning" class="rounded-md text-xs">
					{m.ca3_unresolved_purchases()}
				</Badge>{/if}
		</div>
	</div>
	<Statement
		{row}
		lines={detail.current}
		calculation={ca3.current}
		refund={receive ? refund : undefined}
	/>
	{#if row.filing_date}
		{#if different}<p role="status">{m.declaration_difference()}</p>{/if}
		<details class="space-y-2" open={!!different}>
			<summary class="cursor-pointer font-semibold">{m.declaration_figures()}</summary>
			<dl
				class="flex flex-wrap gap-x-8 gap-y-3 rounded-lg border p-4 tabular-nums [&_dd]:font-semibold [&_dt]:text-muted-foreground"
			>
				{#each row.figures ?? [] as item (item.field)}
					<div>
						<dt>
							{item.field}{#if Object.hasOwn(boxes, item.field)}
								{' · ' + boxes[item.field as keyof typeof boxes]()}{/if}
						</dt>
						<dd>{money(item.amount)}</dd>
					</div>
				{/each}
			</dl>
			{#each ca3.filing_warnings as warning (warning)}<Badge
					variant="warning"
					class="mr-2 h-auto rounded-md text-xs whitespace-normal"
				>
					{warnings[warning]()}
				</Badge>{/each}
		</details>
	{/if}
	{#if ca3.sources_changed}<p role="status">{m.declaration_changed()}</p>{/if}
	{#if row.filing_date}<h2 class="font-semibold">{m.ca3_current()}</h2>{/if}
	<Boxes calculation={ca3.current} lines={detail.current} />
	<Deductions {ca3} {detail} />
	{#if ca3.sales_review.length || ca3.purchases_review.length}<Review {ca3} />{/if}
	{#if ca3.sources_changed && ca3.filed}
		<h2 class="font-semibold">{m.declaration_filed()}</h2>
		<Boxes calculation={ca3.filed} lines={detail.filed} filed />
	{/if}
</div>
