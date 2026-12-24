<script lang="ts">
	import Big from 'big.js';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { bookDate, money } from '../../accounting/book.js';
	import { shown, statuses } from '../declarations.js';
	import type { Detail } from './urssaf.js';
	import { boxes, type Ca3, warnings } from './ca3.js';
	import Boxes from './Boxes.svelte';
	import Review from './Review.svelte';
	import Proofs from './Proofs.svelte';
	import Confirmation from './Confirmation.svelte';
	let { ca3, detail }: { ca3: Ca3; detail: Detail } = $props();
	const row = $derived(ca3.declaration);
	const refund = $derived(row.figures?.find((item) => item.field === '26')?.amount);
	const pending = $derived(
		row.status === 'credit_pending' && !ca3.filing_warnings.includes('uncertain_allocation')
	);
	const receive = $derived(pending && refund && new Big(refund).gt(0));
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
		</div>
		<div class="flex flex-wrap gap-2">
			<Proofs {row} />
			{#if row.status === 'preparing' || row.status === 'payment_due' || receive}
				{#key row.status}<Confirmation
						{row}
						lines={detail.current}
						calculation={ca3.current}
						refund={receive ? refund : undefined}
					/>{/key}
			{/if}
		</div>
	</div>
	{#if row.filing_date}
		<section class="space-y-2">
			<h2 class="font-semibold">{m.declaration_figures()}</h2>
			<dl
				class="flex flex-wrap gap-x-8 gap-y-3 rounded-lg border p-4 tabular-nums [&_dd]:font-semibold [&_dt]:text-muted-foreground"
			>
				<div>
					<dt>{m.declaration_filing_date()}</dt>
					<dd>{shown(row, 'filing_date')}</dd>
				</div>
				<div>
					<dt>{m.ca3_amount()}</dt>
					<dd>{shown(row, 'amount')}</dd>
				</div>
				{#if row.payment_date}
					<div>
						<dt>{m.declaration_debit()}</dt>
						<dd>{shown(row, 'payment_date')}</dd>
					</div>
					<div>
						<dt>{m.declaration_paid_amount()}</dt>
						<dd>{shown(row, 'amount')}</dd>
					</div>
				{:else if row.credit_date}
					<div>
						<dt>{m.ca3_received()}</dt>
						<dd>{bookDate(row.credit_date)}</dd>
					</div>
				{/if}
				{#each row.figures ?? [] as item (item.field)}
					<div>
						<dt>
							{item.field}{#if Object.hasOwn(boxes, item.field)}
								· {boxes[item.field as keyof typeof boxes]()}{/if}
						</dt>
						<dd>{money(item.amount)}</dd>
					</div>
				{/each}
			</dl>
			{#each ca3.filing_warnings as warning (warning)}<Badge
					variant="warning"
					class="mr-2 h-auto whitespace-normal"
				>
					{warnings[warning]()}
				</Badge>{/each}
		</section>
	{/if}
	{#if ca3.sources_changed}<p role="status">{m.declaration_changed()}</p>{/if}
	{#if row.filing_date}<h2 class="font-semibold">{m.ca3_current()}</h2>{/if}
	<Boxes calculation={ca3.current} lines={detail.current} />
	<Review {ca3} />
	{#if ca3.sources_changed && ca3.filed}
		<h2 class="font-semibold">{m.declaration_filed()}</h2>
		<Boxes calculation={ca3.filed} lines={detail.filed} filed />
	{/if}
</div>
