<script lang="ts">
	import { tick, untrack } from 'svelte';
	import Big from 'big.js';
	import { exactly } from '#lib/format.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import Attach from '@lucide/svelte/icons/paperclip';
	import InvoiceFields from './InvoiceFields.svelte';
	import InvoiceItems from './InvoiceItems.svelte';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { encodeOriginal } from '#lib/files.js';
	import { m } from '#lib/paraglide/messages.js';
	import { fields } from '../accounting/receipts.js';
	import { checkedInvoice, today, type Invoice, type InvoiceReview } from './invoices.js';

	let {
		invoices,
		onclose,
		review,
		onskip,
		onimport,
		saving = $bindable()
	}: {
		invoices: Invoice[];
		onclose: () => void;
		review?: InvoiceReview;
		onskip?: () => void;
		onimport: (invoice: Invoice) => void;
		saving: boolean;
	} = $props();

	const percent = $derived(
		new Intl.NumberFormat(getLocale(), { style: 'percent', maximumFractionDigits: 4 })
	);
	const parsed = untrack(() => (review?.preview.status === 'parsed' ? review.preview : undefined));
	const printed = parsed?.invoice;
	const breakdown = printed?.breakdown;
	const shipping =
		breakdown && 'shipping_net' in breakdown
			? { net: breakdown.shipping_net, vat: breakdown.shipping_vat }
			: breakdown?.included_shipping;
	const lines =
		printed?.lines.map((line) => ({
			description: line.description,
			net: line.total,
			vat: ''
		})) ?? [];
	if (shipping && (!new Big(shipping.net).eq(0) || !new Big(shipping.vat).eq(0))) {
		lines.push({ description: m.invoice_shipping(), net: shipping.net, vat: shipping.vat });
	}
	if (printed && parsed?.totals_agree && lines.length === 1 && lines[0].net === printed.net)
		lines[0].vat = printed.vat;
	let issued = $state<Invoice['issued']>({
		source: printed?.source ?? 'manual',
		reference: printed?.reference ?? '',
		customer: printed?.customer ?? '',
		activity: '',
		issue_date: printed?.issued ?? today(),
		due_date: printed?.due ?? null,
		net: printed?.net ?? '',
		vat: printed?.vat ?? '',
		gross: printed?.total ?? '',
		lines
	});
	let error = $state('');
	const duplicate = $derived(
		invoices.find(
			({ issued: other }) =>
				other.source === issued.source.trim() && other.reference === issued.reference.trim()
		)
	);

	let collection_date = $state('');
	let payment_method = $state('');
	let gross = $state<string>();
	let input = $state<HTMLInputElement | null>(null);
	let file = $state<File>();
	const valid = $derived(checkedInvoice(issued, gross));
	let linesOpen = $state(true);
	const incomplete = $derived(
		issued.lines.filter((line) => !line.description.trim() || !line.net.trim() || !line.vat.trim())
			.length
	);

	async function reviewLines() {
		linesOpen = true;
		await tick();
		const field = Array.from(
			document.querySelectorAll<HTMLInputElement>('#invoice-lines input[required]')
		).find((input) => !input.value.trim());
		field?.focus();
		field?.scrollIntoView({ block: 'center' });
	}
	async function save(event: SubmitEvent) {
		event.preventDefault();
		if (
			saving ||
			duplicate ||
			!valid ||
			!issued.sales_channel ||
			(collection_date && !payment_method)
		)
			return;
		saving = true;
		error = '';
		try {
			const collection = collection_date ? { collection_date, payment_method } : undefined;
			const original = review?.file ?? file;
			if (original) {
				const content = original instanceof File ? await encodeOriginal(original) : original;
				onimport(
					await ApiError.unwrap(
						api.POST('/api/invoices/confirm', {
							body: { file: content, invoice: valid, collection }
						})
					)
				);
			} else {
				onimport(
					await ApiError.unwrap(api.POST('/api/invoices', { body: { ...valid, collection } }))
				);
			}
		} catch (e) {
			error = !(e instanceof ApiError)
				? m.invoice_unreadable()
				: review && e.code === 'invalid_input'
					? m.invoice_invalid_import()
					: ApiError.message(e);
		} finally {
			saving = false;
		}
	}
</script>

<Dialog.Body>
	<form id="invoice-form" class="grid min-w-0 gap-5" onsubmit={save}>
		{#if parsed}
			<div class="space-y-1 rounded-lg bg-muted p-3 text-sm wrap-anywhere">
				<p class="font-medium">{parsed.invoice.source} · {parsed.invoice.total} €</p>
				{#if !parsed.totals_agree}
					<p role="alert" class="font-medium text-destructive">{m.invoice_discrepancy()}</p>
				{/if}
				{#each parsed.invoice.lines as line, i (i)}
					{const product = $derived(parsed.product_suggestions[i])}
					<p>
						{line.description}
						{line.sku ?? ''} · {line.quantity} × {line.unit_price} € · {fields.vat()}
						{exactly(percent, line.vat_rate)}
						{#if line.discount}
							· {m.invoice_discount({ amount: line.discount })}{/if}
						{#if product}
							<Button
								variant="link"
								class="h-auto p-0"
								href={resolve('/products/[id]', { id: String(product) })}
								target="_blank"
								rel="noopener"
							>
								{m.invoice_product({ id: product })}
							</Button>
						{:else}
							· {m.invoice_no_product()}
						{/if}
					</p>
				{/each}
				{#if parsed.invoice.discount}
					<p>{m.invoice_document_discount({ amount: parsed.invoice.discount })}</p>
				{/if}
				<p class="text-muted-foreground">{m.invoice_check_lines()}</p>
			</div>
		{:else if review}
			<p>{m.invoice_manual()}</p>
		{/if}
		<InvoiceFields
			bind:issued
			bind:gross
			{invoices}
			entering
			bind:collection_date
			bind:payment_method
		/>
		<InvoiceItems bind:lines={issued.lines} bind:open={linesOpen} />
		{#if !review}
			<div class="flex min-w-0 items-center gap-2">
				<Input
					type="file"
					class="hidden"
					bind:ref={input}
					accept=".pdf,.jpg,.jpeg,.png"
					aria-label={m.invoice_attach_file()}
					onchange={(event: Event & { currentTarget: HTMLInputElement }) =>
						(file = event.currentTarget.files?.[0])}
				/>
				<Button type="button" variant="outline" onclick={() => input?.click()}>
					<Attach />{m.invoice_attach_file()}
				</Button>
				{#if file}<span class="truncate">{file.name}</span>{/if}
			</div>
		{/if}
	</form>
</Dialog.Body>
<div class="space-y-2">
	{#if parsed && incomplete}
		<div class="flex flex-wrap items-center justify-between gap-1 text-sm">
			<Button variant="link" class="h-auto p-0" onclick={reviewLines}>
				{incomplete === 1 ? m.invoice_line_check() : m.invoice_lines_check({ count: incomplete })}
			</Button>
			<span class="text-muted-foreground">
				{parsed.invoice.net} € {m.receipt_net()} · {parsed.invoice.vat} € {m.settings_vat()} · {parsed
					.invoice.total} € {m.receipt_gross()}
			</span>
		</div>
	{/if}
	{#if duplicate}
		<p role="alert">
			{m.invoice_duplicate()}
			<Button
				variant="link"
				class="max-w-full truncate"
				href={resolve('/invoices/[id]', { id: String(duplicate.id) })}
			>
				{duplicate.issued.reference} · {duplicate.issued.customer}
			</Button>
		</p>
	{/if}
	{#if error}<p role="alert" class="text-destructive">{error}</p>{/if}
	<Dialog.Footer>
		<Button variant="outline" disabled={saving} onclick={onclose}>{m.cancel()}</Button>
		{#if onskip}
			<Button variant="outline" disabled={saving} onclick={onskip}>{m.invoice_skip()}</Button>
		{/if}
		<Button
			type="submit"
			form="invoice-form"
			disabled={saving ||
				!!duplicate ||
				!valid ||
				!issued.sales_channel ||
				(!!collection_date && !payment_method)}
		>
			{review ? m.invoice_confirm() : m.invoice_create()}
		</Button>
	</Dialog.Footer>
</div>
