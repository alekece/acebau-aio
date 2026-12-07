<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';

	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import * as InputGroup from '#lib/components/ui/input-group/index.js';
	import { getLocale } from '#lib/paraglide/runtime.js';

	type Unit = {
		label: string;
		/** How many of the quantity's own unit one of this unit is worth. */
		factor: number;
	};

	let {
		id,
		value = $bindable(),
		units
	}: {
		id: string;
		/** The quantity in its own unit, whichever unit it is shown in. */
		value?: number;
		/** The units the quantity can be shown in; with a single one, the unit cannot change. */
		units: readonly Unit[];
	} = $props();

	const number = new Intl.NumberFormat(getLocale(), {
		maximumFractionDigits: 6,
		useGrouping: false
	});

	let selected = $state(0);
	let text = $state('');

	const unit = $derived(units[selected] ?? units[0]);

	/** Reads the typed text in the selected unit; empty or invalid text has no quantity. */
	function parse(typed: string) {
		const amount = Number(typed.replace(',', '.').replace(/\s/g, ''));
		const quantity = amount * unit.factor;

		return typed.trim() === '' || !Number.isFinite(quantity) ? undefined : quantity;
	}

	// Rewrites the text only when it no longer matches the quantity, so typing is never reformatted.
	$effect.pre(() => {
		if (parse(text) !== value) text = value === undefined ? '' : number.format(value / unit.factor);
	});
</script>

<InputGroup.Root>
	<InputGroup.Input
		{id}
		inputmode="decimal"
		class="tabular-nums"
		bind:value={
			() => text,
			(next) => {
				text = next;
				value = parse(next);
			}
		}
	/>
	<InputGroup.Addon align="inline-end" class="self-stretch border-l pl-2">
		{#if units.length === 1}
			<InputGroup.Text>{unit.label}</InputGroup.Text>
		{:else}
			<DropdownMenu.Root>
				<DropdownMenu.Trigger>
					{#snippet child({ props })}
						<InputGroup.Button {...props} variant="ghost" class="text-foreground">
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
