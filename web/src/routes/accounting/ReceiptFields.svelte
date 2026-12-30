<script lang="ts">
	import { untrack } from 'svelte';
	import type { components } from '#lib/api/schema.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as InputGroup from '#lib/components/ui/input-group/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { fields, keys, isAmount, type Receipt, type RecordRow } from './receipts.js';
	let { row, invoice }: { row?: RecordRow; invoice?: components['schemas']['InvoiceRecord'] } =
		$props();
	const shown = $derived(
		invoice
			? keys.filter((k) => !['reference', 'customer', 'issue_date', 'activity'].includes(k))
			: keys
	);
	let values = $state(
		untrack(() =>
			Object.fromEntries(
				keys.map((key) => [
					key,
					row?.[key] ?? (key === 'gross' ? invoice?.outstanding : undefined) ?? ''
				])
			)
		)
	);

	export function receipt(): Receipt {
		return {
			customer: invoice?.issued.customer ?? values.customer,
			activity: invoice?.issued.activity ?? values.activity,
			payment_method: values.payment_method,
			origin: values.origin,
			nature: values.nature,
			reference: values.reference || null,
			collection_date: values.collection_date,
			issue_date: values.issue_date || null,
			vat_date: values.vat_date || null,
			net: values.net.replace(',', '.'),
			vat: values.vat.replace(',', '.'),
			gross: values.gross.replace(',', '.')
		};
	}
</script>

<div class="grid gap-3 sm:grid-cols-2">
	{#each shown as key (key)}
		{const required = $derived(key !== 'reference' && key !== 'issue_date' && key !== 'vat_date')}
		<Field.Field>
			<Field.Label for={'receipt-' + key} {required}>{fields[key]()}</Field.Label>
			{#if isAmount(key)}
				<InputGroup.Root>
					<InputGroup.Input
						id={'receipt-' + key}
						inputmode="decimal"
						{required}
						bind:value={values[key]}
					/>
					<InputGroup.Addon align="inline-end">€</InputGroup.Addon>
				</InputGroup.Root>
			{:else}
				<Input
					id={'receipt-' + key}
					type={key.endsWith('_date') ? 'date' : 'text'}
					{required}
					bind:value={values[key]}
				/>
			{/if}
		</Field.Field>
	{/each}
</div>
