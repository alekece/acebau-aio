<script lang="ts">
	import type { Snippet } from 'svelte';

	import { ApiError } from '#lib/api/errors.js';
	import type { Autosave } from '#lib/autosave.svelte.js';
	import SaveStatus from '#lib/components/SaveStatus.svelte';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import { m } from '#lib/paraglide/messages.js';

	let {
		autosave,
		saveError,
		children
	}: {
		autosave?: Autosave;
		/** A page-specific explanation of a failed save, when needed. */
		saveError?: string;
		children: Snippet;
	} = $props();

	let height = $state(0);

	$effect(() => {
		const root = document.documentElement;
		root.style.setProperty('--page-header-height', `${height}px`);
		return () => root.style.removeProperty('--page-header-height');
	});
</script>

<header bind:offsetHeight={height} class="sticky top-0 z-20 border-b bg-background print:hidden">
	<div class="flex min-h-12 items-center gap-2 px-4">
		<Sidebar.Trigger class="-ml-1 shrink-0" aria-label={m.nav_toggle()} />
		<div class="min-w-0">
			{@render children()}
		</div>
		{#if autosave}
			<SaveStatus {autosave} />
		{/if}
	</div>
	{#if autosave?.status === 'failed'}
		<p class="px-4 pb-2 text-sm wrap-anywhere text-destructive" role="alert">
			{saveError ?? (autosave.error ? ApiError.message(autosave.error) : m.autosave_failed_hint())}
		</p>
	{/if}
</header>

<style>
	@media screen {
		:global(html) {
			scroll-padding-top: var(--page-header-height, 0px);
		}
	}
</style>
