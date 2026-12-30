<script lang="ts">
	import FileTextIcon from '@lucide/svelte/icons/file-text';
	import { resolve } from '$app/paths';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { bookDate } from '../accounting/book.js';
	import Original from '../accounting/Original.svelte';
	import {
		account,
		amount,
		statuses,
		canPurchase,
		type Classify,
		type Transaction
	} from './bank.js';
	let {
		row,
		create,
		save,
		saving
	}: { row: Transaction; create: (row: Transaction) => void; save: Classify; saving: boolean } =
		$props();
	const match = $derived(row.match);
</script>

{#snippet original(id: number, title: string)}
	<Dialog.Root>
		<Dialog.Trigger>
			{#snippet child({ props })}<Button {...props} variant="outline">
					<FileTextIcon />{title}
				</Button>{/snippet}
		</Dialog.Trigger>
		<Dialog.Content class="sm:max-w-4xl">
			<Dialog.Title>{title}</Dialog.Title>
			<Original {id} {title} controls />
		</Dialog.Content>
	</Dialog.Root>
{/snippet}

<Dialog.Content
	class="wrap-anywhere"
	onCloseAutoFocus={(event: Event) => {
		event.preventDefault();
		document.getElementById(`transaction-${row.id}`)?.focus();
	}}
>
	<Dialog.Title>{m.bank_transaction()}</Dialog.Title>
	<Dialog.Description class="flex flex-wrap justify-between gap-2 font-semibold text-foreground">
		<span>{row.description}</span><span class="tabular-nums">{amount(row)}</span>
	</Dialog.Description>
	<dl
		class="grid grid-cols-[auto_1fr] items-center gap-3 text-right [&_dt]:text-left [&_dt]:text-muted-foreground"
	>
		<dt>{m.bank_date()}</dt>
		<dd>{bookDate(row.booked_on)}</dd>
		<dt>{m.bank_account()}</dt>
		<dd>{account(row)}</dd>
		<dt>{m.bank_source()}</dt>
		<dd>{@render original(row.file_id, m.bank_statement())}</dd>
		<dt>{m.bank_status()}</dt>
		<dd>{statuses[match.status].label()}</dd>
		{#if match.label}<dt>{row.suggestion ? m.bank_proposal() : m.bank_match()}</dt>
			<dd>
				{match.label}{#if row.suggestion}<p class="text-xs text-muted-foreground">
						{row.suggestion.reason}
					</p>{/if}
			</dd>{/if}
	</dl>
	{#if match.status === 'ignored'}
		<p>{m.bank_ignored_hint()}</p>
	{:else if match.invoice}
		<Button variant="outline" href={resolve('/invoices/[id]', { id: String(match.invoice.id) })}>
			<FileTextIcon />{m.bank_invoice_open()}
		</Button>
	{:else if match.receipt}
		<Button
			variant="outline"
			href={resolve('/accounting/receipts/[id]', { id: String(match.receipt) })}
		>
			<FileTextIcon />{m.bank_receipt_open()}
		</Button>
	{:else if match.purchase}
		{#if match.purchase.evidence_ids.length}
			{@render original(match.purchase.evidence_ids[0], m.bank_proof_open())}
		{:else}
			<Button
				variant="outline"
				href={resolve('/accounting/purchases/[id]', { id: String(match.purchase.id) })}
			>
				{m.bank_purchase_open()}
			</Button>
		{/if}
	{:else if match.declaration}
		<Button
			variant="outline"
			href={resolve('/declarations/[id]', { id: String(match.declaration.id) })}
		>
			<FileTextIcon />{m.bank_declaration_open()}
		</Button>
	{/if}

	{#if match.status !== 'classified'}
		<Dialog.Footer>
			{#if match.status === 'ignored'}
				<Button disabled={saving} variant="outline" onclick={() => save(row, 'unclassified')}>
					{m.bank_restore()}
				</Button>
			{:else}
				{#if !row.payout_id}
					<Button
						disabled={saving}
						variant="outline"
						onclick={() => save(row, { category: 'ignored' })}
					>
						{m.bank_ignore()}
					</Button>
				{/if}
				{#if row.suggestion}
					{const suggestion = $derived(row.suggestion)}
					<Button disabled={saving} variant="outline" onclick={() => save(row, suggestion.link)}>
						{m.bank_confirm()}
					</Button>
				{:else if canPurchase(row)}
					<Button disabled={saving} variant="outline" onclick={() => create(row)}>
						{m.bank_purchase_create()}
					</Button>
				{/if}
			{/if}
		</Dialog.Footer>
	{/if}
</Dialog.Content>
