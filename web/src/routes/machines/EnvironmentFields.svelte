<script lang="ts">
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import type { components } from '#lib/api/schema.js';
	import { m } from '#lib/paraglide/messages.js';

	let {
		environment = $bindable(),
		part
	}: {
		environment: components['schemas']['Environment'];
		part?: 'identity' | 'costs';
	} = $props();
</script>

<!-- Short fields share a line on a wide screen; long texts take the whole line. -->
<div class="grid items-start gap-4 sm:grid-cols-2 {part === 'costs' ? '@[32rem]:grid-cols-3' : ''}">
	{#if part !== 'costs'}
		<Field.Field>
			<Field.Label for="environment-name" required>{m.environment_name()}</Field.Label>
			<Input id="environment-name" required bind:value={environment.name} />
		</Field.Field>
		<Field.Field>
			<Field.Label for="environment-usage" required hint={m.environment_usage_hint()}>
				{m.environment_usage()}
			</Field.Label>
			<QuantityInput
				id="environment-usage"
				required
				bind:value={environment.usage}
				units={[{ label: m.unit_percent(), factor: 0.01 }]}
			/>
		</Field.Field>
	{/if}
	{#if part !== 'identity'}
		<Field.Field>
			<Field.Label for="environment-electricity" required>
				{m.environment_electricity()}
			</Field.Label>
			<QuantityInput
				id="environment-electricity"
				required
				bind:value={environment.electricity_price}
				units={[{ label: m.unit_excluding_vat_kwh(), factor: 1 }]}
			/>
		</Field.Field>
		<Field.Field>
			<Field.Label for="environment-fixed-costs" hint={m.environment_fixed_costs_hint()}>
				{m.environment_fixed_costs()}
			</Field.Label>
			<QuantityInput
				id="environment-fixed-costs"
				bind:value={environment.fixed_costs}
				units={[
					{ label: m.unit_excluding_vat_month(), factor: 12 },
					{ label: m.unit_excluding_vat_year(), factor: 1 }
				]}
			/>
		</Field.Field>
		<Field.Field class={part ? undefined : 'col-span-full'}>
			<Field.Label for="environment-labour-rate" required hint={m.environment_labour_rate_hint()}>
				{m.environment_labour_rate()}
			</Field.Label>
			<QuantityInput
				id="environment-labour-rate"
				required
				bind:value={environment.labour_rate}
				units={[{ label: m.unit_excluding_vat_hour(), factor: 1 }]}
			/>
		</Field.Field>
	{/if}
</div>
