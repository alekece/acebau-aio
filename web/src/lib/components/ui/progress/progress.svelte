<script lang="ts">
	import { Progress as ProgressPrimitive } from 'bits-ui';
	import { cn, type WithoutChildrenOrChild } from '#lib/utils.js';

	const tones = {
		default: 'bg-primary',
		success: 'bg-success',
		warning: 'bg-warning',
		destructive: 'bg-destructive'
	};

	let {
		ref = $bindable(null),
		class: className,
		max = 100,
		value,
		tone = 'default',
		...restProps
	}: WithoutChildrenOrChild<ProgressPrimitive.RootProps> & { tone?: keyof typeof tones } = $props();
</script>

<ProgressPrimitive.Root
	bind:ref
	data-slot="progress"
	class={cn(
		'relative flex h-1.5 w-full items-center overflow-x-hidden rounded-full bg-muted',
		className
	)}
	{value}
	{max}
	{...restProps}
>
	<div
		data-slot="progress-indicator"
		class={cn('size-full flex-1 transition-all', tones[tone])}
		style="transform: translateX(-{100 - (100 * (value ?? 0)) / (max ?? 1)}%)"
	></div>
</ProgressPrimitive.Root>
