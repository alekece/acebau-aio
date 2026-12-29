<script lang="ts">
	import { page } from '$app/state';
	import { pushState } from '$app/navigation';
	import { ApiError } from '#lib/api/errors.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import * as purchases from '../../accounting/purchases.js';
	import * as receipts from '../../accounting/receipts.js';
	import * as invoices from '../../invoices/invoices.js';
	import { money } from '../../accounting/book.js';
	import Original from '../../accounting/Original.svelte';
	import SaleFacts from './SaleFacts.svelte';
	import { readSource, sourceName, saleInput, type Source, type Calculation } from './ca3.js';
	import type { Lines } from './urssaf.js';
	let {
		source,
		calculation,
		lines,
		receiptId,
		label,
		review,
		amount
	}: {
		source: Source;
		calculation: Calculation;
		lines?: Lines | null;
		receiptId?: receipts.RecordRow['id'] | null;
		label?: string;
		review?: Awaited<ReturnType<typeof readSource>>;
		amount?: string;
	} = $props();
	const id = $props.id();
	const purchaseKeys = Object.keys(purchases.fields).filter(
		(key): key is keyof purchases.Purchase => key !== 'evidence'
	);
	const sale = $derived('purchase_id' in source ? undefined : saleInput(calculation, source));
</script>

<Button
	{id}
	variant={amount ? 'ghost' : 'link'}
	class={amount
		? 'h-auto w-full justify-between gap-2 text-left whitespace-normal'
		: 'inline h-auto p-0 text-left wrap-anywhere whitespace-normal text-foreground'}
	onclick={() => pushState('', { ca3Source: id })}
>
	<span>{review?.party ?? label ?? sourceName(source)}</span>
	{#if amount}<span class="shrink-0 tabular-nums">{amount}</span>{/if}
</Button>
{#if page.state.ca3Source === id}
	<Dialog.Root
		open
		onOpenChange={(open) => {
			if (!open) history.back();
		}}
	>
		<Dialog.Content
			class="wrap-anywhere sm:max-w-3xl"
			onCloseAutoFocus={(event: Event) => {
				event.preventDefault();
				document.getElementById(id)?.focus({ preventScroll: true });
			}}
		>
			<Dialog.Title>{sourceName(source)}</Dialog.Title>
			{#await review ?? readSource(source)}
				<p>{m.action_pending()}</p>
			{:then record}
				{@const invoice = record.invoice}
				{@const purchase =
					lines?.purchases.find((r) => r.id === record.purchase?.id)?.payment ??
					record.purchase?.payment}
				{@const receipt =
					lines?.receipts.find((r) => r.id === (receiptId ?? record.receipt?.id)) ?? record.receipt}
				<dl
					class="grid gap-3 tabular-nums sm:grid-cols-2 [&_dd]:font-medium [&_dt]:text-muted-foreground"
				>
					{#if invoice}
						{#each invoices.columns as key (key)}
							<div>
								<dt>{invoices.headings[key]()}</dt>
								<dd>{invoices.shown(invoice, key)}</dd>
							</div>
						{/each}
					{:else if purchase}
						{#each purchaseKeys as key (key)}
							{#if purchase[key]}<div>
									<dt>{purchases.fields[key]()}</dt>
									<dd>{purchases.valueOfPurchase(purchase, key)}</dd>
								</div>{/if}
						{/each}
					{/if}
					{#if receipt}
						{#if invoice}
							<div class="col-span-full border-t pt-3 font-semibold">
								<dt class="inline">{m.bank_receipt()}</dt>
								<dd class="inline">{receipt.id}</dd>
							</div>
						{/if}
						{#each receipts.keys as key (key)}
							{#if receipt[key]}<div>
									<dt>{receipts.fields[key]()}</dt>
									<dd>{receipts.valueOfReceipt(receipt, key)}</dd>
								</div>{/if}
						{/each}
					{/if}
					{#if sale}<SaleFacts facts={sale.facts} source={sale.source} />{/if}
				</dl>
				{#if record.original}<Original
						id={record.original}
						title={record.reference ?? sourceName(source)}
					/>{/if}
				{#if invoice}
					<ul class="divide-y">
						{#each invoice.issued.lines as line, i (i)}
							<li class="flex flex-wrap justify-between gap-2 py-2">
								<span>{line.description}</span><span class="tabular-nums">
									{money(line.net)}
									{m.receipt_net()} · {money(line.vat)}
									{m.settings_vat()}
								</span>
							</li>
						{/each}
					</ul>
				{/if}
			{:catch e}<p role="alert">{ApiError.message(e)}</p>{/await}
		</Dialog.Content>
	</Dialog.Root>
{/if}
