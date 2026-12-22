<script lang="ts">
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import { units } from './example.svelte.js';
	import { kinds, type MaterialForm, type MaterialKind } from './materials.js';

	let {
		material = $bindable(),
		categories = $bindable(),
		onchange
	}: {
		material: MaterialForm;
		/** The names of the existing categories; one created here is added. Without them, the category is not shown. */
		categories?: string[];
		/** Called with the field when a choice is picked; typed fields report their changes through the form. */
		onchange: (field: 'unit' | 'kind' | 'category') => void;
	} = $props();
</script>

{#snippet name()}
	<Field.Field class={categories ? undefined : 'col-span-full'}>
		<Field.Label for="material-name" required>{m.material_name()}</Field.Label>
		<Input id="material-name" required bind:value={material.name} />
	</Field.Field>
{/snippet}

{#snippet unit()}
	<Field.Field>
		<Field.Label for="material-unit" required hint={m.material_unit_hint()}>
			{m.material_unit()}
		</Field.Label>
		<Select.Root
			type="single"
			value={material.unit}
			onValueChange={(value: string) => (
				(material.unit = value as MaterialForm['unit']),
				onchange('unit')
			)}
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

{#snippet kind()}
	<Field.Field>
		<Field.Label for="material-kind" required>{m.material_kind()}</Field.Label>
		<Select.Root
			type="single"
			value={material.kind}
			onValueChange={(value: string) => ((material.kind = value as MaterialKind), onchange('kind'))}
		>
			<Select.Trigger id="material-kind" aria-required="true" class="w-full">
				{kinds[material.kind]()}
			</Select.Trigger>
			<Select.Content>
				{#each Object.entries(kinds) as [key, label] (key)}
					<Select.Item value={key} label={label()} />
				{/each}
			</Select.Content>
		</Select.Root>
	</Field.Field>
{/snippet}

{#snippet category()}
	<Field.Field>
		<Field.Label for="material-category">{m.material_category()}</Field.Label>
		<CreatableCombobox
			id="material-category"
			bind:value={
				() => material.category, (value) => ((material.category = value), onchange('category'))
			}
			options={categories ?? []}
			placeholder={m.material_category_choose()}
			oncreate={(name: string) => categories?.push(name)}
		/>
	</Field.Field>
{/snippet}

{#snippet note()}
	<Field.Field class="col-span-full">
		<Field.Label for="material-note">{m.note()}</Field.Label>
		<Input id="material-note" bind:value={material.note} />
	</Field.Field>
{/snippet}

<div class="@container">
	<div class="grid items-start gap-4 sm:grid-cols-2 @min-[48rem]:grid-cols-4">
		{@render name()}
		{@render unit()}
		{@render kind()}
		{#if categories}
			{@render category()}
		{/if}
		{@render note()}
	</div>
</div>
