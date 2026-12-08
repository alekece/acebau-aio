<script lang="ts">
	import type { Snippet } from 'svelte';

	let {
		id,
		title,
		actions,
		children
	}: {
		/** Lets a link lead straight to the table. */
		id?: string;
		title: string;
		/** The search and buttons acting on the table, at the right of its title. */
		actions?: Snippet;
		children: Snippet;
	} = $props();
</script>

<!-- A table with its title and actions in one frame, so what acts on it is seen with it. -->
<section {id} class="rounded-lg border">
	<div class="flex flex-wrap items-center justify-between gap-2 border-b px-4 py-2">
		<h2 class="text-sm font-medium">{title}</h2>
		{#if actions}<div class="flex items-center gap-2">{@render actions()}</div>{/if}
	</div>
	{@render children()}
</section>
