<script lang="ts">
	import type { Snippet } from 'svelte';

	import InfoIcon from '@lucide/svelte/icons/info';

	import * as Tooltip from '#lib/components/ui/tooltip/index.js';
	import { m } from '#lib/paraglide/messages.js';

	/** How long the pointer rests on the icon before the detail appears. */
	const DETAIL_DELAY = 300;

	let {
		label,
		value = '',
		detail = [],
		children
	}: {
		label: string;
		/** The figure, already formatted; a dash stands in for a missing one. */
		value?: string;
		/** What makes up the figure, shown on demand rather than crowding the block. */
		detail?: { label: string; value: string }[];
		/** Shows the figure as more than text, such as a state to change or a gauge; it then replaces the value. */
		children?: Snippet;
	} = $props();
</script>

<!-- A calculated figure in its own block; nothing in it is typed. -->
<div class="flex flex-col gap-1 rounded-lg border bg-sidebar p-3">
	<div class="flex items-center gap-1.5">
		<span class="text-xs text-muted-foreground">{label}</span>
		{#if detail.length}
			<Tooltip.Provider delayDuration={DETAIL_DELAY}>
				<Tooltip.Root>
					<Tooltip.Trigger
						type="button"
						class="rounded-sm text-muted-foreground outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50"
						aria-label={m.more_info()}
					>
						<InfoIcon class="size-3.5" />
					</Tooltip.Trigger>
					<Tooltip.Content>
						<dl class="grid grid-cols-[auto_auto] gap-x-4 gap-y-1">
							{#each detail as line (line.label)}
								<dt>{line.label}</dt>
								<dd class="text-right tabular-nums">{line.value}</dd>
							{/each}
						</dl>
					</Tooltip.Content>
				</Tooltip.Root>
			</Tooltip.Provider>
		{/if}
	</div>
	{#if children}
		{@render children()}
	{:else}
		<span class="text-xl font-semibold tabular-nums">{value || '—'}</span>
	{/if}
</div>
