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
		value = $bindable(''),
		options,
		placeholder,
		required = false,
		oncreate,
		mono = false
	}: {
		id: string;
		value?: string;
		/** The existing choices. */
		options: readonly string[];
		placeholder: string;
		required?: boolean;
		/** Adds a choice that does not exist yet, then selects it; without it, only existing choices are offered. */
		oncreate?: (name: string) => void;
		/** Writes the choices like codes and references, in the monospaced font. */
		mono?: boolean;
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

	function choose(option: string) {
		value = option;
		open = false;
		search = '';
	}

	function create() {
		const name = search.trim();

		oncreate?.(name);
		choose(name);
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
				aria-expanded={open}
				aria-required={required}
				class="w-full justify-between font-normal {mono ? 'font-mono' : ''}"
			>
				<span class="truncate {value ? '' : 'text-muted-foreground'}">{value || placeholder}</span>
				<ChevronsUpDownIcon class="text-muted-foreground" />
			</Button>
		{/snippet}
	</Popover.Trigger>
	<Popover.Content class="w-(--bits-popover-anchor-width) p-0" align="start">
		<!-- Filters here rather than in the command, which would also hide the action creating a new choice. -->
		<Command.Root shouldFilter={false}>
			<Command.Input placeholder={m.search()} bind:value={search} />
			<Command.List>
				<Command.Group>
					{#each matching as option (option)}
						<Command.Item
							value={option}
							class={mono ? 'font-mono' : ''}
							onSelect={() => choose(option)}
						>
							<CheckIcon class={option === value ? '' : 'invisible'} />
							{option}
						</Command.Item>
					{/each}
					{#if oncreate && search.trim() && !exists}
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
