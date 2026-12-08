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

	import {
		collections,
		productCategories,
		resellerPrice,
		suggestedCode,
		uniqueCode,
		type Coded,
		type Product,
		type ProductVersion
	} from './example.svelte.js';

	let {
		product = $bindable(),
		version = $bindable(),
		onchange,
		fill = false,
		part
	}: {
		product: Product;
		/** The version whose price and description are edited. */
		version: ProductVersion;
		/** Called when a choice is picked; typed fields report their changes through the form. */
		onchange: () => void;
		/** Lets the description grow to the height of its card, beside the 3D model. */
		fill?: boolean;
		/** Shows only the price, or only what names and describes the product, for a page laid out in cards. */
		part?: 'price' | 'identity';
	} = $props();

	const euro = euros();
</script>

{#snippet coded(
	id: string,
	label: string,
	placeholder: string,
	list: Coded[],
	get: () => string,
	set: (value: string) => void
)}
	<!-- A new collection or category gets a code from its name, for its SKUs. -->
	<Field.Field>
		<Field.Label for={id} required>{label}</Field.Label>
		<CreatableCombobox
			required
			{id}
			bind:value={get, (value) => (set(value), onchange())}
			options={list.map((item) => item.name)}
			{placeholder}
			oncreate={(name: string) => list.push({ name, code: uniqueCode(list, suggestedCode(name)) })}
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
				bind:value={version.price}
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
				bind:value={version.divider}
				units={[{ label: '÷', factor: 1 }]}
			/>
		</Field.Field>
		<!-- What resellers pay, from the price and the divider; the API calculates it. -->
		<Field.Field>
			<Field.Label for="product-reseller-price">{m.product_reseller_price()}</Field.Label>
			<ShownValue id="product-reseller-price" value={euro.format(resellerPrice(version))} />
		</Field.Field>
	</div>
{/if}
{#if part !== 'price'}
	<!-- What names the product shares a line. -->
	<div class="grid items-start gap-4 sm:grid-cols-3">
		{@render coded(
			'product-category',
			m.product_category(),
			m.product_category_choose(),
			productCategories,
			() => product.category,
			(value) => (product.category = value)
		)}
		{@render coded(
			'product-collection',
			m.product_collection(),
			m.product_collection_choose(),
			collections,
			() => product.collection,
			(value) => (product.collection = value)
		)}
		<Field.Field>
			<HintedLabel for="product-name" label={m.product_name()} hint={m.product_name_hint()} />
			<Input id="product-name" bind:value={product.name} />
		</Field.Field>
	</div>
	<Field.Field class={fill ? 'flex-1' : ''}>
		<Field.Label for="product-description">{m.description()}</Field.Label>
		<Textarea
			id="product-description"
			class={fill ? 'flex-1 resize-none' : ''}
			bind:value={version.description}
		/>
	</Field.Field>
{/if}
