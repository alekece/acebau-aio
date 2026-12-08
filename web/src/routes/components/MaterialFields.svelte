<script lang="ts">
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import { categories, units, type Material, type Unit } from './example.svelte.js';

	let {
		material = $bindable(),
		onchange,
		wide = false
	}: {
		material: Material;
		/** Called when a choice is picked; typed fields report their changes through the form. */
		onchange: () => void;
		/** Lays the fields out for a page: the short ones stacked beside the description. */
		wide?: boolean;
	} = $props();
</script>

{#snippet name()}
	<Field.Field>
		<Field.Label for="material-name" required>{m.material_name()}</Field.Label>
		<Input id="material-name" required bind:value={material.name} />
	</Field.Field>
{/snippet}

{#snippet category()}
	<Field.Field>
		<Field.Label for="material-category" required>{m.material_category()}</Field.Label>
		<CreatableCombobox
			required
			id="material-category"
			bind:value={() => material.category, (value) => ((material.category = value), onchange())}
			options={categories}
			placeholder={m.material_category_choose()}
			oncreate={(name: string) => categories.push(name)}
		/>
	</Field.Field>
{/snippet}

{#snippet unit()}
	<Field.Field>
		<HintedLabel
			for="material-unit"
			required
			label={m.material_unit()}
			hint={m.material_unit_hint()}
		/>
		<Select.Root
			type="single"
			value={material.unit}
			onValueChange={(value: string) => ((material.unit = value as Unit), onchange())}
		>
			<Select.Trigger id="material-unit" aria-required="true" class="w-full">
				{units[material.unit].label()}
			</Select.Trigger>
			<Select.Content>
				{#each Object.entries(units) as [key, unit] (key)}
					<Select.Item value={key} label={unit.label()} />
				{/each}
			</Select.Content>
		</Select.Root>
	</Field.Field>
{/snippet}

{#snippet description(fill: boolean)}
	<Field.Field class={fill ? 'flex-1' : ''}>
		<Field.Label for="material-description">{m.description()}</Field.Label>
		<Textarea
			id="material-description"
			class={fill ? 'min-h-24 flex-1 resize-none' : ''}
			bind:value={material.description}
		/>
	</Field.Field>
{/snippet}

<!-- On a page, the short fields stack beside the description, which fills their height; in a dialog they share
     lines above it. -->
{#if wide}
	<div class="grid gap-4 lg:grid-cols-3">
		<div class="flex flex-col gap-4">
			{@render name()}
			{@render category()}
			{@render unit()}
		</div>
		<div class="flex lg:col-span-2">{@render description(true)}</div>
	</div>
{:else}
	<div class="grid items-start gap-4 sm:grid-cols-2">
		<div class="sm:col-span-2">{@render name()}</div>
		{@render category()}
		{@render unit()}
		<div class="sm:col-span-2">{@render description(false)}</div>
	</div>
{/if}
