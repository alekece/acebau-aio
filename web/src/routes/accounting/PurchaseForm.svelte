<script lang="ts">
	import { untrack } from 'svelte';

	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as InputGroup from '#lib/components/ui/input-group/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { Movement } from '../bank/bank.js';
	import { money } from './book.js';
	import PurchaseDetail from './PurchaseDetail.svelte';
	import {
		amounts,
		boxes,
		fields,
		info,
		statuses,
		type Purchase,
		type PurchaseRow
	} from './purchases.js';

	let {
		row,
		debit,
		onsaved,
		onclose
	}: {
		row?: PurchaseRow;
		debit?: Movement;
		onsaved: (row: PurchaseRow, source?: Movement) => void;
		onclose: () => void;
	} = $props();

	let uploading = $state(false);
	const initial = untrack(() => row?.payment);
	const source = untrack(() => debit);
	const target = $derived(debit && money(debit.amount.slice(1)));
	let values = $state<Purchase>(
		initial
			? { ...initial }
			: {
					supplier: source?.description.replace(/\s+/g, ' ') ?? '',
					reference: '',
					issue_date: '',
					payment_date: source?.booked_on ?? '',
					payment_method: '',
					activity: '',
					category: '',
					professional_share: '1',
					net: '',
					vat: '',
					other_taxes: '0',
					gross: '',
					vat_status: 'pending',
					retained_vat: '0'
				}
	);
	let shared = $state(!!initial && !initial.activity);
	let original = $state(initial?.original_month?.slice(0, 7) ?? '');
	let deduction = $state(initial?.deduction_month?.slice(0, 7) ?? '');
	let reason = $state('');
	let saving = $state(false);
	let error = $state('');
	const retained = $derived(values.vat_status === 'retained');
	const catchUp = $derived(retained && original && deduction > original);

	async function save(event: SubmitEvent) {
		event.preventDefault();
		if (saving || uploading) return;
		saving = true;
		error = '';
		const purchase: Purchase = {
			...values,
			activity: shared ? null : values.activity,
			supporting_note: values.supporting_note || null,
			net: values.net.replace(',', '.'),
			vat: values.vat.replace(',', '.'),
			other_taxes: values.other_taxes.replace(',', '.'),
			gross: values.gross.replace(',', '.'),
			retained_vat: retained ? values.retained_vat.replace(',', '.') : '0',
			vat_box: retained ? values.vat_box : null,
			original_month: original ? original + '-01' : null,
			deduction_month: retained ? deduction + '-01' : null,
			catch_up_reason: catchUp ? values.catch_up_reason : null
		};
		try {
			const result = row
				? await ApiError.unwrap(
						api.POST('/api/purchases/{purchase_id}/corrections', {
							params: { path: { purchase_id: row.id } },
							body: { purchase, reason }
						})
					)
				: debit
					? await ApiError.unwrap(
							api.POST('/api/bank-movements/{movement_id}/purchase', {
								params: { path: { movement_id: debit.id } },
								body: purchase
							})
						)
					: await ApiError.unwrap(api.POST('/api/purchases', { body: purchase }));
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

{#snippet amount(key: (typeof amounts)[number] | 'retained_vat')}
	<Field.Field>
		<Field.Label for={'purchase-' + key} required>{fields[key]()}</Field.Label>
		<InputGroup.Root>
			<InputGroup.Input
				id={'purchase-' + key}
				required
				inputmode="decimal"
				bind:value={values[key]}
			/>
			<InputGroup.Addon align="inline-end">€</InputGroup.Addon>
		</InputGroup.Root>
	</Field.Field>
{/snippet}
{#if row || debit}
	{@render form()}
{:else}
	<Dialog.Root
		open
		onOpenChange={(open) => {
			if (!open && !saving) onclose();
		}}
	>
		<Dialog.Content class="sm:max-w-4xl">
			<Dialog.Header>
				<Dialog.Title>{m.purchase_add()}</Dialog.Title>
			</Dialog.Header>
			{@render form()}
		</Dialog.Content>
	</Dialog.Root>
{/if}
{#snippet form()}
	<form onsubmit={save} class="grid min-w-0 gap-4">
		{#if debit}
			<div class="flex flex-wrap items-center justify-between gap-2">
				<h1 class="text-xl font-semibold">{m.purchase_add()}</h1>
				{@render actions()}
			</div>
			{@render failure()}
		{/if}
		<div class="grid min-w-0 gap-6 md:grid-cols-2">
			<div class="grid min-w-0 content-start gap-4">
				<h2 class="font-semibold">{m.section_information()}</h2>
				<div class="grid min-w-0 items-start gap-3 rounded-lg border p-4 sm:grid-cols-2">
					{#each info as key (key)}
						<Field.Field class={key === 'supplier' || key === 'category' ? 'col-span-full' : ''}>
							<Field.Label for={'purchase-' + key} required>{fields[key]()}</Field.Label>
							<Input
								id={'purchase-' + key}
								type={key.endsWith('_date') ? 'date' : 'text'}
								required
								bind:value={values[key]}
							/>
						</Field.Field>
					{/each}
					<Field.Label class="col-span-full">
						<Checkbox bind:checked={shared} />{m.purchase_shared()}
					</Field.Label>
					<Field.Field class="col-span-full">
						<Field.Label for="activity" required={!shared}>{fields.activity()}</Field.Label>
						<Input
							id="activity"
							disabled={shared}
							required={!shared}
							bind:value={values.activity}
						/>
					</Field.Field>
				</div>
				<h2 class="mt-3 font-semibold">{m.purchase_amounts()}</h2>
				<div class="grid min-w-0 gap-3 rounded-lg border p-4 sm:grid-cols-2">
					{#if target}
						<p class="col-span-full flex flex-wrap justify-between gap-2">
							{m.bank_debit_target()} <strong>{target}</strong>
						</p>
					{/if}
					{#each amounts as key (key)}{@render amount(key)}{/each}
				</div>
			</div>
			<div class="grid min-w-0 content-start gap-4">
				{#if row}<PurchaseDetail {row} {saving} bind:uploading />{/if}
				<h2 class="font-semibold">{m.purchase_vat_deduction()}</h2>
				<div class="grid min-w-0 items-start gap-3 rounded-lg border p-4 sm:grid-cols-2">
					<Field.Field class="col-span-full">
						<Field.Label for="share" required>{fields.professional_share()}</Field.Label>
						<QuantityInput
							id="share"
							required
							units={[{ label: m.unit_percent(), factor: 0.01 }]}
							bind:value={values.professional_share}
						/>
					</Field.Field>
					<Field.Field class="col-span-full">
						<Field.Label for="note">{fields.supporting_note()}</Field.Label>
						<Input id="note" bind:value={values.supporting_note} />
					</Field.Field>

					<Field.Field>
						<Field.Label for="status" required>{fields.vat_status()}</Field.Label>
						<Select.Root type="single" required bind:value={values.vat_status}>
							<Select.Trigger class="w-full" id="status">
								{statuses[values.vat_status]()}
							</Select.Trigger>
							<Select.Content>
								{#each Object.entries(statuses) as [value, label] (value)}<Select.Item
										{value}
										label={label()}
									/>{/each}
							</Select.Content>
						</Select.Root>
					</Field.Field>
					<Field.Field>
						<Field.Label for="original" required={retained}>{fields.original_month()}</Field.Label>
						<Input id="original" type="month" required={retained} bind:value={original} />
					</Field.Field>
					{#if retained}
						{@render amount('retained_vat')}
						<Field.Field>
							<Field.Label for="box" required>{fields.vat_box()}</Field.Label>
							<Select.Root
								type="single"
								required
								name="box"
								value={values.vat_box ?? ''}
								onValueChange={(v) => (values.vat_box = v as Purchase['vat_box'])}
							>
								<Select.Trigger class="w-full min-w-0" id="box">
									<span class="truncate">{values.vat_box ? boxes[values.vat_box]() : '—'}</span>
								</Select.Trigger>
								<Select.Content>
									{#each Object.entries(boxes) as [value, label] (value)}<Select.Item
											{value}
											label={label()}
										/>{/each}
								</Select.Content>
							</Select.Root>
						</Field.Field>
						<Field.Field>
							<Field.Label for="deduction" required>{fields.deduction_month()}</Field.Label>
							<Input id="deduction" type="month" min={original} required bind:value={deduction} />
						</Field.Field>
						{#if catchUp}
							<Field.Field class="col-span-full">
								<Field.Label for="catch-up" required>{fields.catch_up_reason()}</Field.Label>
								<Input id="catch-up" required bind:value={values.catch_up_reason} />
							</Field.Field>
						{/if}
					{/if}
				</div>
				{#if row}
					<Field.Field class="col-span-full">
						<Field.Label for="reason" required>{m.receipt_reason()}</Field.Label>
						<Input id="reason" required bind:value={reason} />
					</Field.Field>
				{/if}
			</div>
		</div>
		{#if !debit}
			{@render failure()}
			{@render actions()}
		{/if}
	</form>
{/snippet}

{#snippet actions()}
	<div class="flex flex-wrap justify-end gap-2">
		<Button variant="outline" type="button" disabled={saving || uploading} onclick={onclose}>
			{m.cancel()}
		</Button>
		<Button type="submit" disabled={saving || uploading}>
			{row ? m.purchase_correct() : m.save()}
		</Button>
	</div>
{/snippet}

{#snippet failure()}{#if error}<p role="alert" class="text-destructive">{error}</p>{/if}{/snippet}
