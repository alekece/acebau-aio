<script lang="ts">
	import ColorInput from '#lib/components/ColorInput.svelte';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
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
		/** Lays the fields out for a page: the short ones stacked beside the description. */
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

{#snippet description(fill: boolean)}
	<Field.Field class={fill ? 'flex-1' : ''}>
		<Field.Label for="filament-description">{m.description()}</Field.Label>
		<Textarea
			id="filament-description"
			class={fill ? 'min-h-24 flex-1 resize-none' : ''}
			bind:value={filament.description}
		/>
	</Field.Field>
{/snippet}

<!-- On a page, the short fields stack beside the description, which fills their height; in a dialog they share
     lines above it. -->
{#if wide}
	<div class="grid gap-4 lg:grid-cols-3">
		<div class="flex flex-col gap-4">
			{@render brand()}
			{@render type()}
			{@render color()}
		</div>
		<div class="flex lg:col-span-2">{@render description(true)}</div>
	</div>
{:else}
	<div class="grid items-start gap-4 sm:grid-cols-2">
		{@render brand()}
		{@render type()}
		<div class="sm:col-span-2">{@render color()}</div>
		<div class="sm:col-span-2">{@render description(false)}</div>
	</div>
{/if}
