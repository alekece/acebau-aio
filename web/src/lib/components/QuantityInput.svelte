<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import Big from 'big.js';
	import { untrack } from 'svelte';

	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import * as InputGroup from '#lib/components/ui/input-group/index.js';

	type Unit = {
		label: string;
		/** The unit's name in the API, such as `kg`, for a field that opens in a preferred unit. */
		name?: string;
		/** How many of the quantity's own unit one of this unit is worth, such as 12 or 0.01, exact in decimal. */
		factor: number;
	};

	let {
		id,
		value = $bindable(),
		units,
		required = false,
		label,
		preferred
	}: {
		id: string;
		required?: boolean;
		/** The exact decimal quantity in its own unit, whichever unit it is shown in. */
		value?: string | null;
		/** The units the quantity can be shown in; with a single one, the unit cannot change. */
		units: readonly Unit[];
		/** Names the field when no visible label does, such as in a table under its column's header. */
		label?: string;
		/** The name of the unit the field opens in, when it is among `units`; otherwise it opens in the first one. */
		preferred?: string;
	} = $props();

	/** Decimals for display, rounded once to the digits shown. */
	const Displayed = Big();

	Displayed.DP = 6;

	let field = $state<HTMLInputElement | null>(null);
	let selected = $state(
		untrack(() =>
			Math.max(
				0,
				units.findIndex((unit) => unit.name === preferred)
			)
		)
	);
	let text = $state('');

	const unit = $derived(units[selected] ?? units[0]);

	/** Reads the number field's value in the selected unit; an empty or invalid field has no quantity. */
	function parse(typed: string) {
		if (typed === '') return undefined;

		try {
			return new Big(typed).times(unit.factor).toFixed();
		} catch {
			return undefined;
		}
	}

	/** Shows the quantity in the selected unit, rounded for display only. */
	function show(quantity: string) {
		return new Displayed(quantity).div(unit.factor).toFixed();
	}

	// Rewrites the field only when it no longer matches the quantity, so typing, even unfinished, is never reformatted.
	$effect(() => {
		if (!field || parse(text) === (value ?? undefined)) return;

		text = value == null || value === '' ? '' : show(value);
		field.value = text;
	});
</script>

<InputGroup.Root>
	<InputGroup.Input
		{id}
		{required}
		aria-label={label}
		type="number"
		step="any"
		inputmode="decimal"
		onbeforeinput={(event: InputEvent) => {
			if (event.data && /[a-z]/i.test(event.data)) event.preventDefault();
		}}
		class="[appearance:textfield] tabular-nums [&::-webkit-inner-spin-button]:appearance-none [&::-webkit-outer-spin-button]:appearance-none"
		bind:ref={field}
		oninput={() => {
			text = field?.value ?? '';
			value = parse(text);
		}}
	/>
	<InputGroup.Addon align="inline-end" class="self-stretch border-l px-2 py-0 has-[>button]:px-0">
		{#if units.length === 1}
			<InputGroup.Text>{unit.label}</InputGroup.Text>
		{:else}
			<DropdownMenu.Root>
				<DropdownMenu.Trigger>
					{#snippet child({ props })}
						<InputGroup.Button
							{...props}
							variant="ghost"
							class="h-full rounded-l-none px-2 text-foreground"
						>
							{unit.label}<ChevronDownIcon />
						</InputGroup.Button>
					{/snippet}
				</DropdownMenu.Trigger>
				<DropdownMenu.Content align="end" class="w-auto">
					<DropdownMenu.RadioGroup
						value={String(selected)}
						onValueChange={(index) => (selected = Number(index))}
					>
						{#each units as option, index (option.label)}
							<DropdownMenu.RadioItem value={String(index)}>{option.label}</DropdownMenu.RadioItem>
						{/each}
					</DropdownMenu.RadioGroup>
				</DropdownMenu.Content>
			</DropdownMenu.Root>
		{/if}
	</InputGroup.Addon>
</InputGroup.Root>
