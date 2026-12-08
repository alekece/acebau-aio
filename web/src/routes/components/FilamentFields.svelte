<script lang="ts">
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import type { Filament } from './example.svelte.js';

	let {
		filament = $bindable(),
		wide = false
	}: {
		filament: Filament;
		/** Puts the short fields side by side, on a page rather than a dialog. */
		wide?: boolean;
	} = $props();
</script>

<!-- Short fields share a line on a wide screen; long texts take the whole line. -->
<div class="grid items-start gap-4 sm:grid-cols-2 {wide ? 'lg:grid-cols-3' : ''}">
	<Field.Field>
		<Field.Label for="filament-brand" required>{m.filament_brand()}</Field.Label>
		<Input id="filament-brand" required bind:value={filament.brand} />
	</Field.Field>
	<Field.Field>
		<Field.Label for="filament-type" required>{m.filament_type()}</Field.Label>
		<Input id="filament-type" required bind:value={filament.type} />
	</Field.Field>
	<Field.Field class={wide ? '' : 'sm:col-span-2'}>
		<Field.Label for="filament-color" required>{m.filament_color()}</Field.Label>
		<div class="flex gap-2">
			<Input id="filament-color" required bind:value={filament.color} />
			<Input
				type="color"
				class="w-12 shrink-0 cursor-pointer p-1"
				aria-label={m.filament_swatch()}
				bind:value={filament.swatch}
			/>
		</div>
	</Field.Field>
	<Field.Field class="sm:col-span-2 lg:col-span-3">
		<Field.Label for="filament-description">{m.description()}</Field.Label>
		<Textarea id="filament-description" bind:value={filament.description} />
	</Field.Field>
</div>
