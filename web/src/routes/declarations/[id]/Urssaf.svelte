<script lang="ts">
	import { page } from '$app/state';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { money } from '../../accounting/book.js';
	import { fields, keys, valueOfReceipt } from '../../accounting/receipts.js';
	import { shown, statuses } from '../declarations.js';
	import { charges, type Detail } from './urssaf.js';
	import Turnover from './Turnover.svelte';
	import Confirmation from './Confirmation.svelte';
	import Proofs from './Proofs.svelte';

	let { detail, title }: { detail: Detail; title: string } = $props();
	const row = $derived(detail.declaration);
	const selected = $derived(page.state.declarationReceipt);
	const receipt = $derived(
		(selected?.filed ? detail.filed : detail.current)?.receipts.find((r) => r.id === selected?.id)
	);
	const reported = $derived(row.urssaf_charges ?? []);
	const company = $derived(reported.find((entry) => !entry.activity));
</script>

<div class="space-y-6 text-sm">
	<div class="flex flex-wrap items-center justify-between gap-3">
		<div class="flex flex-wrap items-center gap-3">
			<h1 class="text-xl font-semibold">{title}</h1>
			<Badge
				variant={row.status === 'preparing' ? 'info' : statuses[row.status].variant}
				class="rounded-md text-xs"
			>
				{shown(row, 'status')}
			</Badge>
		</div>
		<div class="flex flex-wrap gap-2">
			<Proofs {row} />
			{#if row.status === 'preparing' || row.status === 'payment_due'}
				{#key row.status}
					<Confirmation {row} lines={detail.current} />
				{/key}
			{/if}
		</div>
	</div>
	{#if row.filing_date}
		<dl
			class="flex flex-wrap gap-x-10 gap-y-3 rounded-lg border p-4 tabular-nums [&_dd]:font-semibold [&_dt]:text-muted-foreground"
		>
			<div>
				<dt>{m.declaration_filing_date()}</dt>
				<dd>{shown(row, 'filing_date')}</dd>
			</div>
			<div>
				<dt>{m.declaration_due()}</dt>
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
			{/if}
		</dl>
	{/if}
	{#if detail.sources_changed}
		<p role="status" class="font-medium">{m.declaration_changed()}</p>
		<h2 class="font-semibold">{m.urssaf_current()}</h2>
	{/if}
	<Turnover lines={detail.current} figures={detail.sources_changed ? undefined : row.figures} />
	{#if detail.sources_changed && detail.filed}
		<h2 class="font-semibold">{m.declaration_filed()}</h2>
		<Turnover lines={detail.filed} figures={row.figures} filed />
	{/if}
	{#if row.filing_date}
		<section class="space-y-2">
			<h2 class="font-semibold">{m.declaration_figures()}</h2>
			<div class="divide-y rounded-lg border">
				{#each [company, ...reported.filter((entry) => entry.activity)] as entry (entry?.activity)}
					<div class="grid gap-2 p-4 sm:grid-cols-4">
						<h3 class="font-medium wrap-anywhere">{entry?.activity ?? m.urssaf_company()}</h3>
						{#each charges as charge (charge.field)}
							{@const amount = entry?.[charge.field]}
							<dl>
								<dt class="text-muted-foreground">{charge.label()}</dt>
								<dd class="tabular-nums">
									{amount == null ? m.declaration_missing() : money(amount)}
								</dd>
							</dl>
						{/each}
					</div>
				{/each}
			</div>
		</section>
	{/if}
</div>

{#if receipt && selected}
	{@const trigger = 'receipt-' + selected.filed + '-' + receipt.id}
	<Dialog.Root
		open
		onOpenChange={(open) => {
			if (!open) history.back();
		}}
	>
		<Dialog.Content
			class="wrap-anywhere"
			onCloseAutoFocus={(event: Event) => {
				event.preventDefault();
				document.getElementById(trigger)?.focus({ preventScroll: true });
			}}
		>
			<Dialog.Title>{receipt.customer}</Dialog.Title>
			<dl class="divide-y tabular-nums">
				{#each keys as key (key)}
					{#if receipt[key]}<div class="flex justify-between gap-3 py-2">
							<dt class="text-muted-foreground">{fields[key]()}</dt>
							<dd class="text-right font-medium">{valueOfReceipt(receipt, key)}</dd>
						</div>{/if}
				{/each}
			</dl>
		</Dialog.Content>
	</Dialog.Root>
{/if}
