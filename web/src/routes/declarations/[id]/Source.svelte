<script lang="ts">
	import { page } from '$app/state';
	import { pushState } from '$app/navigation';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import * as purchases from '../../accounting/purchases.js';
	import * as receipts from '../../accounting/receipts.js';
	import * as invoices from '../../invoices/invoices.js';
	import { bookDate, money } from '../../accounting/book.js';
	import Original from '../../accounting/Original.svelte';
	import SaleFacts from './SaleFacts.svelte';
	import { readSource, sourceName, saleInput, type Source, type Calculation } from './ca3.js';
	import type { Lines } from './urssaf.js';
	const trigger = $props.id();
	let {
		id = trigger,
		source,
		calculation,
		lines,
		line,
		filed = false,
		label,
		review,
		amount
	}: {
		id?: string;
		source: Source;
		calculation: Calculation;
		lines?: Lines | null;
		line?: components['schemas']['Ca3Line'];
		filed?: boolean;
		label?: string;
		review?: Awaited<ReturnType<typeof readSource>>;
		amount?: string;
	} = $props();
	const purchaseKeys = Object.keys(purchases.fields).filter(
		(key): key is keyof purchases.Purchase => key !== 'evidence'
	);
	const sale = $derived('purchase_id' in source ? undefined : saleInput(calculation, source));
	const purchase = $derived(
		'purchase_id' in source
			? lines?.purchases.find((row) => row.id === source.purchase_id)
			: undefined
	);
	const receipt = $derived(
		'purchase_id' in source
			? undefined
			: lines?.receipts.find((row) => row.id === (line?.receipt_id ?? source.receipt_id))
	);

	async function preview() {
		if (review) return review;
		if (filed || purchase || (receipt && !line?.source.invoice_id)) return;
		return readSource(source);
	}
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
			<Dialog.Title>
				{sourceName(source, sale?.invoice?.reference ?? review?.reference)}
			</Dialog.Title>
			{#await preview()}
				<p>{m.action_pending()}</p>
			{:then record}
				{const invoice = $derived(record?.invoice)}
				{const issued = $derived(filed ? sale?.invoice : undefined)}
				{const payment = $derived(purchase?.payment ?? record?.purchase?.payment)}
				{const collection = $derived(receipt ?? record?.receipt)}
				{const original = $derived(
					'evidence_id' in source
						? source.evidence_id
						: filed
							? issued?.original_id
							: record?.original
				)}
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
					{:else if payment}
						{#each purchaseKeys as key (key)}
							{#if payment[key]}<div>
									<dt>{purchases.fields[key]()}</dt>
									<dd>{purchases.valueOfPurchase(payment, key)}</dd>
								</div>{/if}
						{/each}
					{:else if line && (!collection || issued)}
						{#if issued}
							<div>
								<dt>{m.receipt_reference()}</dt>
								<dd>{issued.reference}</dd>
							</div>
							<div>
								<dt>{m.receipt_customer()}</dt>
								<dd>{issued.customer}</dd>
							</div>
						{/if}
						{#if line.tax_date !== collection?.collection_date && line.tax_date !== collection?.vat_date}
							<div>
								<dt>{m.receipt_vat_date()}</dt>
								<dd>{bookDate(line.tax_date)}</dd>
							</div>
						{/if}
						<div>
							<dt>{m.receipt_net()}</dt>
							<dd>{money(issued?.net ?? line.net)}</dd>
						</div>
						<div>
							<dt>{m.settings_vat()}</dt>
							<dd>{money(issued?.vat ?? line.vat)}</dd>
						</div>
					{/if}
					{#if collection}
						{#if invoice || issued}
							<div class="col-span-full border-t pt-3 font-semibold">
								<dt class="inline">{m.bank_receipt()}</dt>
								<dd class="inline">{collection.id}</dd>
							</div>
						{/if}
						{#each receipts.keys as key (key)}
							{#if collection[key]}<div>
									<dt>{receipts.fields[key]()}</dt>
									<dd>{receipts.valueOfReceipt(collection, key)}</dd>
								</div>{/if}
						{/each}
					{/if}
					{#if sale}<SaleFacts facts={sale.facts} source={sale.source} />{/if}
				</dl>
				{#if original}<Original
						id={original}
						title={payment?.reference ??
							issued?.reference ??
							record?.reference ??
							sourceName(source)}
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
