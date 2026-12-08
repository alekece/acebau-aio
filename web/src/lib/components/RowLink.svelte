<script lang="ts">
	import type { Snippet } from 'svelte';

	let {
		href,
		children
	}: {
		/** The item's page, made with resolve(). */
		href: string;
		children: Snippet;
	} = $props();
</script>

<!-- The item's name opens its page, from the keyboard as well as with a click anywhere on its row. -->
<!-- eslint-disable svelte/no-navigation-without-resolve -->
<a
	{href}
	class="rounded-sm font-medium outline-none hover:underline focus-visible:ring-3 focus-visible:ring-ring/50"
>
	{@render children()}
</a>
<!-- eslint-enable svelte/no-navigation-without-resolve -->
