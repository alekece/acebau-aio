<script lang="ts">
	import ShownValue from '#lib/components/ShownValue.svelte';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
	import { euros } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';

	import { resellerPrice } from './example.svelte.js';
	import type { ProductForm } from './products.js';

	let {
		form = $bindable(),
		categories,
		collections,
		onchange,
		fill = false,
		part
	}: {
		form: ProductForm;
		/** The names of the product categories; a new one joins them once the product is saved. */
		categories: string[];
		/** The names of the collections; a new one joins them once the product is saved. */
		collections: string[];
		/** Called when a category or collection is picked; typed fields report their changes through the form. */
		onchange: (field: 'category' | 'collection') => void;
		/** Lets the description grow to the height of its card. */
		fill?: boolean;
		/** Shows only the price, or only what names and describes the product. */
		part?: 'price' | 'identity';
	} = $props();

	const euro = euros();
</script>

{#snippet vocabulary(
	field: 'category' | 'collection',
	id: string,
	label: string,
	placeholder: string,
	list: string[],
	get: () => string,
	set: (value: string) => void
)}
	<!-- A new collection or category gets a code from its name, for its SKUs, when the product is saved. -->
	<Field.Field>
		<Field.Label for={id} required>{label}</Field.Label>
		<CreatableCombobox
			required
			{id}
			bind:value={get, (value) => (set(value), onchange(field))}
			options={list}
			{placeholder}
			oncreate={(name: string) => list.push(name)}
		/>
	</Field.Field>
{/snippet}

{#if part !== 'identity'}
	<div class="grid items-start gap-4 sm:grid-cols-3">
		<Field.Field>
			<Field.Label for="product-price" required>{m.product_price()}</Field.Label>
			<QuantityInput
				id="product-price"
				required
				bind:value={form.price}
				units={[{ label: m.unit_excluding_vat(), factor: 1 }]}
			/>
		</Field.Field>
		<Field.Field>
			<HintedLabel
				for="product-divider"
				required
				label={m.product_divider()}
				hint={m.product_divider_hint()}
			/>
			<QuantityInput
				id="product-divider"
				required
				bind:value={form.divider}
				units={[{ label: '÷', factor: 1 }]}
			/>
		</Field.Field>
		<!-- What resellers pay, from the price and the divider; the API will calculate it. -->
		<Field.Field>
			<Field.Label for="product-reseller-price">{m.product_reseller_price()}</Field.Label>
			<ShownValue
				id="product-reseller-price"
				value={euro.format(resellerPrice({ price: form.price, divider: form.divider }))}
			/>
		</Field.Field>
	</div>
{/if}
{#if part !== 'price'}
	<!-- What names the product shares a line. -->
	<div class="grid items-start gap-4 sm:grid-cols-3">
		{@render vocabulary(
			'category',
			'product-category',
			m.product_category(),
			m.product_category_choose(),
			categories,
			() => form.category,
			(value) => (form.category = value)
		)}
		{@render vocabulary(
			'collection',
			'product-collection',
			m.product_collection(),
			m.product_collection_choose(),
			collections,
			() => form.collection,
			(value) => (form.collection = value)
		)}
		<Field.Field>
			<HintedLabel for="product-name" label={m.product_name()} hint={m.product_name_hint()} />
			<Input id="product-name" bind:value={form.name} />
		</Field.Field>
	</div>
	<Field.Field class={fill ? 'flex-1' : ''}>
		<Field.Label for="product-description">{m.description()}</Field.Label>
		<Textarea
			id="product-description"
			class={fill ? 'flex-1 resize-none' : ''}
			bind:value={form.description}
		/>
	</Field.Field>
{/if}
