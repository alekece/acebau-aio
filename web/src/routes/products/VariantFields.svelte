<script lang="ts">
	import { Button } from '#lib/components/ui/button/index.js';
	import SuggestedPriceFigure from './SuggestedPriceFigure.svelte';
	import ChoiceBadge from '#lib/components/ChoiceBadge.svelte';
	import SwatchDot from '#lib/components/SwatchDot.svelte';
	import ShownValue from '#lib/components/ShownValue.svelte';
	import { euros, exactly } from '#lib/format.js';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import { display } from '#lib/display.svelte.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { MICROMETRES_PER_MILLIMETRE } from '../machines/machines.js';

	import {
		publicPriceIncludingVat,
		type ProductVariantValue,
		type SuggestedPrice,
		type VariantForm,
		type VariantOption
	} from './products.js';

	let {
		values = $bindable(),
		form = $bindable(),
		options,
		siblings = [],
		resellerPrice,
		suggestion,
		onpriceapply,
		onchange,
		part
	}: {
		/** The value the variant takes for each option. */
		values: ProductVariantValue[];
		/** The price and characteristics. */
		form: VariantForm;
		/** The reseller price calculated by the API, or null when unavailable. */
		resellerPrice?: string | null;
		/** The exact HT price that can deliberately replace the public price. */
		suggestion?: SuggestedPrice;
		/** Saves a deliberate price change for an existing variant. */
		onpriceapply?: () => void;
		/** The options of the version the variant takes a value of. */
		options: VariantOption[];
		/** Option combinations already taken by other variants of this version. */
		siblings?: ProductVariantValue[][];
		/** Called when a value is picked; typed fields report their changes through the form. */
		onchange: () => void;
		/** Groups prices and options on creation and separates them on the variant page. */
		part: 'main' | 'options' | 'price' | 'characteristics';
	} = $props();

	const euro = euros();
	const lengths = [
		{ name: 'cm', label: 'cm', factor: 10 * MICROMETRES_PER_MILLIMETRE },
		{ name: 'mm', label: 'mm', factor: MICROMETRES_PER_MILLIMETRE }
	];
	const sizes = [
		{ field: 'length', label: m.variant_length },
		{ field: 'width', label: m.variant_width },
		{ field: 'height', label: m.variant_height }
	] as const;

	function applySuggestedPrice(price: string) {
		form.price = price;
		form.invalidPrice = false;
		onpriceapply?.();
	}

	function valueOf(option: VariantOption) {
		return values.find((value) => value.option_id === option.id)?.value_id;
	}

	// A value can be shared across sizes or colours. Only a complete, identical combination is taken.
	function taken(option: VariantOption, value: number) {
		return siblings.some((combination) =>
			options.every((other) =>
				combination.some(
					(item) =>
						item.option_id === other.id &&
						item.value_id === (option.id === other.id ? value : valueOf(other))
				)
			)
		);
	}

	function pick(option: VariantOption, value: number) {
		values = [
			...values.filter((item) => item.option_id !== option.id),
			{ option_id: option.id, value_id: value }
		];
		onchange();
	}
</script>

{#snippet choices()}
	<!-- The options share the line, however many the version has. -->
	<div
		class={part === 'options'
			? 'flex max-w-full flex-wrap gap-2'
			: 'grid items-start gap-4 sm:grid-cols-(--options)'}
		style:--options={`repeat(${Math.min(options.length, 4)}, minmax(0, 1fr))`}
	>
		{#each options as option (option.id)}
			{const chosen = $derived(option.values.find((value) => value.id === valueOf(option)))}
			<Field.Field class={part === 'options' ? 'w-auto max-w-full' : ''}>
				{#if part !== 'options'}
					<Field.Label for={`variant-option-${option.id}`} required>{option.name}</Field.Label>{/if}
				<Select.Root
					type="single"
					value={chosen ? String(chosen.id) : ''}
					onValueChange={(value: string) => pick(option, Number(value))}
				>
					<Select.Trigger
						id={`variant-option-${option.id}`}
						aria-required="true"
						aria-label={option.name}
						size={part === 'options' ? 'badge' : 'default'}
						class={part === 'options' ? undefined : 'w-full'}
					>
						{#if part === 'options'}
							<ChoiceBadge>
								{#if chosen?.shade}<SwatchDot color={chosen.shade} />{/if}
								<span class="truncate">{option.name} · {chosen?.name ?? m.recipe_choose()}</span>
							</ChoiceBadge>
						{:else}
							{#if chosen?.shade}<SwatchDot color={chosen.shade} />{/if}
							<span class="truncate">{chosen?.name ?? m.recipe_choose()}</span>
						{/if}
					</Select.Trigger>
					<Select.Content>
						{#each option.values as value (value.id)}
							{const used = $derived(value.id !== chosen?.id && taken(option, value.id))}
							<Select.Item value={String(value.id)} label={value.name} disabled={used}>
								{#if value.shade}<SwatchDot color={value.shade} />{/if}{value.name}
								{#if used}<span class="ml-auto pl-2 text-xs">{m.variant_value_used()}</span>{/if}
							</Select.Item>
						{/each}
					</Select.Content>
				</Select.Root>
			</Field.Field>
		{/each}
	</div>
{/snippet}

{#if part === 'options'}
	{#if options.length}{@render choices()}{/if}
{:else if part === 'main' || part === 'price'}
	<div class="grid grid-cols-2 items-start gap-3">
		<Field.Field
			class="col-span-2"
			oninput={(event: Event) => {
				if (event.target instanceof HTMLInputElement)
					form.invalidPrice = event.target.validity.badInput;
			}}
		>
			<Field.Label for="variant-price">
				{m.product_public_price()}
			</Field.Label>
			<div class="flex flex-wrap gap-2">
				<div class="min-w-24 flex-1">
					<QuantityInput
						id="variant-price"
						bind:value={form.price}
						units={[{ label: m.unit_excluding_vat(), factor: 1 }]}
					/>
				</div>
				{#if suggestion && part === 'price'}
					<SuggestedPriceFigure {suggestion} onapply={applySuggestedPrice} />
				{:else if suggestion?.status === 'available'}
					{const suggestedPrice = $derived(suggestion.price)}
					<Button
						type="button"
						variant="outline"
						class="self-start text-xs"
						onclick={() => applySuggestedPrice(suggestedPrice)}
					>
						{m.product_use_suggested_price()}
					</Button>
				{/if}
			</div>
			{#if form.invalidPrice}<Field.Error>{m.product_price_invalid()}</Field.Error>{/if}
		</Field.Field>
		<Field.Field class={part === 'main' ? 'col-span-2' : ''}>
			<Field.Label for="variant-price-including-vat">{m.product_price_including_vat()}</Field.Label>
			<ShownValue id="variant-price-including-vat" value={publicPriceIncludingVat(form.price)} />
		</Field.Field>
		{#if resellerPrice !== undefined}
			<Field.Field>
				<Field.Label for="variant-reseller-price">{m.product_reseller_price()}</Field.Label>
				<ShownValue
					id="variant-reseller-price"
					value={resellerPrice === null ? '—' : exactly(euro, resellerPrice)}
				/>
			</Field.Field>
		{/if}
	</div>
	{#if part === 'main' && options.length}{@render choices()}{/if}
{:else}
	<div class="grid grid-cols-2 items-start gap-3">
		{#each sizes as size (size.field)}
			<Field.Field>
				<Field.Label for={`variant-${size.field}`}>{size.label()}</Field.Label>
				<QuantityInput
					id={`variant-${size.field}`}
					bind:value={form[size.field]}
					units={lengths}
					preferred={display.length_unit}
				/>
			</Field.Field>
		{/each}
		<Field.Field>
			<Field.Label for="variant-weight">{m.variant_weight()}</Field.Label>
			<QuantityInput
				id="variant-weight"
				bind:value={form.weight}
				preferred={display.mass_unit}
				units={[
					{ name: 'g', label: 'g', factor: 1 },
					{ name: 'kg', label: 'kg', factor: 1000 }
				]}
			/>
		</Field.Field>
	</div>
{/if}
