<script lang="ts" generics="State extends string">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';

	import SwatchDot from '#lib/components/SwatchDot.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import { m } from '#lib/paraglide/messages.js';

	const dots = {
		success: 'bg-success',
		warning: 'bg-warning',
		destructive: 'bg-destructive',
		muted: 'bg-muted-foreground'
	};

	let {
		state,
		states,
		disabled = false,
		onchange
	}: {
		state: State;
		states: Record<State, { label: () => string; variant: keyof typeof dots }>;
		disabled?: boolean;
		/** Called with each state picked, even the one shown. */
		onchange: (state: State) => void;
	} = $props();

	const shown = $derived(states[state]);
	const options = $derived.by(() => {
		const keys: State[] = [];
		for (const key in states) keys.push(key);
		return keys;
	});
</script>

<DropdownMenu.Root>
	<DropdownMenu.Trigger aria-label={m.state_change()} {disabled}>
		{#snippet child({ props })}
			<Button {...props} variant="ghost" size="sm" class="-ml-2 gap-2 font-normal">
				<SwatchDot class={dots[shown.variant]} />
				{shown.label()}<ChevronDownIcon class="text-muted-foreground" />
			</Button>
		{/snippet}
	</DropdownMenu.Trigger>
	<DropdownMenu.Content align="start" class="w-auto">
		<DropdownMenu.RadioGroup value={state}>
			{#each options as key (key)}
				{@const option = states[key]}
				<DropdownMenu.RadioItem value={key} onSelect={() => onchange(key)}>
					<SwatchDot class={dots[option.variant]} />
					{option.label()}
				</DropdownMenu.RadioItem>
			{/each}
		</DropdownMenu.RadioGroup>
	</DropdownMenu.Content>
</DropdownMenu.Root>
