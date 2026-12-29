<script lang="ts">
	import FileIcon from '@lucide/svelte/icons/file-text';
	import Big from 'big.js';
	import { untrack } from 'svelte';
	import { ApiError } from '#lib/api/errors.js';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { bookDate, money } from './book.js';
	import PurchaseAmounts from './PurchaseAmounts.svelte';
	import {
		confirmPurchase,
		payment,
		purchaseAmounts,
		type Purchase,
		type PurchaseRow
	} from './purchases.js';

	let {
		file,
		rows,
		onsaved,
		onclose
	}: {
		file: File;
		rows: PurchaseRow[];
		onsaved: (row: PurchaseRow) => void;
		onclose: () => void;
	} = $props();

	let selected = $state(untrack(() => (rows.length === 1 ? String(rows[0].id) : '')));
	const row = $derived(rows.find((r) => String(r.id) === selected));
	let values = $state<Purchase | undefined>(untrack(() => row && { ...row.payment }));
	function select(id: string) {
		selected = id;
		values = row && { ...row.payment };
		error = '';
	}
	const amounts = $derived(values && purchaseAmounts(values));
	let saving = $state(false);
	let error = $state('');
	function label(id: string) {
		const entry = rows.find((r) => String(r.id) === id)!.payment;
		return [entry.supplier, bookDate(entry.payment_date), money(entry.gross), entry.reference]
			.filter(Boolean)
			.join(' · ');
	}

	async function save(event: SubmitEvent) {
		event.preventDefault();
		if (saving || !row || !values || !amounts) return;
		saving = true;
		error = '';
		try {
			const totals = await amounts;
			if (!new Big(totals.gross).eq(row.payment.gross)) {
				error = m.purchase_mismatch({ amount: money(row.payment.gross) });
				return;
			}
			onsaved(
				await confirmPurchase(payment(values, totals, row.payment), file, { purchase_id: row.id })
			);
		} catch (e) {
			error = ApiError.message(e);
		} finally {
			saving = false;
		}
	}
</script>

<Dialog.Root
	open
	onOpenChange={(open) => {
		if (!open && !saving) onclose();
	}}
>
	<Dialog.Content class="sm:max-w-2xl">
		<Dialog.Header><Dialog.Title>{m.purchase_attach()}</Dialog.Title></Dialog.Header>
		<Dialog.Body>
			<form id="purchase-attach" onsubmit={save} class="grid min-w-0 gap-4 text-sm">
				<div class="flex items-center gap-2">
					<FileIcon class="size-4 shrink-0" /><span class="truncate">{file.name}</span>
				</div>
				{#if rows.length === 1}
					<p class="font-medium">{label(selected)}</p>
				{:else}
					<Field.Field>
						<Field.Label for="purchase-target" required>{m.purchase_choose()}</Field.Label>
						<CreatableCombobox
							id="purchase-target"
							required
							bind:value={() => selected, select}
							options={rows.map((entry) => String(entry.id))}
							optionLabel={label}
							placeholder={m.recipe_choose()}
						/>
					</Field.Field>
				{/if}
				{#if values}
					<PurchaseAmounts bind:values split {amounts} />
				{/if}
				{#if error}<p role="alert" class="text-destructive">{error}</p>{/if}
			</form>
		</Dialog.Body>
		<Dialog.Footer>
			<Button variant="outline" type="button" disabled={saving} onclick={onclose}>
				{m.cancel()}
			</Button>
			<Button type="submit" form="purchase-attach" disabled={saving || !amounts}>{m.save()}</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
