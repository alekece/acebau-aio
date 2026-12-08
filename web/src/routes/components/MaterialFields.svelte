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
		/** Puts the short fields on one line on a large screen, for a page rather than a dialog. */
		wide?: boolean;
	} = $props();
</script>

<!-- Short fields share a line on a wide screen; long texts take the whole line. -->
<div class="grid items-start gap-4 sm:grid-cols-2 {wide ? 'lg:grid-cols-3' : ''}">
	<Field.Field class="sm:col-span-2 {wide ? 'lg:col-span-1' : ''}">
		<Field.Label for="material-name" required>{m.material_name()}</Field.Label>
		<Input id="material-name" required bind:value={material.name} />
	</Field.Field>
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
	<Field.Field class="sm:col-span-2 {wide ? 'lg:col-span-3' : ''}">
		<Field.Label for="material-description">{m.description()}</Field.Label>
		<Textarea id="material-description" bind:value={material.description} />
	</Field.Field>
</div>
