<script lang="ts">
	import ColorInput from '#lib/components/ColorInput.svelte';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import { rgbToShade, shadeToRgb } from '../settings/referentials.js';
	import {
		colourAttribute,
		type FilamentChoices,
		type FilamentField,
		type FilamentForm
	} from './filaments.js';

	let {
		filament = $bindable(),
		choices = $bindable(),
		onchange
	}: {
		filament: FilamentForm;
		/** What the fields pick from; a brand, kind or colour typed anew is added. */
		choices: FilamentChoices;
		/** Called with the fields a pick changed; typed fields report their changes through the form. */
		onchange: (...fields: FilamentField[]) => void;
	} = $props();

	const attribute = $derived(colourAttribute(filament, choices));
	const attributeName = $derived(choices.attributes.find((item) => item.id === attribute)?.name);
	const colours = $derived(choices.colours.filter((colour) => colour.referentialId === attribute));

	/** Takes a colour of the attribute, with its shade. */
	function chooseColour(name: string) {
		if (name === filament.colour) return;

		filament.colour = name;
		filament.shade = colours.find((colour) => colour.name === name)?.shade ?? filament.shade;
		onchange('colour');
	}

	/** Takes the values of another colour attribute, until one of them is picked. */
	function chooseAttribute(id: number) {
		if (id === attribute) return;

		filament.attribute = id;
		filament.colour = '';
	}
</script>

{#snippet brand()}
	<Field.Field>
		<Field.Label for="filament-brand" required>{m.filament_brand()}</Field.Label>
		<CreatableCombobox
			required
			id="filament-brand"
			bind:value={() => filament.brand, (value) => ((filament.brand = value), onchange('brand'))}
			options={choices.brands}
			placeholder={m.recipe_choose()}
			oncreate={(name: string) => choices.brands.push(name)}
		/>
	</Field.Field>
{/snippet}

{#snippet kind()}
	<Field.Field>
		<Field.Label for="filament-kind" required>{m.filament_type()}</Field.Label>
		<CreatableCombobox
			required
			id="filament-kind"
			bind:value={() => filament.kind, (value) => ((filament.kind = value), onchange('kind'))}
			options={choices.kinds}
			placeholder={m.recipe_choose()}
			oncreate={(name: string) => choices.kinds.push(name)}
		/>
	</Field.Field>
{/snippet}

{#snippet colour()}
	<Field.Field>
		<Field.Label
			for="filament-colour"
			required
			hint={attribute === null ? m.filament_color_attribute_missing() : undefined}
		>
			{m.filament_color()}
		</Field.Label>
		{#if choices.attributes.length > 1}
			<Select.Root
				type="single"
				value={String(attribute)}
				onValueChange={(value: string) => chooseAttribute(Number(value))}
			>
				<Select.Trigger
					id="filament-attribute"
					class="w-full"
					aria-label={m.filament_color_attribute()}
				>
					{attributeName}
				</Select.Trigger>
				<Select.Content>
					{#each choices.attributes as item (item.id)}
						<Select.Item value={String(item.id)} label={item.name}>{item.name}</Select.Item>
					{/each}
				</Select.Content>
			</Select.Root>
		{/if}
		<div class="flex gap-2">
			<div class="min-w-0 flex-1">
				<CreatableCombobox
					required
					id="filament-colour"
					bind:value={() => filament.colour, chooseColour}
					options={colours.map((colour) => colour.name)}
					placeholder={m.recipe_choose()}
					oncreate={attribute === null
						? undefined
						: (name: string) =>
								choices.colours.push({ referentialId: attribute, name, shade: filament.shade })}
				/>
			</div>
			<!-- The shade is the colour value's; it saves once picked, not at each colour crossed on the way. -->
			<ColorInput
				id="filament-shade"
				label={m.filament_swatch()}
				bind:value={() => shadeToRgb(filament.shade), (rgb) => (filament.shade = rgbToShade(rgb))}
			/>
		</div>
	</Field.Field>
{/snippet}

{#snippet note()}
	<Field.Field>
		<Field.Label for="filament-note">{m.note()}</Field.Label>
		<Input id="filament-note" bind:value={filament.note} />
	</Field.Field>
{/snippet}

<!-- Short fields share lines, two to a line. -->
<div class="grid items-start gap-4 sm:grid-cols-2">
	{@render brand()}
	{@render kind()}
	{@render colour()}
	{@render note()}
</div>
