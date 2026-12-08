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

<!-- On the page the fields go two by two; the dialog puts the three essential ones on one line. -->
<div class="grid items-start gap-4 {full ? 'sm:grid-cols-2' : 'sm:grid-cols-3'}">
	<Field.Field>
		<Field.Label for="product-name" required>{m.product_name()}</Field.Label>
		<Input id="product-name" required bind:value={product.name} />
	</Field.Field>
	{#if full}
		<Field.Field>
			<HintedLabel
				for="product-code"
				required
				label={m.product_code()}
				hint={m.product_code_hint()}
			/>
			<Input id="product-code" class="font-mono" required bind:value={product.code} />
		</Field.Field>
	{/if}
	<Field.Field>
		<Field.Label for="product-collection" required>{m.product_collection()}</Field.Label>
		<CreatableCombobox
			required
			id="product-collection"
			bind:value={() => product.collection, (value) => ((product.collection = value), onchange())}
			options={collections}
			placeholder={m.product_collection_choose()}
			oncreate={(name: string) => collections.push(name)}
		/>
	</Field.Field>
	<Field.Field>
		<Field.Label for="product-category" required>{m.product_category()}</Field.Label>
		<CreatableCombobox
			required
			id="product-category"
			bind:value={() => product.category, (value) => ((product.category = value), onchange())}
			options={productCategories}
			placeholder={m.product_category_choose()}
			oncreate={(name: string) => productCategories.push(name)}
		/>
	</Field.Field>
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
