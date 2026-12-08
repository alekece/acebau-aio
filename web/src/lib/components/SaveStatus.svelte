<script lang="ts">
	import CheckIcon from '@lucide/svelte/icons/check';
	import LoaderIcon from '@lucide/svelte/icons/loader-circle';
	import XIcon from '@lucide/svelte/icons/x';

	import type { Autosave } from '#lib/autosave.svelte.js';
	import { m } from '#lib/paraglide/messages.js';

	let { autosave }: { autosave: Autosave } = $props();
</script>

<!-- An icon beside the title; its label is read out, and a failure is explained by the page under the title. -->
<span class="inline-flex size-5 items-center justify-center" role="status">
	{#if autosave.status === 'saving'}
		<LoaderIcon
			class="size-4 text-muted-foreground motion-safe:animate-spin"
			aria-label={m.action_pending()}
		/>
	{:else if autosave.status === 'saved'}
		<CheckIcon class="save-pop size-4 text-success" aria-label={m.autosave_saved()} />
	{:else if autosave.status === 'failed'}
		<XIcon class="save-pop size-4 text-destructive" aria-label={m.autosave_failed()} />
	{/if}
</span>

<style>
	@media (prefers-reduced-motion: no-preference) {
		:global(.save-pop) {
			animation: save-pop 260ms cubic-bezier(0.34, 1.56, 0.64, 1);
		}
	}

	@keyframes save-pop {
		from {
			scale: 0.4;
			opacity: 0;
		}
	}
</style>
