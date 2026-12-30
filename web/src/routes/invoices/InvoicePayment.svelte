<script lang="ts">
	import More from '@lucide/svelte/icons/ellipsis';
	import * as Menu from '#lib/components/ui/dropdown-menu/index.js';
	import InvoiceAmounts from './InvoiceAmounts.svelte';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import { onMount, untrack } from 'svelte';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import InvoiceTerm from './InvoiceTerm.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { money, bookDate } from '../accounting/book.js';
	import type { RecordRow } from '../accounting/receipts.js';
	import { today, type Invoice } from './invoices.js';

	let {
		invoice,
		existing,
		onsaved,
		onclose
	}: {
		invoice: Invoice;
		existing?: RecordRow;
		onsaved: (row: Invoice) => void;
		onclose: () => void;
	} = $props();
	let pending = $state(false);
	let removing = $state(false);
	let error = $state('');
	let collection_date = $state(untrack(() => existing?.collection_date ?? today()));
	let payment_method = $state(untrack(() => existing?.payment_method ?? ''));
	const storageKey = $derived('acebau.pendingPayment.' + invoice.id);
	let retry = $state<string | null>(null);
	onMount(() => {
		if (!existing) void available();
		try {
			retry = sessionStorage.getItem(storageKey);
		} catch {
			/* Optional retry across reloads. */
		}
	});
	function remember(key: string | null) {
		retry = key;
		try {
			if (key) sessionStorage.setItem(storageKey, key);
			else sessionStorage.removeItem(storageKey);
		} catch {
			/* The current form still holds the key. */
		}
	}
	let partial = $state(false);
	let amounts = $state({ net: '', vat: '', lines: [] });
	let gross = $state<string>();
	let linking = $state(false);
	let dirty = $state(false);
	let discard = $state(false);
	let candidates = $state<RecordRow[]>();
	async function available() {
		try {
			candidates = await ApiError.unwrap(
				api.GET('/api/invoices/{invoice_id}/receipts/eligible', {
					params: { path: { invoice_id: invoice.id } }
				})
			);
		} catch (e) {
			error = ApiError.message(e);
		}
	}
	async function link(receipt_id: number) {
		pending = true;
		error = '';
		try {
			onsaved(
				await ApiError.unwrap(
					api.POST('/api/invoices/{invoice_id}/payments', {
						params: { path: { invoice_id: invoice.id } },
						body: { existing: { receipt_id } }
					})
				)
			);
		} catch (e) {
			error = ApiError.message(e);
		} finally {
			pending = false;
		}
	}
	function newPayment(key: string) {
		if (!partial)
			return { balance: { key, collection_date, payment_method, gross: invoice.outstanding } };
		if (!gross) return;
		const { activity, customer } = invoice.issued;
		return {
			new: {
				key,
				receipt: {
					collection_date,
					payment_method,
					origin: invoice.issued.sales_channel ?? invoice.issued.source,
					customer,
					activity,
					nature: activity,
					net: amounts.net.trim().replace(',', '.'),
					vat: amounts.vat.trim().replace(',', '.'),
					gross
				}
			}
		};
	}
	async function pay(event: SubmitEvent) {
		event.preventDefault();
		if (linking || pending || !collection_date || !payment_method) return;
		pending = true;
		error = '';
		const invoice_id = invoice.id;
		const previous = retry;
		try {
			if (existing) {
				const { id: receipt_id, ...old } = existing;
				if (removing) {
					onsaved(
						await ApiError.unwrap(
							api.DELETE('/api/invoices/{invoice_id}/payments/{receipt_id}', {
								params: { path: { invoice_id, receipt_id } }
							})
						)
					);
					return;
				}
				await ApiError.unwrap(
					api.POST('/api/receipts/{receipt_id}/corrections', {
						params: { path: { receipt_id } },
						body: {
							receipt: { ...old, collection_date, payment_method },
							reason: m.invoice_edit_payment()
						}
					})
				);
				onsaved(
					await ApiError.unwrap(
						api.GET('/api/invoices/{invoice_id}', { params: { path: { invoice_id } } })
					)
				);
			} else {
				const key = previous ?? crypto.randomUUID();
				const body = newPayment(key);
				if (!body) return;
				remember(key);
				const updated = await ApiError.unwrap(
					api.POST('/api/invoices/{invoice_id}/payments', {
						params: { path: { invoice_id } },
						body
					})
				);
				remember(null);
				onsaved(updated);
			}
		} catch (e) {
			if (!previous && e instanceof ApiError && e.code === 'invalid_input') remember(null);
			error = ApiError.message(e);
		} finally {
			pending = false;
		}
	}
</script>

<Dialog.Root
	open
	onOpenChange={(open) => {
		if (!open && !pending) onclose();
	}}
>
	<Dialog.Content
		class="sm:max-w-lg"
		showCloseButton={!pending && !existing}
		escapeKeydownBehavior={pending ? 'ignore' : 'close'}
		interactOutsideBehavior={pending ? 'ignore' : 'close'}
		aria-describedby={undefined}
	>
		<Dialog.Header>
			<Dialog.Title>
				{removing
					? m.invoice_cancel_payment()
					: existing
						? m.invoice_edit_payment()
						: m.invoice_payment_title()}
			</Dialog.Title>
		</Dialog.Header>
		<Dialog.Body>
			<form
				id="invoice-payment"
				class="grid min-w-0 gap-4"
				onsubmit={pay}
				oninput={() => (dirty = true)}
			>
				<div class="flex items-center justify-between gap-3 rounded-lg border p-4">
					<div class="grid min-w-0 gap-1 wrap-anywhere">
						<strong>{invoice.issued.customer}</strong><span class="text-muted-foreground">
							{invoice.issued.reference}
						</span>
					</div>
					<strong class="text-xl tabular-nums">
						{money(existing?.gross ?? invoice.outstanding)}
					</strong>
				</div>
				{#if removing}
					<p>{m.invoice_cancel_payment_message({ reference: invoice.issued.reference })}</p>
				{:else if linking && candidates}
					{#if dirty && candidates.length}
						<Field.Field orientation="horizontal">
							<Checkbox id="discard-payment" bind:checked={discard} /><Field.Label
								for="discard-payment"
							>
								{m.invoice_discard_draft()}
							</Field.Label>
						</Field.Field>
					{/if}
					{#each candidates as item (item.id)}
						<div class="flex items-center justify-between gap-3 rounded-lg border p-3">
							<div class="wrap-anywhere">
								<p class="font-medium tabular-nums">
									{bookDate(item.collection_date)} · {money(item.gross)}
								</p>
								<p class="text-muted-foreground">
									#{item.id} · {item.payment_method} · {item.origin} · {item.nature}{item.reference
										? ' · ' + item.reference
										: ''}
								</p>
							</div>
							<Button
								type="button"
								size="sm"
								disabled={pending || (dirty && !discard)}
								aria-label={m.invoice_link() + ' ' + item.payment_method + ' #' + item.id}
								onclick={() => link(item.id)}
							>
								{m.invoice_link()}
							</Button>
						</div>
					{/each}
				{:else}
					<div class="grid items-start gap-4 sm:grid-cols-2">
						<Field.Field>
							<Field.Label for="collect-date">{m.receipt_collection()}</Field.Label>
							<Input type="date" id="collect-date" required bind:value={collection_date} />
						</Field.Field>
						<InvoiceTerm kind="payment_method" bind:value={payment_method} />
					</div>
					{#if !existing}
						<div>
							<Field.Field orientation="horizontal">
								<Checkbox
									id="partial-payment"
									bind:checked={partial}
									disabled={pending}
									aria-controls="partial-amounts"
								/>
								<Field.Label for="partial-payment">{m.invoice_partial_action()}</Field.Label>
							</Field.Field>
							<div
								id="partial-amounts"
								inert={!partial}
								class={[
									'grid transition-[grid-template-rows,opacity,visibility] duration-200 ease-out motion-reduce:transition-none',
									partial ? 'grid-rows-[1fr] opacity-100' : 'invisible grid-rows-[0fr] opacity-0'
								]}
							>
								<div class="min-h-0 overflow-clip [overflow-clip-margin:4px]">
									<fieldset disabled={!partial} class="min-w-0 pt-3">
										<InvoiceAmounts bind:issued={amounts} bind:gross />
									</fieldset>
								</div>
							</div>
						</div>
						{#if candidates?.length && !retry}
							<Button
								type="button"
								class="h-auto justify-self-start p-0"
								variant="link"
								disabled={pending}
								onclick={() => {
									linking = true;
									discard = false;
									error = '';
								}}
							>
								{m.invoice_existing()}
							</Button>
						{/if}
					{/if}
				{/if}
				{#if retry && !pending}<p role="status">{m.invoice_pending()}</p>
					<Button
						type="button"
						variant="outline"
						onclick={() => {
							remember(null);
							location.reload();
						}}
					>
						{m.invoice_confirmed()}
					</Button>{/if}
				{#if error}<p role="alert" class="text-destructive">{error}</p>{/if}
			</form>
		</Dialog.Body>
		<Dialog.Footer>
			{#if existing && !removing}
				<Menu.Root>
					<Menu.Trigger>
						{#snippet child({ props })}<Button
								{...props}
								class="mr-auto"
								variant="outline"
								size="icon"
								aria-label={m.invoice_actions()}
								disabled={pending}
							>
								<More />
							</Button>{/snippet}
					</Menu.Trigger>
					<Menu.Content align="start">
						<Menu.Item variant="destructive" onSelect={() => (removing = true)}>
							{m.invoice_cancel_payment()}
						</Menu.Item>
					</Menu.Content>
				</Menu.Root>
			{/if}
			<Button
				variant="outline"
				disabled={pending}
				onclick={() => {
					if (linking) {
						linking = false;
						candidates = undefined;
						void available();
						error = '';
					} else if (removing) removing = false;
					else onclose();
				}}
			>
				{existing && !removing ? m.close() : m.cancel()}
			</Button>
			{#if !linking}<Button
					type="submit"
					form="invoice-payment"
					disabled={pending || !payment_method || !collection_date || (partial && !gross)}
					variant={removing ? 'destructive' : 'default'}
				>
					{removing ? m.invoice_cancel_payment() : existing ? m.save() : m.invoice_payment_action()}
				</Button>{/if}
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
