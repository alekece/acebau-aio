<script lang="ts">
	import { cn } from '#lib/utils.js';
	import type { Snippet } from 'svelte';

	let { class: className, children }: { class?: string; children: Snippet } = $props();
</script>

<!-- Leave room for controls whose hit areas extend beyond their visible bounds. -->
<div data-slot="dialog-body" class={cn('-mx-3 -my-2 overflow-y-auto px-3 py-2', className)}>
	{@render children()}
</div>
