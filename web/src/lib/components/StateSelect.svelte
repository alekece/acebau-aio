<script lang="ts" generics="State extends string">
	import ChoiceBadge, { type StateTone } from '#lib/components/ChoiceBadge.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import { m } from '#lib/paraglide/messages.js';

	let {
		state,
		states,
		disabled = false,
		onchange
	}: {
		state: State;
		states: Record<State, { label: () => string; variant: StateTone }>;
		disabled?: boolean;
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
			<Button {...props} variant="ghost" size="sm" class="h-auto rounded-full border-0 p-0">
				<ChoiceBadge variant={shown.variant}>{shown.label()}</ChoiceBadge>
			</Button>
		{/snippet}
	</DropdownMenu.Trigger>
	<DropdownMenu.Content align="start" class="w-max">
		<DropdownMenu.RadioGroup value={state}>
			{#each options as key (key)}
				{const option = $derived(states[key])}
				<DropdownMenu.RadioItem value={key} onSelect={() => onchange(key)}>
					{option.label()}
				</DropdownMenu.RadioItem>
			{/each}
		</DropdownMenu.RadioGroup>
	</DropdownMenu.Content>
</DropdownMenu.Root>
