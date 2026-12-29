<script lang="ts">
	import More from '@lucide/svelte/icons/ellipsis';
	import * as Menu from '#lib/components/ui/dropdown-menu/index.js';
	import * as InputGroup from '#lib/components/ui/input-group/index.js';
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
	import { today, channel, type Invoice } from './invoices.js';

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
	let net = $state('');
	let vat = $state('');
	let dirty = $state(false);
	let discard = $state(false);
	let candidates = $state<RecordRow[]>();
	async function available() {
		pending = true;
		error = '';
		discard = false;
		try {
			candidates = await ApiError.unwrap(
				api.GET('/api/invoices/{invoice_id}/receipts/eligible', {
					params: { path: { invoice_id: invoice.id } }
				})
			);
		} catch (e) {
			error = ApiError.message(e);
		} finally {
			pending = false;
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
	async function newPayment(key: string) {
		if (!partial)
			return { balance: { key, collection_date, payment_method, gross: invoice.outstanding } };
		const body = { net: net.replace(',', '.'), vat: vat.replace(',', '.'), lines: [] };
		const { gross } = await ApiError.unwrap(api.POST('/api/invoices/amounts', { body }));
		const { activity, customer } = invoice.issued;
		return {
			new: {
				key,
				receipt: {
					collection_date,
					payment_method,
					origin: channel(invoice.issued),
					customer,
					activity,
					nature: activity,
					vat_date: collection_date,
					net: body.net,
					vat: body.vat,
					gross
				}
			}
		};
	}
	async function pay(event: SubmitEvent) {
		event.preventDefault();
		if (candidates || pending || !collection_date || !payment_method) return;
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
				const vat_date = old.vat_date === old.collection_date ? collection_date : old.vat_date;
				await ApiError.unwrap(
					api.POST('/api/receipts/{receipt_id}/corrections', {
						params: { path: { receipt_id } },
						body: {
							receipt: { ...old, collection_date, payment_method, vat_date },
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
				const body = await newPayment(key);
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
		showCloseButton={!pending}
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
				{:else if candidates}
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
					{:else}<p>{m.invoice_no_receipts()}</p>{/each}
				{:else}
					<div class="grid items-start gap-4 sm:grid-cols-2">
						<Field.Field>
							<Field.Label for="collect-date">{m.receipt_collection()}</Field.Label>
							<Input type="date" id="collect-date" required bind:value={collection_date} />
						</Field.Field>
						<InvoiceTerm kind="payment_method" bind:value={payment_method} />
						{#if partial}
							{#each ['net', 'vat'] as const as key (key)}
								<Field.Field>
									<Field.Label for={'partial-' + key} required>
										{key === 'net' ? m.receipt_net() : m.settings_vat()}
									</Field.Label>
									<InputGroup.Root>
										<InputGroup.Input
											id={'partial-' + key}
											inputmode="decimal"
											required
											bind:value={
												() => (key === 'net' ? net : vat),
												(v) => {
													if (key === 'net') net = v;
													else vat = v;
												}
											}
										/>
										<InputGroup.Addon align="inline-end" class="border-l pl-2">€</InputGroup.Addon>
									</InputGroup.Root>
								</Field.Field>
							{/each}
						{/if}
					</div>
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
			{#if !existing && !candidates}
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
						<Menu.CheckboxItem bind:checked={partial} closeOnSelect>
							{m.invoice_partial_action()}
						</Menu.CheckboxItem>
						<Menu.Item disabled={!!retry} onSelect={available}>{m.invoice_existing()}</Menu.Item>
					</Menu.Content>
				</Menu.Root>
			{/if}
			{#if existing && !removing}<Button
					class="mr-auto text-destructive"
					variant="ghost"
					disabled={pending}
					onclick={() => (removing = true)}
				>
					{m.invoice_cancel_payment()}
				</Button>{/if}
			<Button
				variant="outline"
				disabled={pending}
				onclick={() => {
					if (candidates) {
						candidates = undefined;
						error = '';
					} else if (removing) removing = false;
					else onclose();
				}}
			>
				{m.cancel()}
			</Button>
			{#if !candidates}<Button
					type="submit"
					form="invoice-payment"
					disabled={pending || !payment_method || !collection_date}
					variant={removing ? 'destructive' : 'default'}
				>
					{removing ? m.invoice_cancel_payment() : existing ? m.save() : m.invoice_payment_action()}
				</Button>{/if}
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
