<script lang="ts">
	import ActionButton from '#lib/components/ActionButton.svelte';
	import * as AlertDialog from '#lib/components/ui/alert-dialog/index.js';
	import { m } from '#lib/paraglide/messages.js';

	/** How long the confirmed deletion stays visible before the dialog closes. */
	const CLOSE_DELAY = 700;

	let {
		open = $bindable(false),
		title,
		description,
		action
	}: {
		open?: boolean;
		title: string;
		description: string;
		/** Deletes the item; the dialog closes once it succeeds and stays open on failure. */
		action: () => Promise<unknown>;
	} = $props();

	let closeTimer: ReturnType<typeof setTimeout> | undefined;

	// A dialog closed by hand never gets closed again by the timer of an earlier confirmation.
	$effect(() => {
		if (!open) clearTimeout(closeTimer);
	});

	async function confirm() {
		await action();

		if (open) closeTimer = setTimeout(() => (open = false), CLOSE_DELAY);
	}
</script>

<AlertDialog.Root bind:open>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>{title}</AlertDialog.Title>
			<AlertDialog.Description>{description}</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<AlertDialog.Cancel>{m.cancel()}</AlertDialog.Cancel>
			<ActionButton variant="destructive" action={confirm}>{m.delete()}</ActionButton>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
