<script lang="ts">
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Tooltip from '#lib/components/ui/tooltip/index.js';
	import { m } from '#lib/paraglide/messages.js';

	let {
		versions,
		last = 0,
		value,
		current,
		onchange,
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
		/** The number of the version shown. */
		value: number;
		/** The number of the item's current version, marked as such in the list; none marks no version. */
		current?: number;
		onchange: (version: number) => void;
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

<Select.Root
	type="single"
	value={String(value)}
	onValueChange={(value: string) => onchange(Number(value))}
>
	<Select.Trigger {id} class={className} aria-label={m.piece_version()}>v{value}</Select.Trigger>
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
				<Select.Item value={String(number)} label={`v${number}`}>
					v{number}
					{#if number === current}
						<span class="text-muted-foreground">{m.version_current()}</span>
					{/if}
				</Select.Item>
			{/if}
		{/each}
	</Select.Content>
</Select.Root>
