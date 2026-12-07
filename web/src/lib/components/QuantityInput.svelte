<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';

	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import * as InputGroup from '#lib/components/ui/input-group/index.js';

	let {
		id,
		value = $bindable(''),
		units,
		unit = $bindable(units[0])
	}: {
		id: string;
		/** The number as typed, in the selected unit. */
		value?: string;
		/** The units the quantity can be entered in; with a single one, the unit is shown but cannot change. */
		units: readonly string[];
		unit?: string;
	} = $props();
</script>

<InputGroup.Root>
	<InputGroup.Input {id} inputmode="decimal" class="tabular-nums" bind:value />
	<InputGroup.Addon align="inline-end" class="self-stretch border-l pl-2">
		{#if units.length === 1}
			<InputGroup.Text>{unit}</InputGroup.Text>
		{:else}
			<DropdownMenu.Root>
				<DropdownMenu.Trigger>
					{#snippet child({ props })}
						<InputGroup.Button {...props} variant="ghost" class="text-foreground">
							{unit}<ChevronDownIcon />
						</InputGroup.Button>
					{/snippet}
				</DropdownMenu.Trigger>
				<DropdownMenu.Content align="end">
					<DropdownMenu.RadioGroup bind:value={unit}>
						{#each units as option (option)}
							<DropdownMenu.RadioItem value={option}>{option}</DropdownMenu.RadioItem>
						{/each}
					</DropdownMenu.RadioGroup>
				</DropdownMenu.Content>
			</DropdownMenu.Root>
		{/if}
	</InputGroup.Addon>
</InputGroup.Root>
