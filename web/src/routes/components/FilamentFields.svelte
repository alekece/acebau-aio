<script lang="ts">
	import ColorInput from '#lib/components/ColorInput.svelte';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import { filaments, type Filament } from './example.svelte.js';

	let {
		filament = $bindable(),
		onchange
	}: {
		filament: Filament;
		/** Called when a choice is picked; typed fields report their changes through the form. */
		onchange?: () => void;
	} = $props();

	// Brands, types and colours already used, to pick again rather than retype.
	const known = (field: 'brand' | 'type' | 'color') =>
		[...new Set(filaments.map((item) => item[field]).filter(Boolean))].toSorted((left, right) =>
			left.localeCompare(right)
		);

	/** Takes a known colour with the swatch it already has. */
	function chooseColor(color: string) {
		filament.color = color;
		filament.swatch =
			filaments.find((item) => item !== filament && item.color === color)?.swatch ??
			filament.swatch;
		onchange?.();
	}
</script>

{#snippet brand()}
	<Field.Field>
		<Field.Label for="filament-brand" required>{m.filament_brand()}</Field.Label>
		<CreatableCombobox
			required
			id="filament-brand"
			bind:value={() => filament.brand, (value) => ((filament.brand = value), onchange?.())}
			options={known('brand')}
			placeholder={m.recipe_choose()}
			oncreate={() => {}}
		/>
	</Field.Field>
{/snippet}

{#snippet type()}
	<Field.Field>
		<Field.Label for="filament-type" required>{m.filament_type()}</Field.Label>
		<CreatableCombobox
			required
			id="filament-type"
			bind:value={() => filament.type, (value) => ((filament.type = value), onchange?.())}
			options={known('type')}
			placeholder={m.recipe_choose()}
			oncreate={() => {}}
		/>
	</Field.Field>
{/snippet}

{#snippet color()}
	<Field.Field>
		<Field.Label for="filament-color" required>{m.filament_color()}</Field.Label>
		<div class="flex gap-2">
			<div class="min-w-0 flex-1">
				<CreatableCombobox
					required
					id="filament-color"
					bind:value={() => filament.color, chooseColor}
					options={known('color')}
					placeholder={m.recipe_choose()}
					oncreate={() => {}}
				/>
			</div>
			<ColorInput label={m.filament_swatch()} bind:value={filament.swatch} />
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
	{@render type()}
	{@render color()}
	{@render note()}
</div>
