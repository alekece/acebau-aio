<script lang="ts">
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import type { Model } from './example.svelte.js';

	let {
		model = $bindable(),
		full,
		wide = false,
		part
	}: {
		model: Model;
		/** Shows the optional fields too; creation asks only for the essential ones. */
		full: boolean;
		/** Puts three fields on a line on a large screen, for a page rather than a dialog. */
		wide?: boolean;
		/** Shows only what names the model, or only its characteristics, for a page laid out in cards. */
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
				bind:value={model.power}
				units={[
					{ label: 'W', factor: 1 },
					{ label: 'kW', factor: 1000 }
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
				bind:value={model.lifetime}
				units={[{ label: m.unit_hour(), factor: 1 }]}
			/>
		</Field.Field>
		{#if full}
			<Field.Field>
				<Field.Label for="model-maintenance">{m.model_maintenance()}</Field.Label>
				<QuantityInput
					id="model-maintenance"
					bind:value={model.maintenance}
					units={[{ label: m.unit_excluding_vat_year(), factor: 1 }]}
				/>
			</Field.Field>
		{/if}
	{/if}
</div>
