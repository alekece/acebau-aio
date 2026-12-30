<script lang="ts">
	import PencilIcon from '@lucide/svelte/icons/pencil';
	import { resolve } from '$app/paths';
	import IconButton from '#lib/components/IconButton.svelte';
	import { ApiError } from '#lib/api/errors.js';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { money } from '../../accounting/book.js';
	import SaleFacts from './SaleFacts.svelte';
	import Source from './Source.svelte';
	import { readSource, reason, saleInput, type Ca3, sourceName } from './ca3.js';

	let { ca3 }: { ca3: Ca3 } = $props();
	const rows = $derived([...ca3.sales_review, ...ca3.purchases_review]);
</script>

<section id="review" class="space-y-2">
	<h2 class="font-semibold">{m.ca3_review()}</h2>
	<div class="overflow-hidden rounded-lg border">
		<Table.Root>
			<Table.Header>
				<Table.Row class="bg-muted/40">
					<Table.Head>{m.ca3_party()}</Table.Head>
					<Table.Head class="max-sm:hidden">{m.receipt_reference()}</Table.Head>
					<Table.Head>{m.ca3_issue()}</Table.Head>
					<Table.Head class="text-right">{m.settings_vat()}</Table.Head>
					<Table.Head class="w-20 text-right">{m.row_actions()}</Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each rows as row (row)}
					{const source = $derived('source' in row ? row.source : row)}
					{const sale = $derived('source' in row ? saleInput(ca3.current, row.source) : undefined)}
					{#await readSource(source)}
						<Table.Row><Table.Cell colspan={5}>{m.action_pending()}</Table.Cell></Table.Row>
					{:then record}
						<Table.Row>
							<Table.Cell class="h-11 wrap-anywhere whitespace-normal max-sm:px-2">
								<Source {source} calculation={ca3.current} review={record} /><span
									class="block text-muted-foreground sm:hidden"
								>
									{record.reference}
								</span>
							</Table.Cell>
							<Table.Cell class="wrap-anywhere whitespace-normal max-sm:hidden">
								{record.reference ?? '—'}
							</Table.Cell>
							<Table.Cell class="whitespace-normal max-sm:px-1">
								<div class="flex flex-wrap items-center gap-2">
									<Badge variant="warning" class="h-auto rounded-md text-xs whitespace-normal">
										{reason(row.issue)}
									</Badge>
								</div>
							</Table.Cell>
							<Table.Cell class="text-right tabular-nums max-sm:px-2">
								{record.vat == null ? '—' : money(record.vat)}
							</Table.Cell>
							<Table.Cell class="text-right">
								{#if sale && typeof row.issue === 'object' && 'facts' in row.issue}
									<SaleFacts
										source={sale.source}
										facts={sale.facts}
										editable
										reference={record.reference}
										vat={record.vat}
										issue={reason(row.issue)}
									/>
								{:else if sale?.source.invoice_id}
									<IconButton
										label={m.bank_invoice_open()}
										href={resolve('/invoices/[id]', { id: String(sale.source.invoice_id) })}
									>
										<PencilIcon />
									</IconButton>
								{:else if sale?.source.receipt_id}
									<IconButton
										label={m.ca3_complete()}
										href={resolve('/accounting/receipts/[id]', {
											id: String(sale.source.receipt_id)
										})}
									>
										<PencilIcon />
									</IconButton>
								{:else if 'purchase_id' in row}<IconButton
										label={m.purchase_correct()}
										href={resolve('/accounting/purchases/[id]', { id: String(row.purchase_id) })}
									>
										<PencilIcon />
									</IconButton>{/if}
							</Table.Cell>
						</Table.Row>
					{:catch e}<Table.Row>
							<Table.Cell colspan={5} class="whitespace-normal">
								<p role="alert">
									{sourceName(source)} · {reason(row.issue)} · {ApiError.message(e)}
								</p>
							</Table.Cell>
						</Table.Row>{/await}
				{/each}
			</Table.Body>
		</Table.Root>
	</div>
</section>
