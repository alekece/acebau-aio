<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';

	import { Button } from '#lib/components/ui/button/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import { states, type Machine, type State } from './example.svelte.js';

	let {
		machine = $bindable(),
		onchange
	}: {
		machine: Machine;
		/** Reports the change, so a page that saves its fields saves it too. */
		onchange?: () => void;
	} = $props();

	const state = $derived(states[machine.state]);

	// The state reads like the other colours of the app: a dot of its colour, then its name.
	const dots = { success: 'bg-success', warning: 'bg-warning', destructive: 'bg-destructive' };

	function change(value: string) {
		machine.state = value as State;

		onchange?.();
	}
</script>

<!-- The state is changed where it is shown, without opening the machine. -->
<DropdownMenu.Root>
	<DropdownMenu.Trigger aria-label={m.machine_state_change()}>
		{#snippet child({ props })}
			<Button {...props} variant="ghost" size="sm" class="-ml-2 font-normal">
				<span class="size-2 rounded-full {dots[state.variant]}" aria-hidden="true"></span>
				{state.label()}<ChevronDownIcon class="text-muted-foreground" />
			</Button>
		{/snippet}
	</DropdownMenu.Trigger>
	<DropdownMenu.Content align="start" class="w-auto">
		<DropdownMenu.RadioGroup value={machine.state} onValueChange={change}>
			{#each Object.entries(states) as [key, option] (key)}
				<DropdownMenu.RadioItem value={key}>
					<span class="size-2 rounded-full {dots[option.variant]}" aria-hidden="true"></span>
					{option.label()}
				</DropdownMenu.RadioItem>
			{/each}
		</DropdownMenu.RadioGroup>
	</DropdownMenu.Content>
</DropdownMenu.Root>
