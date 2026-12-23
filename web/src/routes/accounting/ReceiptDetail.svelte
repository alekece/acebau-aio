<script lang="ts">
	import { untrack } from 'svelte';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { money } from './book.js';
	import { fields, keys, valueOfReceipt, type Receipt, type RecordRow } from './receipts.js';
	import Original from './Original.svelte';

	let {
		row,
		invoice,
		onclose,
		onedit
	}: {
		row: RecordRow;
		invoice: components['schemas']['InvoiceRecord'] | undefined;
		onclose: () => void;
		onedit: () => void;
	} = $props();
	const details = untrack(() =>
		ApiError.unwrap(
			api.GET('/api/receipts/{receipt_id}/history', { params: { path: { receipt_id: row.id } } })
		)
	);
</script>

{#snippet values(receipt: Receipt)}
	<dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1.5 tabular-nums">
		{#each keys as key (key)}
			{#if receipt[key]}<dt class="text-muted-foreground">{fields[key]()}</dt>
				<dd class="text-right font-medium wrap-anywhere">{valueOfReceipt(receipt, key)}</dd>{/if}
		{/each}
	</dl>
{/snippet}
<Dialog.Root
	open
	onOpenChange={(open) => {
		if (!open) onclose();
	}}
>
	<Dialog.Content class="sm:max-w-6xl">
		<Dialog.Header>
			<Dialog.Title class="pr-8 wrap-anywhere">{row.customer}</Dialog.Title>
		</Dialog.Header>
		{#await details}
			<p>{m.action_pending()}</p>
		{:then entries}
			<div class="grid min-w-0 gap-5 md:grid-cols-[minmax(0,2fr)_minmax(0,3fr)]">
				<div class="min-w-0 space-y-5 md:max-h-[68vh] md:overflow-y-auto md:pr-3">
					{@render values(row)}
					{#if invoice}
						<h3 class="font-semibold">{m.receipt_lines()} · {invoice.issued.reference}</h3>
						<Table.Root>
							<Table.Header>
								<Table.Row>
									<Table.Head>{m.receipt_description()}</Table.Head><Table.Head class="text-right">
										{m.receipt_net()}
									</Table.Head><Table.Head class="text-right">{m.settings_vat()}</Table.Head>
								</Table.Row>
							</Table.Header>
							<Table.Body>
								{#each invoice.issued.lines as line, i (i)}
									<Table.Row>
										<Table.Cell class="wrap-anywhere whitespace-normal">
											{line.description}
										</Table.Cell><Table.Cell class="text-right tabular-nums">
											{money(line.net)}
										</Table.Cell><Table.Cell class="text-right tabular-nums">
											{money(line.vat)}
										</Table.Cell>
									</Table.Row>
								{/each}
							</Table.Body>
						</Table.Root>
					{/if}

					{#if entries.length > 1}
						<h3 class="font-semibold">{m.receipt_history()}</h3>
						{#each entries as entry, i (i)}
							<details class="border-t pt-2">
								<summary class="mb-2 cursor-pointer wrap-anywhere">
									{entry.recorded_on} · {entry.reason ?? m.receipt_original()}
								</summary>
								{@render values(entry.receipt)}
							</details>
						{/each}
					{/if}
				</div>
				<div class="grid min-h-40 place-items-center rounded-lg border bg-muted md:h-[68vh]">
					{#if invoice?.original_ids[0]}
						<Original id={invoice.original_ids[0]} title={invoice.issued.reference} />
					{:else}<p class="text-muted-foreground">{m.receipt_none()}</p>{/if}
				</div>
			</div>
		{:catch e}<p role="alert">{ApiError.message(e)}</p>{/await}
		<Dialog.Footer><Button onclick={onedit}>{m.receipt_correct()}</Button></Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
