<script lang="ts">
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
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
		/** Shows the price and characteristics too; creation asks only for the options. */
		full: boolean;
		/** Called when an option is picked; typed fields report their changes through the form. */
		onchange: () => void;
	} = $props();

	const millimetres = [
		{ label: 'cm', factor: 10 },
		{ label: 'mm', factor: 1 }
	];
</script>

{#snippet choices()}
	<!-- The options share the line, however many the version has. -->
	<div
		class="grid items-start gap-4 sm:grid-cols-(--options)"
		style:--options={`repeat(${Math.min(version.options.length, 4)}, minmax(0, 1fr))`}
	>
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
{/snippet}

{#if full}
	<div class="grid items-start gap-4 sm:grid-cols-2 md:grid-cols-4">
		<Field.Field>
			<HintedLabel for="variant-price" label={m.product_price()} hint={m.variant_price_hint()} />
			<QuantityInput
				id="variant-price"
				bind:value={variant.price}
				units={[{ label: m.unit_excluding_vat(), factor: 1 }]}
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
	{#if version.options.length}
		<Field.Set>
			<Field.Legend variant="label">{m.product_options()}</Field.Legend>
			{@render choices()}
		</Field.Set>
	{/if}
	<Field.Set>
		<Field.Legend variant="label">{m.variant_characteristics()}</Field.Legend>
		<div class="grid items-start gap-4 sm:grid-cols-2 md:grid-cols-4">
			{#each [m.variant_length(), m.variant_width(), m.variant_height()] as label, axis (axis)}
				<Field.Field>
					<Field.Label for={`variant-size-${axis}`} required>{label}</Field.Label>
					<QuantityInput
						id={`variant-size-${axis}`}
						required
						bind:value={variant.size[axis]}
						units={millimetres}
					/>
				</Field.Field>
			{/each}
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
		</div>
	</Field.Set>
{:else if version.options.length}
	{@render choices()}
{/if}
