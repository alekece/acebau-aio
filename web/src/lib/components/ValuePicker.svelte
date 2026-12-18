<script lang="ts">
	import CheckIcon from '@lucide/svelte/icons/check';
	import ChevronsUpDownIcon from '@lucide/svelte/icons/chevrons-up-down';
	import PlusIcon from '@lucide/svelte/icons/plus';

	import { Button } from '#lib/components/ui/button/index.js';
	import * as Command from '#lib/components/ui/command/index.js';
	import * as Popover from '#lib/components/ui/popover/index.js';
	import { m } from '#lib/paraglide/messages.js';

	let {
		id,
		chosen,
		options,
		placeholder,
		ontoggle,
		oncreate,
		label
	}: {
		id: string;
		/** The values picked, in the order of the choices. */
		chosen: readonly string[];
		/** Every value that can be picked. */
		options: readonly string[];
		placeholder: string;
		/** Picks or unpicks a value; the list stays open to pick several, until the focus leaves it. */
		ontoggle: (value: string, picked: boolean) => void;
		/** Adds a value that does not exist yet, then picks it. */
		oncreate: (name: string) => void;
		/** Names the field when no visible label does, such as in a table under its column's header. */
		label?: string;
	} = $props();

	let open = $state(false);
	let search = $state('');

	const matching = $derived(
		options.filter((option) =>
			option.toLocaleLowerCase().includes(search.trim().toLocaleLowerCase())
		)
	);
	const exists = $derived(
		options.some((option) => option.toLocaleLowerCase() === search.trim().toLocaleLowerCase())
	);

	function create() {
		const name = search.trim();

		oncreate(name);
		ontoggle(name, true);
		search = '';
	}
</script>

<Popover.Root bind:open>
	<Popover.Trigger>
		{#snippet child({ props })}
			<Button
				{...props}
				{id}
				variant="outline"
				role="combobox"
				aria-label={label}
				aria-expanded={open}
				class="w-full justify-between font-normal"
			>
				<span class="truncate {chosen.length ? '' : 'text-muted-foreground'}">
					{chosen.length ? chosen.join(' · ') : placeholder}
				</span>
				<ChevronsUpDownIcon class="text-muted-foreground" />
			</Button>
		{/snippet}
	</Popover.Trigger>
	<Popover.Content
		class="w-(--bits-popover-anchor-width) p-0"
		align="start"
		onFocusOutside={() => (open = false)}
	>
		<Command.Root shouldFilter={false}>
			<Command.Input placeholder={m.search()} bind:value={search} />
			<Command.List>
				<Command.Group>
					{#each matching as option (option)}
						{@const picked = chosen.includes(option)}
						<Command.Item value={option} onSelect={() => ontoggle(option, !picked)}>
							<CheckIcon class={picked ? '' : 'invisible'} />
							{option}
						</Command.Item>
					{/each}
					{#if search.trim() && !exists}
						<Command.Item value={`+ ${search}`} onSelect={create}>
							<PlusIcon />
							{m.create_named({ name: search.trim() })}
						</Command.Item>
					{/if}
				</Command.Group>
			</Command.List>
		</Command.Root>
	</Popover.Content>
</Popover.Root>
