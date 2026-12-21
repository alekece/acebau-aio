<script lang="ts">
	import CheckIcon from '@lucide/svelte/icons/check';
	import ChevronsUpDownIcon from '@lucide/svelte/icons/chevrons-up-down';
	import PlusIcon from '@lucide/svelte/icons/plus';

	import { Button } from '#lib/components/ui/button/index.js';
	import * as Command from '#lib/components/ui/command/index.js';
	import * as Popover from '#lib/components/ui/popover/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { cn } from '#lib/utils.js';

	let {
		id,
		value = $bindable(''),
		options,
		placeholder,
		required = false,
		wrap = false,
		optionLabel = (option: string) => option,
		oncreate,
		mono = false,
		group,
		label
	}: {
		id: string;
		value?: string;
		/** The existing choices. */
		options: readonly string[];
		/** Displays a label when a choice uses a separate value. */
		optionLabel?: (option: string) => string;
		placeholder: string;
		required?: boolean;
		/** Lets long names wrap in the field and the list. */
		wrap?: boolean;
		/** Adds a choice that does not exist yet, then selects it; without it, only existing choices are offered. */
		oncreate?: (name: string) => void;
		/** Writes choices like codes and references, in the monospaced font: all of them, or those it picks. */
		mono?: boolean | ((option: string) => boolean);
		/** Sorts the choices under headings. */
		group?: (option: string) => string;
		/** Names the field when no visible label does, such as in a table under its column's header. */
		label?: string;
	} = $props();

	let open = $state(false);
	let search = $state('');

	const matching = $derived(
		options.filter((option) =>
			optionLabel(option).toLocaleLowerCase().includes(search.trim().toLocaleLowerCase())
		)
	);
	const exists = $derived(
		options.some(
			(option) => optionLabel(option).toLocaleLowerCase() === search.trim().toLocaleLowerCase()
		)
	);

	const wrappedLabel = 'min-w-0 wrap-anywhere whitespace-normal';
	const isMono = (option: string) => (typeof mono === 'function' ? mono(option) : mono);
	const groups = $derived(
		group
			? Object.entries(Object.groupBy(matching, group)).map(
					([heading, options]) => [heading, options ?? []] as const
				)
			: ([['', matching]] as const)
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
				aria-label={label}
				aria-expanded={open}
				aria-required={required}
				class={cn(
					'w-full justify-between font-normal',
					wrap && 'h-auto min-h-9 py-1.5',
					value && isMono(value) && 'font-mono'
				)}
			>
				<span
					class={cn(
						wrap ? [wrappedLabel, 'text-left'] : 'truncate',
						!value && 'text-muted-foreground'
					)}
				>
					{value ? optionLabel(value) : placeholder}
				</span>
				<ChevronsUpDownIcon class="text-muted-foreground" />
			</Button>
		{/snippet}
	</Popover.Trigger>
	<Popover.Content class="w-(--bits-popover-anchor-width) p-0" align="start">
		<!-- Filters here rather than in the command, which would also hide the action creating a new choice. -->
		<Command.Root shouldFilter={false}>
			<Command.Input placeholder={m.search()} bind:value={search} />
			<Command.List>
				{#each groups as [heading, options] (heading)}
					<Command.Group heading={heading || undefined}>
						{#each options as option (option)}
							<Command.Item
								value={option}
								class={isMono(option) ? 'font-mono' : ''}
								onSelect={() => choose(option)}
							>
								<CheckIcon class={option === value ? '' : 'invisible'} />
								<span class={wrap ? wrappedLabel : undefined}>{optionLabel(option)}</span>
							</Command.Item>
						{/each}
					</Command.Group>
				{/each}
				{#if oncreate && search.trim() && !exists}
					<Command.Group>
						<Command.Item value={`+ ${search}`} onSelect={create}>
							<PlusIcon />
							<span class={wrap ? wrappedLabel : undefined}>
								{m.create_named({ name: search.trim() })}
							</span>
						</Command.Item>
					</Command.Group>
				{/if}
			</Command.List>
		</Command.Root>
	</Popover.Content>
</Popover.Root>
