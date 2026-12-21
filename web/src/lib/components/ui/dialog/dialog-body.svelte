<script lang="ts">
	import type { Snippet } from 'svelte';

	let { children }: { children: Snippet } = $props();
</script>

<div data-slot="dialog-body" class="-m-1 overflow-y-auto p-1">
	{@render children()}
</div>
