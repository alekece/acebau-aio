<script lang="ts">
	import Big from 'big.js';
	import { ApiError } from '#lib/api/errors.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as InputGroup from '#lib/components/ui/input-group/index.js';
	import { fields, type Amounts, type Purchase } from './purchases.js';

	let {
		values = $bindable(),
		split,
		amounts,
		onchange
	}: {
		values: Purchase;
		split: boolean;
		amounts?: Promise<Amounts>;
		onchange?: () => void;
	} = $props();
</script>

{#snippet total(value: string)}
	<InputGroup.Root class="bg-muted/50">
		<InputGroup.Input id="purchase-gross" {value} disabled class="disabled:opacity-100" />
		<InputGroup.Addon align="inline-end">€</InputGroup.Addon>
	</InputGroup.Root>
{/snippet}
<div class={split ? 'grid gap-3 sm:grid-cols-3' : ''}>
	{#if split}
		{#each ['net', 'vat'] as key (key)}
			{@const field = key as 'net' | 'vat'}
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
			</Field.Field>
		{/each}
	{/if}
	<Field.Field>
		<Field.Label for="purchase-gross" required={!split}>{fields.gross()}</Field.Label>
		{#if split}
			{#await amounts}
				{@render total('')}
			{:then result}
				{@render total(result ? new Big(result.gross).toFixed(2).replace('.', ',') : '')}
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
