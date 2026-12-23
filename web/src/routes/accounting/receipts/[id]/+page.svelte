<script lang="ts">
	import { refreshAll } from '$app/navigation';
	import { ApiError } from '#lib/api/errors.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import BookEntry from '../../BookEntry.svelte';
	import InvoiceLines from '../../InvoiceLines.svelte';
	import Original from '../../Original.svelte';
	import ReceiptForm from '../../ReceiptForm.svelte';
	import { fields, keys, amounts, valueOfReceipt, type Receipt } from '../../receipts.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
	const { row, invoice, entries } = $derived(data);
	const title = $derived(row?.reference ?? invoice?.issued.reference ?? row?.customer);
	let editing = $state(false);
	async function saved() {
		await refreshAll();
		editing = false;
	}
</script>

{#snippet values(receipt: Receipt, columns: readonly (keyof Receipt)[])}
	<dl class="divide-y tabular-nums">
		{#each columns as key (key)}
			{#if receipt[key]}
				<div class="flex justify-between gap-3 py-2">
					<dt class="text-muted-foreground">{fields[key]()}</dt>
					<dd class="text-right font-medium wrap-anywhere">{valueOfReceipt(receipt, key)}</dd>
				</div>
			{/if}
		{/each}
	</dl>
{/snippet}

<BookEntry book="receipts" {title}>
	{#if row}
		<div class="min-w-0 space-y-6 p-4 text-sm md:p-6 print:p-0">
			<div class="flex flex-wrap items-center justify-between gap-2 print:hidden">
				<h1 class="text-xl font-semibold wrap-anywhere">{title}</h1>
				<Button onclick={() => (editing = true)}>{m.receipt_correct()}</Button>
			</div>
			<div
				class="grid min-w-0 items-start gap-6 lg:grid-cols-[minmax(0,46fr)_minmax(0,54fr)] print:block"
			>
				<div class="min-w-0 space-y-4 print:hidden">
					<h2 class="font-semibold">{m.section_information()}</h2>
					<section class="rounded-lg border p-4">
						<h3 class="text-lg font-semibold wrap-anywhere">{row.customer}</h3>
						<p class="mb-3 text-xs wrap-anywhere text-muted-foreground">{row.activity}</p>
						{@render values({ ...row, issue_date: row.issue_date ?? invoice?.issued.issue_date }, [
							'issue_date',
							...amounts
						])}
					</section>
					<h2 class="font-semibold">{m.receipt_collected()}</h2>
					<div class="rounded-lg border px-4 py-2">
						{@render values(row, [
							'collection_date',
							'vat_date',
							'payment_method',
							'origin',
							'nature'
						])}
					</div>
					{#if invoice}
						<h2 class="font-semibold wrap-anywhere">
							{m.receipt_lines()} · {invoice.issued.reference}
						</h2>
						<InvoiceLines lines={invoice.issued.lines} />
					{/if}
					{#if entries.length > 1}
						<h2 class="font-semibold">{m.receipt_history()}</h2>
						{#each entries as entry, i (i)}
							<details class="border-t pt-2">
								<summary class="cursor-pointer wrap-anywhere">
									{entry.recorded_on} · {entry.reason ?? m.receipt_original()}
								</summary>
								{@render values(entry.receipt, keys)}
							</details>
						{/each}
					{/if}
				</div>
				<div class="min-w-0 space-y-3 lg:sticky lg:top-16">
					<h2 class="font-semibold print:hidden">{m.receipt_reference()}</h2>
					{#if invoice?.original_ids[0]}
						{#key invoice.original_ids[0]}
							<Original id={invoice.original_ids[0]} title={invoice.issued.reference} controls />
						{/key}
					{:else}
						<p
							class="grid min-h-40 place-items-center rounded-lg border bg-muted text-muted-foreground"
						>
							{m.receipt_none()}
						</p>
					{/if}
				</div>
			</div>
		</div>
		{#if editing}
			<ReceiptForm {row} onsaved={saved} onclose={() => (editing = false)} />
		{/if}
	{:else}<p class="p-4" role="alert">{ApiError.message(data.error)}</p>{/if}
</BookEntry>
