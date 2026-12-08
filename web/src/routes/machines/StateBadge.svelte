<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';

	import SwatchDot from '#lib/components/SwatchDot.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import { states, type MachineState } from './machines.js';

	let {
		state,
		onchange
	}: {
		state: MachineState;
		/** Called with the state picked, for the page showing it to save it. */
		onchange: (state: MachineState) => void;
	} = $props();

	const shown = $derived(states[state]);

	// The state reads like the other colours of the app: a dot of its colour, then its name.
	const dots = { success: 'bg-success', warning: 'bg-warning', destructive: 'bg-destructive' };

	function change(value: string) {
		if (value !== state) onchange(value as MachineState);
	}
</script>

<!-- The state is changed where it is shown, without opening the machine. -->
<DropdownMenu.Root>
	<DropdownMenu.Trigger aria-label={m.machine_state_change()}>
		{#snippet child({ props })}
			<Button {...props} variant="ghost" size="sm" class="-ml-2 gap-2 font-normal">
				<SwatchDot class={dots[shown.variant]} />
				{shown.label()}<ChevronDownIcon class="text-muted-foreground" />
			</Button>
		{/snippet}
	</DropdownMenu.Trigger>
	<DropdownMenu.Content align="start" class="w-auto">
		<DropdownMenu.RadioGroup value={state} onValueChange={change}>
			{#each Object.entries(states) as [key, option] (key)}
				<DropdownMenu.RadioItem value={key}>
					<SwatchDot class={dots[option.variant]} />
					{option.label()}
				</DropdownMenu.RadioItem>
			{/each}
		</DropdownMenu.RadioGroup>
	</DropdownMenu.Content>
</DropdownMenu.Root>
