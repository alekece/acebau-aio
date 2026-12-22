<script lang="ts">
	import ColorInput from '#lib/components/ColorInput.svelte';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import type { FilamentChoices, FilamentField, FilamentForm } from './filaments.js';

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

	const colourNames = $derived([...new Set(choices.colours.map((colour) => colour.name))]);

	/** Takes a known colour with the shade it already shows. */
	function chooseColour(name: string) {
		if (name === filament.colour) return;

		const shade = choices.colours.find((colour) => colour.name === name)?.shade ?? filament.shade;
		const changed: FilamentField[] = shade === filament.shade ? ['colour'] : ['colour', 'shade'];

		filament.colour = name;
		filament.shade = shade;
		onchange(...changed);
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
	<Field.Field class="min-w-0 sm:col-span-2 @min-[42rem]:col-span-1">
		<Field.Label for="filament-colour" required>{m.filament_color()}</Field.Label>
		<div class="flex gap-2">
			<div class="min-w-0 flex-1">
				<CreatableCombobox
					required
					id="filament-colour"
					wrap
					bind:value={() => filament.colour, chooseColour}
					options={colourNames}
					placeholder={m.recipe_choose()}
					oncreate={(name: string) => choices.colours.push({ name, shade: filament.shade })}
				/>
			</div>
			<ColorInput
				id="filament-shade"
				label={m.filament_swatch()}
				bind:value={filament.shade}
				onchange={() => onchange('shade')}
			/>
		</div>
	</Field.Field>
{/snippet}

{#snippet note()}
	<Field.Field class="col-span-full">
		<Field.Label for="filament-note">{m.note()}</Field.Label>
		<Input id="filament-note" bind:value={filament.note} />
	</Field.Field>
{/snippet}

<div class="@container">
	<div class="grid items-start gap-4 sm:grid-cols-2 @min-[42rem]:grid-cols-[1fr_1fr_1.2fr]">
		{@render brand()}
		{@render kind()}
		{@render colour()}
		{@render note()}
	</div>
</div>
