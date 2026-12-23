<script lang="ts">
	import { afterNavigate, snapshot } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import { Autosave } from '#lib/autosave.svelte.js';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { bookDate, money } from '../../accounting/book.js';
	import InvoiceLines from '../../accounting/InvoiceLines.svelte';
	import type { Receipt } from '../../accounting/receipts.js';
	import ReceiptFields from '../../accounting/ReceiptFields.svelte';
	import { headings, shown, status, settled, type Invoice } from '../invoices.js';
	import InvoiceOriginal from './InvoiceOriginal.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
	let row = $derived(data.detail);
	const title = $derived(row?.issued.reference ?? m.invoices());
	let fromList = $state(false);
	snapshot({ capture: () => fromList, restore: (value: boolean) => (fromList = value) });
	afterNavigate(({ from, type }) => {
		choices = undefined;
		editing = false;
		if (type !== 'enter' && type !== 'popstate') fromList = from?.route.id === '/invoices';
	});
	function back(event: MouseEvent) {
		if (fromList && !event.metaKey && !event.ctrlKey && !event.altKey && !event.shiftKey) {
			event.preventDefault();
			history.back();
		}
	}
	async function available({ issued }: Invoice) {
		const [book, invoices] = await Promise.all([
			ApiError.unwrap(
				api.GET('/api/receipts', {
					params: { query: { search: issued.customer, activity: issued.activity } }
				})
			),
			ApiError.unwrap(api.GET('/api/invoices'))
		]);
		const allocated = new Set(invoices.flatMap((invoice) => invoice.receipt_ids));
		return book.page.records.filter(
			(entry) =>
				!allocated.has(entry.id) &&
				entry.customer === issued.customer &&
				(!entry.reference || entry.reference === issued.reference) &&
				(!entry.issue_date || entry.issue_date === issued.issue_date)
		);
	}
	let editing = $state(false);
	let discard = $state(false);
	let choices = $state<ReturnType<typeof available>>();
	function link(invoice: Invoice, receipt_id: number) {
		void autosave.save(async () => {
			row = await ApiError.unwrap(
				api.POST('/api/invoices/{invoice_id}/payments', {
					params: { path: { invoice_id: invoice.id } },
					body: { existing: { receipt_id } }
				})
			);
			choices = undefined;
			editing = false;
		});
	}
	async function historyOf(invoice?: Invoice) {
		if (!invoice?.receipt_ids.length) return [];
		const book = await ApiError.unwrap(
			api.GET('/api/receipts', { params: { query: { search: invoice.issued.customer } } })
		);
		return book.page.records.filter((entry) => invoice.receipt_ids.includes(entry.id));
	}
	const payments = $derived(historyOf(row));
	let form = $state<{ receipt: () => Receipt }>();
	const storageKey = $derived('acebau.pendingPayment.' + row?.id);
	let pending = $derived.by(() => {
		try {
			return sessionStorage.getItem(storageKey);
		} catch {
			return null;
		}
	});
	function remember(key: string | null) {
		pending = key;
		try {
			if (key) sessionStorage.setItem(storageKey, key);
			else sessionStorage.removeItem(storageKey);
		} catch {
			// The same form can still retry when browser storage is disabled.
		}
	}

	const autosave = new Autosave(async () => {
		if (!row || !form) return;
		choices = undefined;
		const retry = pending;
		const key = retry ?? crypto.randomUUID();
		remember(key);
		try {
			row = await ApiError.unwrap(
				api.POST('/api/invoices/{invoice_id}/payments', {
					params: { path: { invoice_id: row.id } },
					body: { new: { key, receipt: form.receipt() } }
				})
			);
			editing = false;
			remember(null);
		} catch (e) {
			if (!retry && e instanceof ApiError && e.code === 'invalid_input') remember(null);
			throw e;
		}
	});
	function pay(event: SubmitEvent) {
		event.preventDefault();
		if (autosave.status !== 'saving') void autosave.save();
	}
</script>

<svelte:head><title>{title} · {m.app_name()}</title></svelte:head>
<PageHeader {autosave}>
	<Breadcrumb.Root>
		<Breadcrumb.List class="flex-nowrap">
			<Breadcrumb.Item>
				<Breadcrumb.Link href={resolve('/invoices')} onclick={back}>{m.invoices()}</Breadcrumb.Link>
			</Breadcrumb.Item>
			{#if row}<Breadcrumb.Separator /><Breadcrumb.Item class="min-w-0">
					<Breadcrumb.Page class="truncate"><h1>{title}</h1></Breadcrumb.Page>
				</Breadcrumb.Item>{/if}
		</Breadcrumb.List>
	</Breadcrumb.Root>
</PageHeader>
{#if row}
	{@const invoice = row}
	{@const issued = row.issued}
	{@const state = status(row)}
	<div
		class="grid min-w-0 items-start gap-6 p-4 text-sm md:p-6 lg:grid-cols-[minmax(0,2fr)_minmax(0,3fr)] print:block print:p-0"
	>
		<div class="min-w-0 space-y-5 print:hidden">
			<div class="flex flex-wrap items-center justify-between gap-2">
				<h2 class="text-xl font-semibold wrap-anywhere">{issued.customer}</h2>
				<Badge variant={state.variant}>{state.label}</Badge>
			</div>
			<dl class="grid grid-cols-2 gap-3 rounded-lg border p-4 tabular-nums">
				{#each ['source', 'activity', 'issue_date', 'due_date', 'gross', 'outstanding'] as const as key (key)}
					<div>
						<dt class="text-muted-foreground">{headings[key]()}</dt>
						<dd class="font-medium wrap-anywhere">{shown(row, key)}</dd>
					</div>
				{/each}
			</dl>
			<details>
				<summary class="cursor-pointer font-medium">
					{m.receipt_lines()} · {m.receipt_net()}
					{money(issued.net)} · {m.settings_vat()}
					{money(issued.vat)}
				</summary>
				<InvoiceLines lines={issued.lines} />
			</details>
			{#each row.credit_notes as note (note.reference)}
				<p class="wrap-anywhere">
					{m.invoice_credit()}
					{note.reference} · {bookDate(note.issue_date)} · {money(note.gross)}
				</p>
			{/each}
			<section class="space-y-2 border-t pt-4">
				<h2 class="font-semibold">{m.invoice_payments()}</h2>
				{#await payments}
					<p>{m.action_pending()}</p>
				{:then records}
					{#each records as entry (entry.id)}
						<p class="flex justify-between gap-3 tabular-nums">
							<span class="wrap-anywhere">
								{bookDate(entry.collection_date)} · {entry.payment_method}
							</span><strong>{money(entry.gross)}</strong>
						</p>
					{:else}<p class="text-muted-foreground">{m.receipt_empty()}</p>
					{/each}
				{:catch e}<p role="alert">{ApiError.message(e)}</p>{/await}
				{#if !settled(row) && !pending}
					<Button
						variant="outline"
						size="sm"
						aria-expanded={!!choices}
						disabled={autosave.status === 'saving'}
						onclick={() => {
							discard = false;
							choices = choices ? undefined : available(invoice);
						}}
					>
						{m.invoice_existing()}
					</Button>
					{#if choices}
						{#await choices}
							<p>{m.action_pending()}</p>
						{:then entries}
							{#if editing && entries.length}
								<Field.Field orientation="horizontal">
									<Checkbox id="discard-payment" bind:checked={discard} />
									<Field.Label for="discard-payment">{m.invoice_discard_draft()}</Field.Label>
								</Field.Field>
							{/if}
							{#each entries as entry (entry.id)}
								<div class="flex items-center justify-between gap-3 rounded-lg border p-3">
									<div class="wrap-anywhere">
										<p class="font-medium tabular-nums">
											{bookDate(entry.collection_date)} · {money(entry.gross)}
										</p>
										<p class="text-muted-foreground">
											#{entry.id} · {entry.payment_method} · {entry.origin} · {entry.nature}{entry.reference
												? ' · ' + entry.reference
												: ''}
										</p>
									</div>
									<Button
										size="sm"
										disabled={autosave.status === 'saving' || (editing && !discard)}
										aria-label={m.invoice_link() + ' ' + entry.payment_method + ' #' + entry.id}
										onclick={() => link(invoice, entry.id)}
									>
										{m.invoice_link()}
									</Button>
								</div>
							{:else}<p class="text-muted-foreground">{m.invoice_no_receipts()}</p>
							{/each}
						{:catch e}<p role="alert">{ApiError.message(e)}</p>{/await}
					{/if}
				{/if}
			</section>
			{#if !settled(row)}
				{#key row.receipt_ids}
					<form
						class="grid gap-4 border-t pt-4"
						onsubmit={pay}
						oninput={() => {
							editing = true;
							discard = false;
						}}
					>
						<h2 class="font-semibold">{m.invoice_payment()}</h2>
						{#if pending && autosave.status !== 'saving'}
							<div class="space-y-2 rounded-lg border p-3">
								<p>{m.invoice_pending()}</p>
								<Button
									type="button"
									size="sm"
									variant="outline"
									onclick={() => {
										remember(null);
										location.reload();
									}}
								>
									{m.invoice_confirmed()}
								</Button>
							</div>
						{/if}
						<fieldset disabled={autosave.status === 'saving'}>
							<ReceiptFields bind:this={form} invoice={row} />
						</fieldset>
						<Button class="justify-self-end" type="submit" disabled={autosave.status === 'saving'}>
							{m.invoice_collect()}
						</Button>
					</form>
				{/key}
			{/if}
		</div>
		{#key row.id}<InvoiceOriginal invoice={row} />{/key}
	</div>
{:else}
	<p role="alert" class="p-4">{ApiError.message(data.error)}</p>
{/if}

<style>
	@media print {
		:global([data-slot='sidebar']) {
			display: none;
		}
	}
</style>
