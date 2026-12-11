<script lang="ts">
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import { display } from '#lib/display.svelte.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import type { components } from '#lib/api/schema.js';
	import { m } from '#lib/paraglide/messages.js';

	import { SECONDS_PER_HOUR } from './machines.js';

	let {
		model = $bindable(),
		wide = false,
		part
	}: {
		model: components['schemas']['MachineModel'];
		/** Puts three fields on a line on a large screen. */
		wide?: boolean;
		/** Shows only what names the model, or only its characteristics. */
		part?: 'identity' | 'characteristics';
	} = $props();
</script>

<!-- Short fields share a line on a wide screen; long texts take the whole line. -->
<div class="grid items-start gap-4 sm:grid-cols-2 {wide ? 'lg:grid-cols-3' : ''}">
	{#if part !== 'characteristics'}
		<Field.Field>
			<Field.Label for="model-brand" required>{m.model_brand()}</Field.Label>
			<Input id="model-brand" required bind:value={model.brand} />
		</Field.Field>
		<Field.Field>
			<Field.Label for="model-name" required>{m.model_name()}</Field.Label>
			<Input id="model-name" required bind:value={model.name} />
		</Field.Field>
	{/if}
	{#if part !== 'identity'}
		<Field.Field>
			<Field.Label for="model-power" required>{m.model_power()}</Field.Label>
			<QuantityInput
				id="model-power"
				required
				bind:value={model.power_consumption}
				preferred={display.power_unit}
				units={[
					{ name: 'W', label: 'W', factor: 1 },
					{ name: 'kW', label: 'kW', factor: 1000 }
				]}
			/>
		</Field.Field>
		<Field.Field>
			<HintedLabel
				for="model-lifetime"
				required
				label={m.model_lifetime()}
				hint={m.model_lifetime_hint()}
			/>
			<QuantityInput
				id="model-lifetime"
				required
				bind:value={model.average_lifetime}
				units={[{ label: m.unit_hour(), factor: SECONDS_PER_HOUR }]}
			/>
		</Field.Field>
		<Field.Field>
			<Field.Label for="model-maintenance">{m.model_maintenance()}</Field.Label>
			<QuantityInput
				id="model-maintenance"
				bind:value={model.maintenance_cost}
				units={[{ label: m.unit_excluding_vat_year(), factor: 1 }]}
			/>
		</Field.Field>
	{/if}
</div>
