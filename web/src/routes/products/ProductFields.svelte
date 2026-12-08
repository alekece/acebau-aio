<script lang="ts">
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import {
		collections,
		productCategories,
		suggestedCode,
		type Coded,
		type Product,
		type ProductVersion
	} from './example.svelte.js';

	let {
		product = $bindable(),
		version = $bindable(),
		full,
		onchange
	}: {
		product: Product;
		/** The version whose price and description are edited. */
		version: ProductVersion;
		/** Shows the fields set once the product exists too; creation asks only for the others. */
		full: boolean;
		/** Called when a choice is picked; typed fields report their changes through the form. */
		onchange: () => void;
	} = $props();
</script>

{#snippet coded(
	id: string,
	label: string,
	placeholder: string,
	list: Coded[],
	get: () => string,
	set: (value: string) => void
)}
	<!-- A new collection or category gets a code from its name, to change later in the settings. -->
	<Field.Field>
		<Field.Label for={id} required>{label}</Field.Label>
		<CreatableCombobox
			required
			{id}
			bind:value={get, (value) => (set(value), onchange())}
			options={list.map((item) => item.name)}
			{placeholder}
			oncreate={(name: string) => list.push({ name, code: suggestedCode(name) })}
		/>
	</Field.Field>
{/snippet}

<!-- On the page the fields go two by two; the dialog puts the three naming ones on one line. -->
<div class="grid items-start gap-4 {full ? 'sm:grid-cols-2' : 'sm:grid-cols-3'}">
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
		<Input
			id="product-name"
			bind:value={product.name}
			onchange={() => (product.code ||= suggestedCode(product.name))}
		/>
	</Field.Field>
	{#if full}
		<Field.Field>
			<HintedLabel for="product-code" label={m.product_code()} hint={m.product_code_hint()} />
			<Input
				id="product-code"
				class="font-mono"
				disabled={!product.name}
				bind:value={product.code}
			/>
		</Field.Field>
	{/if}
</div>
<div class="grid items-start gap-4 sm:grid-cols-2">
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
</div>
<Field.Field>
	<Field.Label for="product-description">{m.description()}</Field.Label>
	<Textarea id="product-description" bind:value={version.description} />
</Field.Field>
