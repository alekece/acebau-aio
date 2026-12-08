<script lang="ts">
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import { valuesOf, type ProductVersion, type Variant } from './example.svelte.js';

	let {
		variant = $bindable(),
		version,
		full,
		onchange
	}: {
		variant: Variant;
		/** The version whose options the variant combines. */
		version: ProductVersion;
		/** Shows the optional fields too; creation asks only for the essential ones. */
		full: boolean;
		/** Called when a choice is picked; typed fields report their changes through the form. */
		onchange: () => void;
	} = $props();

	const millimetres = [
		{ label: 'cm', factor: 10 },
		{ label: 'mm', factor: 1 }
	];
</script>

<Field.Field>
	<Field.Label for="variant-sku" required>{m.variant_sku()}</Field.Label>
	<Input id="variant-sku" class="font-mono" required bind:value={variant.sku} />
</Field.Field>
{#if version.options.length}
	<div class="grid grid-cols-2 items-start gap-4">
		{#each version.options as option (option.name)}
			<Field.Field>
				<Field.Label for={`variant-option-${option.name}`} required>{option.name}</Field.Label>
				<Select.Root
					type="single"
					value={variant.options[option.name]}
					onValueChange={(value: string) => {
						variant.options[option.name] = value;
						onchange();
					}}
				>
					<Select.Trigger id={`variant-option-${option.name}`} aria-required="true" class="w-full">
						{variant.options[option.name] || m.recipe_choose()}
					</Select.Trigger>
					<Select.Content>
						{#each valuesOf(option) as value (value)}
							<Select.Item {value} label={value} />
						{/each}
					</Select.Content>
				</Select.Root>
			</Field.Field>
		{/each}
	</div>
{/if}
{#if full}
	<div class="grid grid-cols-3 items-start gap-4">
		<Field.Field>
			<HintedLabel for="variant-price" label={m.product_price()} hint={m.variant_price_hint()} />
			<QuantityInput
				id="variant-price"
				bind:value={variant.price}
				units={[{ label: m.unit_excluding_vat(), factor: 1 }]}
			/>
		</Field.Field>
		<Field.Field>
			<Field.Label for="variant-weight" required>{m.variant_weight()}</Field.Label>
			<QuantityInput
				id="variant-weight"
				required
				bind:value={variant.weight}
				units={[
					{ label: 'g', factor: 1 },
					{ label: 'kg', factor: 1000 }
				]}
			/>
		</Field.Field>
		<Field.Field>
			<Field.Label for="variant-labour" required>{m.variant_labour()}</Field.Label>
			<QuantityInput
				id="variant-labour"
				required
				bind:value={variant.labourMinutes}
				units={[
					{ label: m.unit_minute(), factor: 1 },
					{ label: m.unit_hour(), factor: 60 }
				]}
			/>
		</Field.Field>
	</div>
	<Field.Field>
		<Field.Label for="variant-length" required>{m.variant_dimensions()}</Field.Label>
		<div class="grid grid-cols-3 gap-4">
			<QuantityInput
				id="variant-length"
				required
				bind:value={variant.size[0]}
				units={millimetres}
			/>
			<QuantityInput id="variant-width" required bind:value={variant.size[1]} units={millimetres} />
			<QuantityInput
				id="variant-height"
				required
				bind:value={variant.size[2]}
				units={millimetres}
			/>
		</div>
		<Field.Description>{m.variant_dimensions_hint()}</Field.Description>
	</Field.Field>
{/if}
