<script lang="ts">
	import { page } from '$app/state';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import { fields, keys, valueOfReceipt } from '../../accounting/receipts.js';
	import { shown, statuses } from '../declarations.js';
	import type { Detail } from './urssaf.js';
	import Turnover from './Turnover.svelte';
	import Statement from './Statement.svelte';

	let { detail, title }: { detail: Detail; title: string } = $props();
	const row = $derived(detail.declaration);
	const selected = $derived(page.state.declarationReceipt);
	const receipt = $derived(
		(selected?.filed ? detail.filed : detail.current)?.receipts.find((r) => r.id === selected?.id)
	);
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
	</div>
	<Statement {row} lines={detail.current} />
	{#if detail.sources_changed}
		<p role="status" class="font-medium">{m.declaration_changed()}</p>
		<h2 class="font-semibold">{m.urssaf_current()}</h2>
	{/if}
	<Turnover lines={detail.current} figures={detail.sources_changed ? undefined : row.figures} />
	{#if detail.sources_changed && detail.filed}
		<h2 class="font-semibold">{m.declaration_filed()}</h2>
		<Turnover lines={detail.filed} figures={row.figures} filed />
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
