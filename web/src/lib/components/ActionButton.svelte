<script lang="ts">
	import CheckIcon from '@lucide/svelte/icons/check';
	import LoaderIcon from '@lucide/svelte/icons/loader-circle';
	import XIcon from '@lucide/svelte/icons/x';
	import type { Snippet } from 'svelte';

	import { Button } from '#lib/components/ui/button/index.js';
	import { m } from '#lib/paraglide/messages.js';

	type Outcome = 'idle' | 'pending' | 'done' | 'failed';

	/** How long the outcome stays on the button before it returns to its label. */
	const OUTCOME_DURATION = 1600;

	let {
		action,
		variant = 'default',
		children
	}: {
		/** Runs when the button is pressed; a rejection shows the button as failed. */
		action: () => Promise<unknown>;
		variant?: 'default' | 'secondary' | 'outline' | 'destructive';
		children: Snippet;
	} = $props();

	let outcome = $state<Outcome>('idle');

	async function run() {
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

<Button
	{variant}
	disabled={outcome === 'pending'}
	aria-live="polite"
	data-outcome={outcome}
	class="data-[outcome=done]:bg-emerald-600 data-[outcome=done]:text-white data-[outcome=failed]:bg-destructive data-[outcome=failed]:text-white"
	onclick={run}
>
	{#if outcome === 'pending'}
		<LoaderIcon class="motion-safe:animate-spin" />
		{m.action_saving()}
	{:else if outcome === 'done'}
		<CheckIcon />
		{m.action_saved()}
	{:else if outcome === 'failed'}
		<XIcon />
		{m.action_failed()}
	{:else}
		{@render children()}
	{/if}
</Button>
