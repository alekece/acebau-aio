<script lang="ts">
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import { display } from '#lib/display.svelte.js';
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import type { ProductVersion, Variant } from './example.svelte.js';

	let {
		variant = $bindable(),
		version,
		full,
		onchange,
		part
	}: {
		variant: Variant;
		/** The version whose options the variant combines. */
		version: ProductVersion;
		/** Shows the price and characteristics too, not only the options. */
		full: boolean;
		/** Called when an option is picked; typed fields report their changes through the form. */
		onchange: () => void;
		/** Shows only the price, labour and options, or only the size and weight. */
		part?: 'main' | 'characteristics';
	} = $props();

	const millimetres = [
		{ name: 'cm', label: 'cm', factor: 10 },
		{ name: 'mm', label: 'mm', factor: 1 }
	];

	/** Whether picking the value would give the variant the same options as another one. */
	function taken(name: string, value: string) {
		const options = { ...variant.options, [name]: value };

		return version.variants.some(
			(other) =>
				other !== variant &&
				version.options.every((option) => other.options[option.name] === options[option.name])
		);
	}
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
						{#each option.values as value (value)}
							<Select.Item {value} label={value} disabled={taken(option.name, value)} />
						{/each}
					</Select.Content>
				</Select.Root>
			</Field.Field>
		{/each}
	</div>
{/snippet}

{#if full}
	{#if part !== 'characteristics'}
		<div class="grid items-start gap-4 sm:grid-cols-2">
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
					preferred={display.duration_unit}
					units={[
						{ name: 'min', label: m.unit_minute(), factor: 1 },
						{ name: 'h', label: m.unit_hour(), factor: 60 }
					]}
				/>
			</Field.Field>
		</div>
		{#if version.options.length}{@render choices()}{/if}
	{/if}
	{#if part !== 'main'}
		<div class="grid items-start gap-4 sm:grid-cols-2">
			{#each [m.variant_length(), m.variant_width(), m.variant_height()] as label, axis (axis)}
				<Field.Field>
					<Field.Label for={`variant-size-${axis}`}>{label}</Field.Label>
					<QuantityInput
						id={`variant-size-${axis}`}
						bind:value={variant.size[axis]}
						units={millimetres}
						preferred={display.length_unit}
					/>
				</Field.Field>
			{/each}
			<Field.Field>
				<Field.Label for="variant-weight">{m.variant_weight()}</Field.Label>
				<QuantityInput
					id="variant-weight"
					bind:value={variant.weight}
					preferred={display.mass_unit}
					units={[
						{ name: 'g', label: 'g', factor: 1 },
						{ name: 'kg', label: 'kg', factor: 1000 }
					]}
				/>
			</Field.Field>
		</div>
	{/if}
{:else if version.options.length}
	{@render choices()}
{/if}
