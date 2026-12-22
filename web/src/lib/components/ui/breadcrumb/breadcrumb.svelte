<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import type { WithElementRef } from '#lib/utils.js';
	import { cn } from '#lib/utils.js';
	import type { HTMLAttributes } from 'svelte/elements';

	let {
		ref = $bindable(null),
		class: className,
		children,
		...restProps
	}: WithElementRef<HTMLAttributes<HTMLElement>> = $props();
</script>

<nav
	bind:this={ref}
	data-slot="breadcrumb"
	aria-label={m.breadcrumb()}
	class={cn('min-w-0', className)}
	{...restProps}
>
	{@render children?.()}
</nav>
