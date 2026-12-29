<script lang="ts">
	import Banknote from '@lucide/svelte/icons/banknote';
	import Pencil from '@lucide/svelte/icons/pencil';
	import { onMount, untrack } from 'svelte';
	import { beforeNavigate } from '$app/navigation';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import { Autosave } from '#lib/autosave.svelte.js';
	import Section from '#lib/components/Section.svelte';
	import IconButton from '#lib/components/IconButton.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { bookDate, money } from '../../accounting/book.js';
	import type { RecordRow } from '../../accounting/receipts.js';
	import InvoiceFields from '../InvoiceFields.svelte';
	import InvoiceItems from '../InvoiceItems.svelte';
	import InvoicePayment from '../InvoicePayment.svelte';
	import { breakdown, checkedInvoice, status, settled, type Invoice } from '../invoices.js';
	import InvoiceOriginal from './InvoiceOriginal.svelte';

	let { initial }: { initial: Invoice } = $props();
	let row = $state.raw(untrack(() => initial));
	let issued = $state(untrack(() => structuredClone(initial.issued)));
	let gross = $state<string | undefined>(untrack(() => initial.issued.gross));
	let records = $state.raw<Invoice[]>([]);
	let error = $state('');
	let payment = $state<{ existing?: RecordRow }>();
	const label = $derived(status(row));
	const valid = $derived(checkedInvoice(issued, gross));
	const submitted = $derived(JSON.stringify(valid));
	const saved = $derived(JSON.stringify(checkedInvoice(row.issued, row.issued.gross)));

	const invoice_id = untrack(() => initial.id);
	const resource = '/api/invoices/' + invoice_id;
	export function title() {
		return row.issued.reference;
	}
	const payments = $derived(
		Promise.all(
			row.receipt_ids.map((receipt_id) =>
				ApiError.unwrap(api.GET('/api/receipts/{receipt_id}', { params: { path: { receipt_id } } }))
			)
		)
	);
	onMount(() => {
		ApiError.unwrap(api.GET('/api/invoices')).then(
			(rows) => (records = rows),
			(e: unknown) => (error = ApiError.message(e))
		);
	});
	async function persist(body: Invoice['issued'] | undefined = valid) {
		if (!body) return;
		const updated = await ApiError.unwrap(
			api.PUT('/api/invoices/{invoice_id}', { params: { path: { invoice_id } }, body })
		);
		row = updated;
	}
	export const autosave = new Autosave(persist);
	const busy = $derived(autosave.status === 'saving' || saved !== submitted);
	const baseline = untrack(() => JSON.stringify(checkedInvoice(row.issued, row.issued.gross)));
	let queued = baseline;
	function save(body: Invoice['issued']) {
		const next = JSON.stringify(body);
		if (next === queued) return;
		queued = next;
		void autosave.save(() => persist(body), resource);
	}
	$effect(() => {
		const body = valid;
		if (!body) return;
		const timer = setTimeout(() => save(body), 600);
		return () => clearTimeout(timer);
	});
	beforeNavigate(() => {
		if (valid) save(valid);
		else if (issued.net && issued.vat) {
			const values = $state.snapshot(issued);
			if (JSON.stringify(values) === JSON.stringify(row.issued)) return;
			void autosave.save(async () => {
				const result = await ApiError.unwrap(
					api.POST('/api/invoices/amounts', { body: breakdown(values) })
				);
				const body = checkedInvoice(values, result.gross);
				if (result.lines_agree && body) await persist(body);
			}, resource);
		}
	});
</script>

<div class="grid min-w-0 gap-6 p-4 text-sm md:p-6 md:pt-5 print:hidden">
	<div class="flex min-w-0 items-center gap-2">
		<h1 class="truncate text-xl font-semibold">{row.issued.reference}</h1>
		<Badge variant={label.variant} class="rounded-md px-2 py-0.5 text-xs font-normal">
			{label.label}
		</Badge>
	</div>
	<dl class="grid gap-4 sm:grid-cols-3">
		{#each [[m.receipt_gross(), row.issued.gross], [m.invoice_paid_total(), row.collected], [m.invoice_balance_label(), row.outstanding]] as [key, value] (key)}
			<div class="grid gap-2 rounded-lg border p-3.5">
				<dt class="text-xs text-muted-foreground">{key}</dt>
				<dd class="text-lg font-semibold tabular-nums">{money(value)}</dd>
			</div>
		{/each}
	</dl>
	{#if error}<p role="alert" class="text-destructive">{error}</p>{/if}
	<div class="grid min-w-0 items-stretch gap-6 lg:grid-cols-[minmax(0,1.1fr)_minmax(0,1fr)]">
		<Section title={m.section_information()} padded>
			<InvoiceFields bind:issued bind:gross invoices={records} />
		</Section>
		<div class="flex min-w-0 flex-col gap-4">
			<InvoiceOriginal
				invoice={row}
				onsaved={(id: number) => (row = { ...row, original_ids: [id, ...row.original_ids] })}
			/>
			<Section title={m.invoice_payments()} class="flex-1">
				{#snippet actions()}
					{#if !settled(row)}
						<Button variant="outline" disabled={busy} onclick={() => (payment = {})}>
							<Banknote />{m.invoice_payment_action()}
						</Button>
					{/if}
				{/snippet}
				<Table.Root>
					<Table.Header>
						<Table.Row class="bg-muted/50">
							<Table.Head>{m.invoice_date()}</Table.Head><Table.Head>
								{m.invoice_method()}
							</Table.Head><Table.Head class="text-right">
								{m.receipt_gross()}
							</Table.Head><Table.Head class="text-right">{m.row_actions()}</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#await payments then entries}
							{#each entries as entry (entry.id)}
								<Table.Row>
									<Table.Cell>{bookDate(entry.collection_date)}</Table.Cell>
									<Table.Cell class="wrap-anywhere whitespace-normal">
										{entry.payment_method}
									</Table.Cell>
									<Table.Cell class="text-right font-medium tabular-nums">
										{money(entry.gross)}
									</Table.Cell>
									<Table.Cell class="text-right">
										<IconButton
											label={m.invoice_edit_action({ date: bookDate(entry.collection_date) })}
											disabled={busy}
											onclick={() => (payment = { existing: entry })}
										>
											<Pencil />
										</IconButton>
									</Table.Cell>
								</Table.Row>
							{/each}
						{:catch e}
							<Table.Row>
								<Table.Cell colspan={4}><p role="alert">{ApiError.message(e)}</p></Table.Cell>
							</Table.Row>
						{/await}
					</Table.Body>
				</Table.Root>
				{#if !row.receipt_ids.length}<p
						class="grid min-h-20 flex-1 place-content-center border-t p-4 text-sm text-muted-foreground"
					>
						{m.invoice_unpaid()}
					</p>{/if}
				{#each row.credit_notes as note (note.reference)}
					<p class="border-t p-3 wrap-anywhere">
						{m.invoice_credit()}
						{note.reference} · {bookDate(note.issue_date)} · {money(note.gross)}
					</p>
				{/each}
			</Section>
		</div>
	</div>
	<InvoiceItems bind:lines={issued.lines} />
</div>
{#if payment}<InvoicePayment
		invoice={row}
		existing={payment.existing}
		onsaved={(update: Invoice) => {
			row = update;
			payment = undefined;
		}}
		onclose={() => (payment = undefined)}
	/>{/if}
