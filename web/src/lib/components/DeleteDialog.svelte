<script lang="ts">
	import ActionButton from '#lib/components/ActionButton.svelte';
	import * as AlertDialog from '#lib/components/ui/alert-dialog/index.js';
	import { ScrollArea } from '#lib/components/ui/scroll-area/index.js';
	import { m } from '#lib/paraglide/messages.js';

	/** How long the confirmed deletion stays visible before the dialog closes. */
	const CLOSE_DELAY = 700;

	let {
		open = $bindable(false),
		title,
		description,
		alsoDeleted = [],
		affected = [],
		action
	}: {
		open?: boolean;
		title: string;
		description: string;
		/** Names of the items deleted along with this one, listed so the impact is clear. */
		alsoDeleted?: readonly string[];
		/** Names of the items kept but left with a field to fill in again, so nothing disappears unnoticed. */
		affected?: readonly string[];
		/** Deletes the item; the dialog closes once it succeeds and stays open on failure. */
		action: () => Promise<unknown>;
	} = $props();

	let closeTimer: ReturnType<typeof setTimeout> | undefined;
	let session = 0;

	// Closing the dialog ends its session, so a deletion that finishes later never closes the next confirmation.
	$effect(() => {
		if (open) return;

		clearTimeout(closeTimer);
		session += 1;
	});

	async function confirm() {
		const started = session;

		await action();

		if (started === session) closeTimer = setTimeout(() => (open = false), CLOSE_DELAY);
	}
</script>

<AlertDialog.Root bind:open>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>{title}</AlertDialog.Title>
			<AlertDialog.Description>{description}</AlertDialog.Description>
		</AlertDialog.Header>
		{#if alsoDeleted.length > 0}{@render names(alsoDeleted)}{/if}
		{#if affected.length > 0}
			<p class="text-sm text-muted-foreground">{m.delete_affected()}</p>
			{@render names(affected)}
		{/if}
		<AlertDialog.Footer>
			<AlertDialog.Cancel>{m.cancel()}</AlertDialog.Cancel>
			<ActionButton variant="destructive" action={confirm}>{m.delete()}</ActionButton>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>

{#snippet names(list: readonly string[])}
	<ScrollArea class="rounded-md border [&>[data-slot=scroll-area-viewport]]:max-h-48">
		<ul class="divide-y">
			{#each list as name (name)}
				<li class="px-3 py-2">{name}</li>
			{/each}
		</ul>
	</ScrollArea>
{/snippet}
