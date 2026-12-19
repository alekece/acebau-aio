<script lang="ts">
	import PlusIcon from '@lucide/svelte/icons/plus';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';

	import IconButton from '#lib/components/IconButton.svelte';
	import * as InputGroup from '#lib/components/ui/input-group/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Tooltip from '#lib/components/ui/tooltip/index.js';
	import { m } from '#lib/paraglide/messages.js';

	let {
		versions,
		last = 0,
		current,
		onchange,
		onadd,
		ondelete,
		id,
		class: className = 'w-20'
	}: {
		/** The numbers of the item's versions, in any order. */
		versions: readonly number[];
		/**
		 * The number given to the item's latest version, the highest of `versions` by default: the numbers up to it
		 * missing from `versions` were deleted.
		 */
		last?: number;
		current: number;
		onchange: (version: number) => void;
		/** Adds a version; with it or `ondelete`, the actions join the picker, after a separator. */
		onadd?: () => void;
		/** Deletes the current version. */
		ondelete?: () => void;
		id?: string;
		class?: string;
	} = $props();

	// Every number given, the newest first, a deleted one shown greyed out.
	const newestFirst = $derived.by(() => {
		const newest = Math.max(last, ...versions);

		return Array.from({ length: newest }, (_, index) => ({
			number: newest - index,
			deleted: !versions.includes(newest - index)
		}));
	});
</script>

{#snippet picker(joined = '')}
	<Select.Root
		type="single"
		value={String(current)}
		onValueChange={(value: string) => onchange(Number(value))}
	>
		<Select.Trigger {id} class="{className} {joined}" aria-label={m.piece_version()}>
			v{current}
		</Select.Trigger>
		<Select.Content>
			{#each newestFirst as { number, deleted } (number)}
				{#if deleted}
					<!-- A disabled item takes no pointer, so the wrapper under it shows why it is disabled. -->
					<Tooltip.Provider delayDuration={0}>
						<Tooltip.Root>
							<Tooltip.Trigger>
								{#snippet child({ props })}
									<div {...props} tabindex="-1">
										<Select.Item
											value={String(number)}
											label={`v${number}`}
											disabled
											aria-disabled="true"
										/>
									</div>
								{/snippet}
							</Tooltip.Trigger>
							<Tooltip.Content side="right">{m.version_deleted()}</Tooltip.Content>
						</Tooltip.Root>
					</Tooltip.Provider>
				{:else}
					<Select.Item value={String(number)} label={`v${number}`} />
				{/if}
			{/each}
		</Select.Content>
	</Select.Root>
{/snippet}

{#if onadd || ondelete}
	<!-- The group shows the picker's keyboard focus, as it does for the inputs it holds. -->
	<InputGroup.Root
		class="w-auto has-[[data-slot=select-trigger]:focus-visible]:border-ring has-[[data-slot=select-trigger]:focus-visible]:ring-3 has-[[data-slot=select-trigger]:focus-visible]:ring-ring/50"
	>
		{@render picker('border-0 shadow-none focus-visible:ring-0 dark:bg-transparent')}
		<InputGroup.Addon align="inline-end" class="gap-0 self-stretch border-l pr-0.5 pl-0.5">
			{#if onadd}
				<IconButton label={m.piece_version_add()} onclick={onadd}><PlusIcon /></IconButton>
			{/if}
			{#if ondelete}
				<IconButton label={m.piece_version_delete()} tone="destructive" onclick={ondelete}>
					<Trash2Icon />
				</IconButton>
			{/if}
		</InputGroup.Addon>
	</InputGroup.Root>
{:else}
	{@render picker()}
{/if}
