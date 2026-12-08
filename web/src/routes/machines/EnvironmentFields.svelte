<script lang="ts">
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import type { Environment } from './example.svelte.js';

	let {
		environment = $bindable(),
		full,
		wide = false
	}: {
		environment: Environment;
		/** Shows the optional fields too; creation asks only for the essential ones. */
		full: boolean;
		/** Puts three fields on a line on a large screen, for a page rather than a dialog. */
		wide?: boolean;
	} = $props();
</script>

<!-- Short fields share a line on a wide screen; long texts take the whole line. -->
<div class="grid items-start gap-4 sm:grid-cols-2 {wide ? 'lg:grid-cols-3' : ''}">
	<Field.Field>
		<Field.Label for="environment-name" required>{m.environment_name()}</Field.Label>
		<Input id="environment-name" required bind:value={environment.name} />
	</Field.Field>
	<Field.Field>
		<Field.Label for="environment-electricity" required>
			{m.environment_electricity()}
		</Field.Label>
		<QuantityInput
			id="environment-electricity"
			required
			bind:value={environment.electricity}
			units={[{ label: m.unit_excluding_vat_kwh(), factor: 1 }]}
		/>
	</Field.Field>
	<Field.Field>
		<HintedLabel
			for="environment-utilization"
			required
			label={m.environment_utilization()}
			hint={m.environment_utilization_hint()}
		/>
		<QuantityInput
			id="environment-utilization"
			required
			bind:value={environment.utilization}
			units={[{ label: m.unit_percent(), factor: 1 }]}
		/>
	</Field.Field>
	<Field.Field>
		<HintedLabel
			for="environment-labour-rate"
			required
			label={m.environment_labour_rate()}
			hint={m.environment_labour_rate_hint()}
		/>
		<QuantityInput
			id="environment-labour-rate"
			required
			bind:value={environment.labourRate}
			units={[{ label: m.unit_excluding_vat_hour(), factor: 1 }]}
		/>
	</Field.Field>
	{#if full}
		<Field.Field>
			<HintedLabel
				for="environment-fixed-costs"
				label={m.environment_fixed_costs()}
				hint={m.environment_fixed_costs_hint()}
			/>
			<QuantityInput
				id="environment-fixed-costs"
				bind:value={environment.fixedCosts}
				units={[
					{ label: m.unit_excluding_vat_month(), factor: 12 },
					{ label: m.unit_excluding_vat_year(), factor: 1 }
				]}
			/>
		</Field.Field>
	{/if}
</div>
