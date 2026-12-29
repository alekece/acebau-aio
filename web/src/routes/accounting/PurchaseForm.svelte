<script lang="ts">
	import { getLocalTimeZone, today } from '@internationalized/date';
	import FileIcon from '@lucide/svelte/icons/file-text';
	import PaperclipIcon from '@lucide/svelte/icons/paperclip';
	import XIcon from '@lucide/svelte/icons/x';
	import { onMount, untrack } from 'svelte';

	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import { Autosave } from '#lib/autosave.svelte.js';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import IconButton from '#lib/components/IconButton.svelte';
	import SaveStatus from '#lib/components/SaveStatus.svelte';
	import Section from '#lib/components/Section.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { addFinanceTerm, financeActivities, financeTerms } from '#lib/finance.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { Movement } from '../bank/bank.js';
	import { money } from './book.js';
	import PurchaseAmounts from './PurchaseAmounts.svelte';
	import PurchaseDetail from './PurchaseDetail.svelte';
	import {
		confirmPurchase,
		fields,
		payment,
		purchaseAmounts,
		type Purchase,
		type PurchaseRow
	} from './purchases.js';

	let {
		row,
		debit,
		rows,
		onsaved,
		onclose
	}: {
		row?: PurchaseRow;
		debit?: Movement;
		rows?: PurchaseRow[];
		onsaved: (row: PurchaseRow, source?: Movement) => void;
		onclose: () => void;
	} = $props();

	const source = untrack(() => debit);
	const initial = untrack(() => row?.payment);
	const key = crypto.randomUUID();
	const target = $derived(debit && money(debit.amount.slice(1)));
	let values = $state<Purchase>(
		initial
			? { ...initial }
			: {
					supplier: source?.description.replace(/\s+/g, ' ') ?? '',
					payment_date: source?.booked_on ?? today(getLocalTimeZone()).toString(),
					payment_method: '',
					professional_share: '1',
					other_taxes: '0',
					gross: source?.amount.slice(1) ?? '',
					vat_status: 'pending',
					retained_vat: '0'
				}
	);
	let fileInput = $state<HTMLInputElement>();
	let file = $state<File>();
	let saving = $state(false);
	let error = $state('');
	let methods = $state<string[]>([]);
	let activities = $state<string[]>([]);
	let suppliers = $state<string[]>([]);
	let categories = $state<string[]>([]);
	const split = $derived(!!file || row?.payment.net != null || !!row?.evidence_ids.length);
	const amounts = $derived(split ? purchaseAmounts(values) : undefined);
	const ready = $derived(
		values.supplier.trim() &&
			values.payment_date &&
			values.payment_method &&
			(split ? amounts : values.gross.trim())
	);

	onMount(() => {
		async function load() {
			const [terms, choices, previous] = await Promise.all([
				financeTerms('payment_method'),
				financeActivities(),
				rows ?? ApiError.unwrap(api.GET('/api/purchases')).then((book) => book.page.records)
			]);
			methods = terms;
			if (!values.payment_method)
				values.payment_method = terms.find((term) => term === 'Carte bancaire') ?? terms[0] ?? '';
			activities = choices;
			suppliers = [...new Set(previous.map(({ payment }) => payment.supplier))].sort();
			categories = [
				...new Set(previous.flatMap(({ payment }) => (payment.category ? [payment.category] : [])))
			].sort();
		}
		void load().catch((e) => (error = ApiError.message(e)));
	});

	async function addMethod(name: string) {
		try {
			const term = await addFinanceTerm('payment_method', name);
			methods = [...methods, term];
		} catch (e) {
			error = ApiError.message(e);
		}
	}

	const autosave = new Autosave(async () => {
		if (!row) return;
		if (!ready) throw new ApiError('invalid_input');
		const snapshot = $state.snapshot(values);
		const purchase = payment(snapshot, await amounts, row.payment);
		const updated = await ApiError.unwrap(
			api.POST('/api/purchases/{purchase_id}/corrections', {
				params: { path: { purchase_id: row.id } },
				body: { purchase, reason: m.purchase_correct() }
			})
		);
		const { vat_status, retained_vat, original_month, deduction_month, catch_up_reason, vat_box } =
			updated.payment;
		Object.assign(values, {
			vat_status,
			retained_vat,
			original_month,
			deduction_month,
			catch_up_reason
		});
		if (values.vat_box === snapshot.vat_box) values.vat_box = vat_box;
		onsaved(updated);
	});

	function changed() {
		if (row) void autosave.save(undefined, '/api/purchases/' + row.id);
	}

	async function save(event: SubmitEvent) {
		event.preventDefault();
		if (saving || !ready || row) return;
		saving = true;
		error = '';
		try {
			const purchase = payment(values, await amounts);
			const result = source
				? await ApiError.unwrap(
						api.POST('/api/bank-movements/{movement_id}/purchase', {
							params: { path: { movement_id: source.id } },
							body: purchase
						})
					)
				: file
					? await confirmPurchase(purchase, file, { key })
					: await ApiError.unwrap(api.POST('/api/purchases', { body: { ...purchase, key } }));
			onsaved(result, source);
		} catch (e) {
			error =
				target && e instanceof ApiError && e.code === 'invalid_input'
					? m.bank_purchase_invalid({ amount: target })
					: ApiError.message(e);
			saving = false;
		}
	}
</script>

{#if row}
	<div class="grid min-w-0 items-stretch gap-6 lg:grid-cols-[minmax(0,1.1fr)_minmax(0,1fr)]">
		<Section title={m.purchase_payment()} padded>
			{#snippet actions()}<SaveStatus {autosave} />{/snippet}
			{@render inputs()}
			{#if autosave.status === 'failed'}<p role="alert" class="mt-2 text-destructive">
					{ApiError.message(autosave.error)}
				</p>{/if}
		</Section>
		<PurchaseDetail
			{row}
			bind:values
			{amounts}
			saving={autosave.status === 'saving'}
			onchange={changed}
			onsaved={(saved: PurchaseRow) => {
				values = { ...saved.payment };
				onsaved(saved);
			}}
		/>
	</div>
{:else if debit}
	<form id="purchase-form" onsubmit={save} class="grid min-w-0 gap-4">
		<div class="flex flex-wrap items-center justify-between gap-2">
			<h1 class="text-xl font-semibold">{m.purchase_add()}</h1>
			{@render actions()}
		</div>
		<Section title={m.purchase_payment()} padded class="max-w-2xl">
			<p class="mb-4 flex flex-wrap justify-between gap-2">
				{m.bank_debit_target()} <strong>{target}</strong>
			</p>
			{@render inputs()}
		</Section>
	</form>
{:else}
	<Dialog.Root
		open
		onOpenChange={(open) => {
			if (!open && !saving) onclose();
		}}
	>
		<Dialog.Content class="sm:max-w-2xl">
			<Dialog.Header><Dialog.Title>{m.purchase_add()}</Dialog.Title></Dialog.Header>
			<Dialog.Body>
				<form id="purchase-form" onsubmit={save}>{@render inputs()}</form>
			</Dialog.Body>
			<Dialog.Footer>{@render actions()}</Dialog.Footer>
		</Dialog.Content>
	</Dialog.Root>
{/if}

{#snippet actions()}
	<Button variant="outline" type="button" disabled={saving} onclick={onclose}>{m.cancel()}</Button>
	<Button type="submit" form="purchase-form" disabled={saving || !ready}>
		{debit ? m.save() : m.purchase_submit()}
	</Button>
{/snippet}

{#snippet inputs()}
	<div class="grid min-w-0 gap-4">
		<div class="flex min-w-0 flex-wrap items-end gap-4">
			<Field.Field class="min-w-36 flex-1">
				<Field.Label for="purchase-supplier" required>{fields.supplier()}</Field.Label>
				{#if debit}
					<Input id="purchase-supplier" required bind:value={values.supplier} />
				{:else}
					<CreatableCombobox
						id="purchase-supplier"
						required
						options={suppliers}
						bind:value={
							() => values.supplier,
							(v) => {
								values.supplier = v;
								changed();
							}
						}
						placeholder={m.recipe_choose()}
						oncreate={(v: string) => (suppliers = [...suppliers, v])}
					/>
				{/if}
			</Field.Field>
			{#if !row && !debit}
				<input
					type="file"
					hidden
					aria-label={m.purchase_attach()}
					accept=".pdf,.png,.jpeg,.jpg"
					bind:this={fileInput}
					onchange={(e) => {
						file = e.currentTarget.files?.[0];
						e.currentTarget.value = '';
					}}
				/>
				{#if file}
					<div
						class="flex h-9 max-w-full items-center gap-2 rounded-md border pr-1 pl-3 sm:max-w-1/2"
					>
						<FileIcon class="size-4 shrink-0 text-muted-foreground" />
						<span class="truncate">{file.name}</span>
						<IconButton
							label={m.close()}
							onclick={() => {
								file = undefined;
								values.net = null;
								values.vat = null;
							}}
						>
							<XIcon />
						</IconButton>
					</div>
				{:else}
					<Button variant="outline" onclick={() => fileInput?.click()}>
						<PaperclipIcon />{m.purchase_attach()}
					</Button>
				{/if}
			{/if}
		</div>
		<div class="grid min-w-0 gap-4 sm:grid-cols-2">
			<Field.Field>
				<Field.Label for="purchase-payment_date" required>{fields.payment_date()}</Field.Label>
				<Input
					id="purchase-payment_date"
					type="date"
					required
					bind:value={values.payment_date}
					onchange={changed}
				/>
			</Field.Field>
			<Field.Field>
				<Field.Label for="purchase-payment_method" required>{fields.payment_method()}</Field.Label>
				<CreatableCombobox
					id="purchase-payment_method"
					required
					options={methods}
					bind:value={
						() => values.payment_method,
						(v) => {
							values.payment_method = v;
							changed();
						}
					}
					placeholder={m.recipe_choose()}
					oncreate={addMethod}
				/>
			</Field.Field>
		</div>
		<PurchaseAmounts bind:values {amounts} {split} onchange={changed} />
		<div class="grid min-w-0 gap-4 sm:grid-cols-2">
			<Field.Field>
				<Field.Label for="purchase-category">{fields.category()}</Field.Label>
				<CreatableCombobox
					id="purchase-category"
					options={values.category ? ['', ...categories] : categories}
					optionLabel={(v: string) => v || m.material_no_category()}
					bind:value={
						() => values.category ?? '',
						(v) => {
							values.category = v || null;
							changed();
						}
					}
					placeholder={m.recipe_choose()}
					oncreate={(v: string) => (categories = [...categories, v])}
				/>
			</Field.Field>
			<Field.Field>
				<Field.Label for="purchase-activity" required>{fields.activity()}</Field.Label>
				<CreatableCombobox
					id="purchase-activity"
					required
					options={['', ...activities]}
					optionLabel={(v: string) => v || m.purchase_all_activities()}
					bind:value={
						() => values.activity ?? '',
						(v) => {
							values.activity = v || null;
							changed();
						}
					}
					placeholder={m.purchase_all_activities()}
				/>
			</Field.Field>
		</div>
		{#if error}<p role="alert" class="text-destructive">{error}</p>{/if}
	</div>
{/snippet}
