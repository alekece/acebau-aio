<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import { toast } from 'svelte-sonner';

	import { Badge } from '#lib/components/ui/badge/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import { states, type Machine, type State } from './example.svelte.js';

	let {
		machine = $bindable(),
		onchange
	}: {
		machine: Machine;
		/** Reports the change, as a page that saves its fields does; without it, a toast confirms it. */
		onchange?: () => void;
	} = $props();

	const state = $derived(states[machine.state]);

	function change(value: string) {
		machine.state = value as State;

		if (onchange) return onchange();

		toast.success(m.machine_state_changed({ name: machine.name, state: state.label() }));
	}
</script>

<!-- The state is changed where it is shown, without opening the machine. -->
<DropdownMenu.Root>
	<DropdownMenu.Trigger
		class="rounded-4xl outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
		aria-label={m.machine_state_change()}
	>
		<Badge variant={state.variant} class="cursor-pointer">
			<state.icon />{state.label()}<ChevronDownIcon />
		</Badge>
	</DropdownMenu.Trigger>
	<DropdownMenu.Content align="start" class="w-auto">
		<DropdownMenu.RadioGroup value={machine.state} onValueChange={change}>
			{#each Object.entries(states) as [key, option] (key)}
				<DropdownMenu.RadioItem value={key}>
					<option.icon />{option.label()}
				</DropdownMenu.RadioItem>
			{/each}
		</DropdownMenu.RadioGroup>
	</DropdownMenu.Content>
</DropdownMenu.Root>
