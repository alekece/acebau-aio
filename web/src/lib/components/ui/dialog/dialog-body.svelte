<script lang="ts">
	import { cn } from '#lib/utils.js';
	import type { Snippet } from 'svelte';

	let { class: className, children }: { class?: string; children: Snippet } = $props();
</script>

<div data-slot="dialog-body" class={cn('-m-1 overflow-y-auto p-1', className)}>
	{@render children()}
</div>
