<script lang="ts">
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import * as Select from '#lib/components/ui/select/index.js';

	import {
		MICROMETRES_PER_MILLIMETRE,
		modelName,
		SECONDS_PER_HOUR,
		type Environment,
		type MachineDraft,
		type Model
	} from './machines.js';

	let {
		machine = $bindable(),
		models,
		environments,
		full,
		wide = false,
		onchange,
		part
	}: {
		machine: MachineDraft;
		/** The models it can be of. */
		models: readonly Model[];
		/** The environments it can run in. */
		environments: readonly Environment[];
		/** Shows the optional fields too; creation asks only for the essential ones. */
		full: boolean;
		/** Puts three fields on a line on a large screen, for a page rather than a dialog. */
		wide?: boolean;
		/** Called when a choice is picked; typed fields report their changes through the form. */
		onchange: () => void;
		/** Shows only who the machine is, how it is used or what it cost, for a page laid out in cards. */
		part?: 'identity' | 'usage' | 'purchase';
	} = $props();
</script>

{#snippet choice(
	id: string,
	value: number | undefined,
	options: { value: number; label: string }[],
	onchange: (value: number) => void
)}
	<Select.Root
		type="single"
		value={value === undefined ? '' : String(value)}
		onValueChange={(picked) => onchange(Number(picked))}
	>
		<Select.Trigger {id} aria-required="true" class="w-full">
			{options.find((option) => option.value === value)?.label ?? ''}
		</Select.Trigger>
		<Select.Content>
			{#each options as option (option.value)}
				<Select.Item value={String(option.value)} label={option.label} />
			{/each}
		</Select.Content>
	</Select.Root>
{/snippet}

<!-- Short fields share a line on a wide screen: who the machine is, how it is used, then what it cost. -->
<div class="grid items-start gap-4 sm:grid-cols-2 {wide ? 'lg:grid-cols-3' : ''}">
	{#if !part || part === 'identity'}
		<Field.Field>
			<Field.Label for="machine-name" required>{m.machine_name()}</Field.Label>
			<Input id="machine-name" required bind:value={machine.nickname} />
		</Field.Field>
		<Field.Field>
			<Field.Label for="machine-model" required>{m.machine_model()}</Field.Label>
			{@render choice(
				'machine-model',
				machine.machine_model_id,
				models.map((model) => ({ value: model.id, label: modelName(model) })),
				(value) => {
					machine.machine_model_id = value;
					onchange();
				}
			)}
		</Field.Field>
		<Field.Field>
			<Field.Label for="machine-environment" required>{m.machine_environment()}</Field.Label>
			{@render choice(
				'machine-environment',
				machine.environment_id,
				environments.map((environment) => ({ value: environment.id, label: environment.name })),
				(value) => {
					machine.environment_id = value;
					onchange();
				}
			)}
		</Field.Field>
	{/if}
	{#if !part || part === 'usage'}
		<Field.Field>
			<Field.Label for="machine-nozzle" required>{m.machine_nozzle()}</Field.Label>
			<QuantityInput
				id="machine-nozzle"
				required
				bind:value={machine.nozzle_diameter}
				units={[{ label: 'mm', factor: MICROMETRES_PER_MILLIMETRE }]}
			/>
		</Field.Field>
		<Field.Field>
			<HintedLabel
				for="machine-printed-hours"
				required
				label={m.machine_printed_hours()}
				hint={m.machine_printed_hours_hint()}
			/>
			<QuantityInput
				id="machine-printed-hours"
				required
				bind:value={machine.printed_time}
				units={[{ label: m.unit_hour(), factor: SECONDS_PER_HOUR }]}
			/>
		</Field.Field>
	{/if}
	{#if !part || part === 'purchase'}
		<Field.Field>
			<Field.Label for="machine-price" required>{m.machine_purchase_price()}</Field.Label>
			<QuantityInput
				id="machine-price"
				required
				bind:value={machine.purchase_price}
				units={[{ label: m.unit_excluding_vat(), factor: 1 }]}
			/>
		</Field.Field>
		{#if full}
			<Field.Field>
				<Field.Label for="machine-parts">{m.machine_setup_parts()}</Field.Label>
				<QuantityInput
					id="machine-parts"
					bind:value={machine.additional_parts}
					units={[{ label: m.unit_excluding_vat(), factor: 1 }]}
				/>
			</Field.Field>
			<Field.Field>
				<Field.Label for="machine-date">{m.machine_purchase_date()}</Field.Label>
				<!-- A cleared date is sent as none rather than as an empty text. -->
				<Input
					id="machine-date"
					type="date"
					bind:value={
						() => machine.purchase_date ?? '', (date) => (machine.purchase_date = date || null)
					}
				/>
			</Field.Field>
		{/if}
	{/if}
</div>
