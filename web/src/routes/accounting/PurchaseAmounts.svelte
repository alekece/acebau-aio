<script lang="ts">
	import Big from 'big.js';
	import { ApiError } from '#lib/api/errors.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as InputGroup from '#lib/components/ui/input-group/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { money } from './book.js';
	import { estimateVat, matchesPaid, fields, type Amounts, type Purchase } from './purchases.js';

	let {
		values = $bindable(),
		split,
		amounts,
		checkPaid = false,
		onchange
	}: {
		values: Purchase;
		split: boolean;
		amounts?: Promise<Amounts>;
		checkPaid?: boolean;
		onchange?: () => void;
	} = $props();
	const paid = $derived(checkPaid ? values.gross.trim().replace(',', '.') : '');
	const validPaid = $derived(/^\d+(?:\.\d+)?$/.test(paid));
	const proposal = $derived(validPaid ? estimateVat(values) : undefined);
</script>

{#snippet total(value: string)}
	<InputGroup.Root class="bg-muted/50">
		<InputGroup.Input id="purchase-gross" {value} disabled class="disabled:opacity-100" />
		<InputGroup.Addon align="inline-end">€</InputGroup.Addon>
	</InputGroup.Root>
{/snippet}
{#if paid}
	{#if validPaid}
		<p class="text-sm font-medium">{m.purchase_already_paid({ amount: money(paid) })}</p>
	{:else}
		<p role="alert" class="text-destructive">{m.error_invalid_input()}</p>
	{/if}
{/if}
<div class={split ? 'grid gap-3 sm:grid-cols-3' : ''}>
	{#if split}
		{#each ['net', 'vat'] as key (key)}
			{const field = $derived(key as 'net' | 'vat')}
			<Field.Field>
				<Field.Label for={'purchase-' + field} required>{fields[field]()}</Field.Label>
				<InputGroup.Root>
					<InputGroup.Input
						id={'purchase-' + field}
						required
						inputmode="decimal"
						bind:value={values[field]}
						{onchange}
					/>
					<InputGroup.Addon align="inline-end">€</InputGroup.Addon>
				</InputGroup.Root>
				{#if field === 'vat' && proposal}
					{#await proposal then suggestion}
						<Button
							type="button"
							class="h-auto justify-start p-0"
							variant="link"
							onclick={() => (values.vat = suggestion.vat)}
						>
							{m.purchase_apply_vat({ amount: money(suggestion.vat) })}
						</Button>
					{:catch error}
						<p role="alert" class="text-destructive">{ApiError.message(error)}</p>
					{/await}
				{/if}
			</Field.Field>
		{/each}
	{/if}
	<Field.Field>
		<Field.Label for="purchase-gross" required={!split}>{fields.gross()}</Field.Label>
		{#if split}
			{#await amounts}
				{@render total('')}
			{:then result}
				{@render total(
					result
						? new Big(result.gross).toFixed(2).replace('.', ',')
						: validPaid
							? new Big(paid).toFixed(2).replace('.', ',')
							: ''
				)}
				{#if validPaid && result && !matchesPaid(values, result)}
					<p role="alert" class="text-destructive">
						{m.purchase_mismatch({ amount: money(paid) })}
					</p>
				{/if}
			{:catch error}
				{@render total('')}
				<p role="alert" class="text-destructive">{ApiError.message(error)}</p>
			{/await}
		{:else}
			<InputGroup.Root>
				<InputGroup.Input
					id="purchase-gross"
					required
					inputmode="decimal"
					bind:value={values.gross}
					{onchange}
				/>
				<InputGroup.Addon align="inline-end">€</InputGroup.Addon>
			</InputGroup.Root>
		{/if}
	</Field.Field>
</div>
