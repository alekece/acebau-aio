<script lang="ts">
	import { ApiError } from '#lib/api/errors.js';
	import ShownValue from '#lib/components/ShownValue.svelte';
	import { euros, exactly } from '#lib/format.js';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import { display } from '#lib/display.svelte.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { MICROMETRES_PER_MILLIMETRE } from '../machines/machines.js';

	import {
		previewPrice,
		type ProductVariantValue,
		type VariantForm,
		type VariantOption
	} from './products.js';

	let {
		values = $bindable(),
		form = $bindable(),
		options,
		resellerPrice,
		onchange,
		part
	}: {
		/** The value the variant takes for each option. */
		values: ProductVariantValue[];
		/** The price and characteristics. */
		form: VariantForm;
		/** The reseller price calculated by the API, or null when unavailable. */
		resellerPrice?: string | null;
		/** The options of the version the variant takes a value of. */
		options: VariantOption[];
		/** Called when a value is picked; typed fields report their changes through the form. */
		onchange: () => void;
		/** Shows only the price and options, or only the size and weight. */
		part: 'main' | 'characteristics';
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

	let priceError = $state('');

	async function editPrice(field: 'price' | 'price_including_vat', amount?: string | null) {
		const other = field === 'price' ? 'price_including_vat' : 'price';
		priceError = '';
		form[field] = amount ?? null;
		form[other] = null;
		form.editedPrice = { [field]: form[field] };
		const edit = form.editedPrice;
		if (amount == null) return;

		try {
			const preview = await previewPrice(edit);
			if (form.editedPrice === edit) form[other] = preview[other];
		} catch (error) {
			if (form.editedPrice === edit) priceError = ApiError.message(error);
		}
	}

	function checkPriceInput(event: Event & { currentTarget: HTMLDivElement }) {
		form.invalidPrice = event.currentTarget.querySelector('input:invalid') !== null;
		if (form.invalidPrice) form.editedPrice = undefined;
	}

	function valueOf(option: VariantOption) {
		return values.find((value) => value.option_id === option.id)?.value_id;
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
		class="grid items-start gap-4 sm:grid-cols-(--options)"
		style:--options={`repeat(${Math.min(options.length, 4)}, minmax(0, 1fr))`}
	>
		{#each options as option (option.id)}
			{@const chosen = option.values.find((value) => value.id === valueOf(option))}
			<Field.Field>
				<Field.Label for={`variant-option-${option.id}`} required>{option.name}</Field.Label>
				<Select.Root
					type="single"
					value={chosen ? String(chosen.id) : ''}
					onValueChange={(value: string) => pick(option, Number(value))}
				>
					<Select.Trigger id={`variant-option-${option.id}`} aria-required="true" class="w-full">
						{chosen?.name ?? m.recipe_choose()}
					</Select.Trigger>
					<Select.Content>
						{#each option.values as value (value.id)}
							<Select.Item value={String(value.id)} label={value.name} />
						{/each}
					</Select.Content>
				</Select.Root>
			</Field.Field>
		{/each}
	</div>
{/snippet}

{#if part === 'main'}
	<div
		oninput={checkPriceInput}
		class={[
			'grid items-start gap-4',
			resellerPrice !== undefined ? 'sm:grid-cols-3' : 'sm:grid-cols-2'
		]}
	>
		<Field.Field>
			<Field.Label for="variant-price">
				{m.product_price()}
			</Field.Label>
			<QuantityInput
				id="variant-price"
				bind:value={() => form.price, (value) => void editPrice('price', value)}
				units={[{ label: m.unit_excluding_vat(), factor: 1 }]}
			/>
		</Field.Field>
		<Field.Field>
			<Field.Label for="variant-price-including-vat">{m.product_price_including_vat()}</Field.Label>
			<QuantityInput
				id="variant-price-including-vat"
				bind:value={
					() => form.price_including_vat, (value) => void editPrice('price_including_vat', value)
				}
				units={[{ label: m.unit_including_vat(), factor: 1 }]}
			/>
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
	{#if form.invalidPrice}
		<Field.Error>{m.product_price_invalid()}</Field.Error>
	{:else if form.editedPrice && priceError}
		<Field.Error>{priceError}</Field.Error>
	{/if}
	{#if options.length}{@render choices()}{/if}
{:else}
	<div class="grid items-start gap-4 sm:grid-cols-2">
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
