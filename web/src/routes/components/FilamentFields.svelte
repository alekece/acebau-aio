<script lang="ts">
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import { filaments, type Filament } from './example.svelte.js';

	let {
		filament = $bindable(),
		wide = false,
		onchange
	}: {
		filament: Filament;
		/** Called when a choice is picked; typed fields report their changes through the form. */
		onchange?: () => void;
		/** Puts the short fields side by side, on a page rather than a dialog. */
		wide?: boolean;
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

<!-- Short fields share a line on a wide screen; long texts take the whole line. -->
<div class="grid items-start gap-4 sm:grid-cols-2 {wide ? 'lg:grid-cols-3' : ''}">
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
	<Field.Field class={wide ? '' : 'sm:col-span-2'}>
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
			<Input
				type="color"
				class="w-12 shrink-0 cursor-pointer p-1"
				aria-label={m.filament_swatch()}
				bind:value={filament.swatch}
			/>
		</div>
	</Field.Field>
	<Field.Field class="sm:col-span-2 {wide ? 'lg:col-span-3' : ''}">
		<Field.Label for="filament-description">{m.description()}</Field.Label>
		<Textarea id="filament-description" bind:value={filament.description} />
	</Field.Field>
</div>
