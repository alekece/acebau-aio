<script lang="ts">
	import { cn, type WithElementRef } from '#lib/utils.js';
	import type { HTMLThAttributes } from 'svelte/elements';
	import Hint from '#lib/components/Hint.svelte';

	let {
		ref = $bindable(null),
		class: className,
		children,
		hint,
		...restProps
	}: WithElementRef<HTMLThAttributes> & { hint?: string } = $props();
</script>

<th
	bind:this={ref}
	data-slot="table-head"
	class={cn(
		'h-10 px-3.5 text-left align-middle text-xs font-medium whitespace-nowrap text-muted-foreground [&_label]:text-xs [&_label]:text-muted-foreground [&:has([role=checkbox])]:pr-0',
		className
	)}
	{...restProps}
>
	{#if hint}<span class="inline-flex items-center gap-1.5">
			{@render children?.()}<Hint {hint} />
		</span>{:else}{@render children?.()}{/if}
</th>
