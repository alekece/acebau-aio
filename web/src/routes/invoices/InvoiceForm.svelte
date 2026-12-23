<script lang="ts">
	import { untrack } from 'svelte';
	import Big from 'big.js';
	import { exactly } from '#lib/format.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import TrashIcon from '@lucide/svelte/icons/trash-2';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import IconButton from '#lib/components/IconButton.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { encodeOriginal } from '#lib/files.js';
	import { m } from '#lib/paraglide/messages.js';
	import { amounts, fields } from '../accounting/receipts.js';
	import { headings, type Invoice, type InvoiceReview } from './invoices.js';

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
	const information = [
		'source',
		'reference',
		'customer',
		'activity',
		'issue_date',
		'due_date'
	] as const;
	function emptyLine() {
		return { description: '', net: '', vat: '' };
	}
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
	let issued = $state<Invoice['issued']>({
		source: printed?.source ?? '',
		reference: printed?.reference ?? '',
		customer: printed?.customer ?? '',
		activity: '',
		issue_date: printed?.issued ?? '',
		due_date: printed?.due ?? '',
		net: printed?.net ?? '',
		vat: printed?.vat ?? '',
		gross: printed?.total ?? '',
		lines: lines.length ? lines : [emptyLine()]
	});
	let error = $state('');
	const duplicate = $derived(
		invoices.find(
			({ issued: other }) =>
				other.source === issued.source.trim() && other.reference === issued.reference.trim()
		)
	);

	function amountStrings(line: Pick<Invoice['issued'], 'net' | 'vat'>) {
		return { net: line.net.replace(',', '.'), vat: line.vat.replace(',', '.') };
	}
	async function save(event: SubmitEvent) {
		event.preventDefault();
		if (saving || duplicate) return;
		saving = true;
		error = '';
		try {
			const body = {
				...issued,
				...amountStrings(issued),
				gross: issued.gross.replace(',', '.'),
				lines: issued.lines.map((line) => ({ ...line, ...amountStrings(line) }))
			};
			if (review) {
				const file = review.file instanceof File ? await encodeOriginal(review.file) : review.file;
				onimport(
					await ApiError.unwrap(
						api.POST('/api/invoices/confirm', { body: { file, invoice: body } })
					)
				);
			} else {
				const invoice = await ApiError.unwrap(api.POST('/api/invoices', { body }));
				await goto(resolve('/invoices/[id]', { id: String(invoice.id) }));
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
	<form
		id="invoice-form"
		{@attach (form: HTMLFormElement) => form.querySelector('input')?.focus()}
		class="grid min-w-0 gap-4"
		onsubmit={save}
	>
		{#if parsed}
			<div class="space-y-1 rounded-lg bg-muted p-3 text-sm wrap-anywhere">
				{#if !parsed.totals_agree}
					<p role="alert" class="font-medium text-destructive">{m.invoice_discrepancy()}</p>
				{/if}
				{#each parsed.invoice.lines as line, i (i)}
					{@const product = parsed.product_suggestions[i]}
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
					<p>{m.invoice_discount({ amount: parsed.invoice.discount })}</p>
				{/if}
				<p class="text-muted-foreground">{m.invoice_check_lines()}</p>
			</div>
		{:else if review}
			<p>{m.invoice_manual()}</p>
		{/if}
		<div class="grid gap-3 sm:grid-cols-2">
			{#each information as key (key)}
				<Field.Field>
					<Field.Label for={key} required>{headings[key]()}</Field.Label>
					<Input
						id={key}
						type={key.endsWith('_date') ? 'date' : 'text'}
						required
						bind:value={issued[key]}
					/>
				</Field.Field>
			{/each}
		</div>

		<div class="space-y-3 border-y py-4">
			<h3 class="font-semibold">{m.receipt_lines()}</h3>
			{#each issued.lines as line, i (line)}
				<div class="grid grid-cols-[1fr_1fr_auto] items-end gap-2 sm:grid-cols-[2fr_1fr_1fr_auto]">
					<Field.Field class="col-span-3 sm:col-span-1">
						<Field.Label for={'line-' + i} required>{m.receipt_description()}</Field.Label>
						<Input id={'line-' + i} required bind:value={line.description} />
					</Field.Field>
					{#each ['net', 'vat'] as const as key (key)}
						<Field.Field>
							<Field.Label for={key + i} required>{fields[key]()}</Field.Label>
							<Input id={key + i} inputmode="decimal" required bind:value={line[key]} />
						</Field.Field>
					{/each}
					<IconButton
						tone="destructive"
						class="size-9"
						label={m.invoice_remove({ number: i + 1 })}
						disabled={issued.lines.length === 1}
						onclick={() => issued.lines.splice(i, 1)}
					>
						<TrashIcon />
					</IconButton>
				</div>
			{/each}
			<Button type="button" variant="outline" onclick={() => issued.lines.push(emptyLine())}>
				<PlusIcon />{m.invoice_line()}
			</Button>
		</div>
		<div class="grid grid-cols-3 gap-3">
			{#each amounts as key (key)}
				<Field.Field>
					<Field.Label for={key} required>{fields[key]()} (€)</Field.Label>
					<Input id={key} inputmode="decimal" required bind:value={issued[key]} />
				</Field.Field>
			{/each}
		</div>
	</form>
</Dialog.Body>
<div class="space-y-2">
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
		<Button type="submit" form="invoice-form" disabled={saving || !!duplicate}>
			{review ? m.invoice_confirm() : m.save()}
		</Button>
	</Dialog.Footer>
</div>
