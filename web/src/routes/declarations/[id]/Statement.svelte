<script lang="ts">
	import InfoIcon from '@lucide/svelte/icons/info';
	import PaperclipIcon from '@lucide/svelte/icons/paperclip';
	import { ApiError } from '#lib/api/errors.js';
	import IconButton from '#lib/components/IconButton.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import { getFile } from '#lib/files.js';
	import { m } from '#lib/paraglide/messages.js';
	import { bookDate, money } from '../../accounting/book.js';
	import { shown, type Declaration } from '../declarations.js';
	import { charges, type Lines } from './urssaf.js';
	import type { Calculation } from './ca3.js';
	import Confirmation from './Confirmation.svelte';
	import Proofs from './Proofs.svelte';

	let {
		row,
		lines,
		calculation,
		refund
	}: { row: Declaration; lines: Lines; calculation?: Calculation; refund?: string | null } =
		$props();
	const urssaf = $derived(row.authority === 'urssaf');
	const filing = $derived(row.status === 'preparing');
	const refunded = $derived(row.figures?.find((item) => item.field === '26')?.amount);
	const proof = $derived(row.filing_receipt_ids[0]);
	const reported = $derived(row.urssaf_charges ?? []);
	const company = $derived(reported.find((entry) => !entry.activity));
	let breakdown = $state(false);
	let confirming = $state(false);
</script>

<div class="grid min-w-0 gap-4 xl:grid-cols-[minmax(0,1fr)_22rem]">
	<dl
		class="grid min-w-0 grid-cols-2 gap-y-3 rounded-xl border bg-muted/25 py-3.5 tabular-nums sm:grid-cols-4 sm:divide-x [&_dd]:mt-2 [&_dd]:text-lg [&_dd]:font-semibold [&_dd]:wrap-anywhere [&_div]:min-w-0 [&_div]:px-4 [&_dt]:text-xs [&_dt]:text-muted-foreground"
	>
		<div>
			<dt>{m.declaration_filing_date()}</dt>
			<dd class={{ 'text-muted-foreground': !row.filing_date }}>{shown(row, 'filing_date')}</dd>
		</div>
		<div>
			<dt class="flex items-center gap-1">
				{row.amount?.startsWith('-') ? m.ca3_amount() : m.declaration_due()}
				{#if urssaf && row.filing_date}
					<IconButton
						class="-my-1 size-6"
						label={m.declaration_charges()}
						onclick={() => (breakdown = true)}
					>
						<InfoIcon />
					</IconButton>
				{/if}
			</dt>
			<dd class={{ 'text-muted-foreground': row.amount == null }}>{shown(row, 'amount')}</dd>
		</div>
		<div>
			<dt>
				{row.credit_date
					? m.ca3_received()
					: urssaf
						? m.declaration_received()
						: m.declaration_payment_date()}
			</dt>
			<dd class={{ 'text-muted-foreground': !row.credit_date && !row.payment_date }}>
				{row.credit_date ? bookDate(row.credit_date) : shown(row, 'payment_date')}
			</dd>
		</div>
		<div>
			<dt>
				{row.credit_date
					? m.ca3_refund()
					: urssaf
						? m.declaration_paid_amount()
						: m.declaration_payment_amount()}
			</dt>
			<dd class={{ 'text-muted-foreground': !row.credit_date && !row.payment_date }}>
				{row.payment_date
					? shown(row, 'amount')
					: row.credit_date && refunded
						? money(refunded)
						: '—'}
			</dd>
		</div>
	</dl>
	<div
		class="flex min-w-0 flex-wrap items-center justify-between gap-2 rounded-xl border px-4 py-3.5"
	>
		<div class="min-w-0 flex-1">
			<p class="text-xs text-muted-foreground">{m.declaration_filing_proof()}</p>
			{#if proof}
				{#await getFile(proof) then file}<p class="mt-2 truncate font-medium" title={file.name}>
						{file.name}
					</p>
				{:catch error}<p role="alert">{ApiError.message(error)}</p>{/await}
			{:else}<p class="mt-2 text-lg font-semibold text-muted-foreground">—</p>{/if}
		</div>
		{#if proof || !filing || row.payment_proof_ids.length}<Proofs {row} />{/if}
		{#if filing || row.status === 'payment_due' || refund}
			<Button variant="outline" onclick={() => (confirming = true)} class="max-w-full">
				{#if filing && !proof}<PaperclipIcon />{m.declaration_join()}
				{:else if filing}{m.declaration_file()}
				{:else if refund}{m.ca3_receive()}
				{:else}{m.declaration_pay()}{/if}
			</Button>
		{/if}
	</div>
</div>

{#if confirming}
	<Confirmation {row} {lines} {calculation} {refund} onclose={() => (confirming = false)} />
{/if}

{#if breakdown}
	<Dialog.Root bind:open={breakdown}>
		<Dialog.Content class="sm:max-w-2xl">
			<Dialog.Header><Dialog.Title>{m.declaration_charges()}</Dialog.Title></Dialog.Header>
			<Dialog.Body class="divide-y">
				{#each [company, ...reported.filter((entry) => entry.activity)] as entry (entry?.activity)}
					<div class="grid gap-2 py-4 sm:grid-cols-3">
						<h3 class="col-span-full font-semibold wrap-anywhere">
							{entry?.activity ?? m.urssaf_company()}
						</h3>
						{#each charges as charge (charge.field)}
							{const amount = $derived(entry?.[charge.field])}
							<dl>
								<dt class="text-muted-foreground">{charge.label()}</dt>
								<dd class="tabular-nums">
									{amount == null ? m.declaration_missing() : money(amount)}
								</dd>
							</dl>
						{/each}
					</div>
				{/each}
			</Dialog.Body>
		</Dialog.Content>
	</Dialog.Root>
{/if}
