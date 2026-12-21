<script lang="ts">
	import type { Component, Snippet } from 'svelte';

	let {
		icon: Icon,
		label,
		class: className = '',
		children
	}: {
		/** What is missing, as an icon from the same set as the rest of the interface. */
		icon: Component<{ class?: string; 'aria-hidden'?: 'true' }>;
		label: string;
		class?: string;
		children?: Snippet;
	} = $props();
</script>

<!-- Says there is nothing yet, quietly, where the items would be. -->
<div
	class="flex flex-col items-center justify-center gap-2 px-4 py-10 text-center text-sm {className}"
>
	<Icon class="size-6 text-muted-foreground" aria-hidden="true" />
	{#if children}
		<span>{label}</span>
		{@render children()}
	{:else}
		{label}
	{/if}
</div>
