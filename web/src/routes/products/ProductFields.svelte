<script lang="ts">
	import ShownValue from '#lib/components/ShownValue.svelte';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
	import { display } from '#lib/display.svelte.js';
	import { euros, exactly } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';

	import { timeUnits, type Environment } from '../machines/machines.js';
	import { resellerPrice } from './example.svelte.js';
	import type { ProductForm } from './products.js';

	let {
		form = $bindable(),
		categories,
		collections,
		environments,
		labourCost,
		onchange,
		fill = false,
		part
	}: {
		form: ProductForm;
		/** The names of the product categories; a new one joins them once the product is saved. */
		categories: string[];
		/** The names of the collections; a new one joins them once the product is saved. */
		collections: string[];
		/** The environments a version can be made in; with only one, it shows without a choice. */
		environments: Environment[];
		/** What the version's labour costs, as the API calculated it; left out, it does not show. */
		labourCost?: string | null;
		/**
		 * Called when a category, collection or environment is picked; typed fields report their changes through the
		 * form.
		 */
		onchange: (field: 'category' | 'collection' | 'environment_id') => void;
		/** Lets the description grow to the height of its card. */
		fill?: boolean;
		/** Shows only the price and where and how long a variant takes to make, or only what names and describes it. */
		part?: 'price' | 'identity';
	} = $props();

	const euro = euros();
	// With no environment yet, a new product is made in the only one.
	const environment = $derived(
		environments.find((item) => item.id === form.environment_id) ??
			(environments.length === 1 ? environments[0] : undefined)
	);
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
			<Field.Label for="product-divider" required hint={m.product_divider_hint()}>
				{m.product_divider()}
			</Field.Label>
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
	<!-- Where and how long a variant takes to make. -->
	<div class="grid items-start gap-4 sm:grid-cols-3">
		<Field.Field>
			<Field.Label for="product-labour-time" required hint={m.product_labour_time_hint()}>
				{m.product_labour_time()}
			</Field.Label>
			<QuantityInput
				id="product-labour-time"
				required
				bind:value={form.labour_time}
				preferred={display.duration_unit}
				units={timeUnits()}
			/>
		</Field.Field>
		<Field.Field>
			<Field.Label for="product-environment" required hint={m.product_environment_hint()}>
				{m.product_environment()}
			</Field.Label>
			{#if environments.length > 1}
				<Select.Root
					type="single"
					value={form.environment_id === null ? '' : String(form.environment_id)}
					onValueChange={(picked) => {
						form.environment_id = Number(picked);
						onchange('environment_id');
					}}
				>
					<Select.Trigger id="product-environment" aria-required="true" class="w-full">
						{environment?.name ?? m.recipe_choose()}
					</Select.Trigger>
					<Select.Content>
						{#each environments as item (item.id)}
							<Select.Item value={String(item.id)} label={item.name} />
						{/each}
					</Select.Content>
				</Select.Root>
			{:else}
				<ShownValue id="product-environment" value={environment?.name ?? ''} />
			{/if}
		</Field.Field>
		{#if labourCost !== undefined}
			<Field.Field>
				<Field.Label for="product-labour-cost">{m.product_labour_cost()}</Field.Label>
				<ShownValue
					id="product-labour-cost"
					value={labourCost === null ? '—' : exactly(euro, labourCost)}
				/>
			</Field.Field>
		{/if}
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
			<Field.Label for="product-name" hint={m.product_name_hint()}>{m.product_name()}</Field.Label>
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
