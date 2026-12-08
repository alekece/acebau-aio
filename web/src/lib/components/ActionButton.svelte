<script lang="ts">
	import CheckIcon from '@lucide/svelte/icons/check';
	import LoaderIcon from '@lucide/svelte/icons/loader-circle';
	import XIcon from '@lucide/svelte/icons/x';
	import type { Snippet } from 'svelte';

	import { Button } from '#lib/components/ui/button/index.js';
	import { m } from '#lib/paraglide/messages.js';

	type Outcome = 'idle' | 'pending' | 'done' | 'failed';

	/** How long the outcome stays on the button before it returns to its label. */
	const OUTCOME_DURATION = 1400;

	let {
		action,
		variant = 'default',
		disabled = false,
		children
	}: {
		/** Runs when the button is pressed; a rejection shows the button as failed. */
		action: () => Promise<unknown>;
		variant?: 'default' | 'secondary' | 'outline' | 'destructive';
		/** Keeps the action from running, such as while what it would save is invalid. */
		disabled?: boolean;
		children: Snippet;
	} = $props();

	let outcome = $state<Outcome>('idle');

	async function run() {
		if (outcome !== 'idle') return;

		outcome = 'pending';

		try {
			await action();
			outcome = 'done';
		} catch {
			outcome = 'failed';
		}

		setTimeout(() => (outcome = 'idle'), OUTCOME_DURATION);
	}
</script>

<!-- The label stays in place, hidden while an icon shows the outcome, so the button never changes width. -->
<Button
	{variant}
	disabled={disabled || outcome !== 'idle'}
	data-outcome={outcome}
	class="data-[outcome=done]:bg-success data-[outcome=done]:text-success-foreground data-[outcome=failed]:bg-destructive data-[outcome=failed]:text-destructive-foreground"
	onclick={run}
>
	<span class={outcome === 'idle' ? '' : 'invisible'}>{@render children()}</span>
	<span class="absolute inset-0 grid place-items-center" aria-live="polite">
		{#if outcome === 'pending'}
			<LoaderIcon class="motion-safe:animate-spin" aria-label={m.action_pending()} />
		{:else if outcome === 'done'}
			<CheckIcon class="outcome-icon" aria-label={m.action_done()} />
		{:else if outcome === 'failed'}
			<XIcon class="outcome-icon" aria-label={m.action_failed()} />
		{/if}
	</span>
</Button>

<style>
	@media (prefers-reduced-motion: no-preference) {
		:global(.outcome-icon) {
			animation: pop 260ms cubic-bezier(0.34, 1.56, 0.64, 1);
		}
	}

	@keyframes pop {
		from {
			scale: 0.4;
			opacity: 0;
		}
	}
</style>
