<script lang="ts">
	import CheckIcon from '@lucide/svelte/icons/check';
	import LoaderIcon from '@lucide/svelte/icons/loader-circle';
	import XIcon from '@lucide/svelte/icons/x';

	import type { Autosave } from '#lib/autosave.svelte.js';
	import { m } from '#lib/paraglide/messages.js';

	let { autosave }: { autosave: Autosave } = $props();
</script>

<span
	class="flex items-center gap-1.5 text-xs font-normal text-muted-foreground"
	aria-live="polite"
>
	{#if autosave.status === 'saving'}
		<LoaderIcon class="size-3.5 motion-safe:animate-spin" />{m.action_pending()}
	{:else if autosave.status === 'saved'}
		<CheckIcon class="size-3.5 text-success" />{m.autosave_saved()}
	{:else if autosave.status === 'failed'}
		<XIcon class="size-3.5 text-destructive" />{m.autosave_failed()}
	{/if}
</span>
