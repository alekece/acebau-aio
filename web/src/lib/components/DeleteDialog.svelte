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
	let generation = 0;

	$effect(() => {
		if (open) return;

		generation += 1;

		if (closeTimer) {
			clearTimeout(closeTimer);
			closeTimer = undefined;
		}
	});

	async function confirm() {
		const confirmation = generation;

		await action();
		if (!open || confirmation !== generation) return;

		closeTimer = setTimeout(() => {
			if (open && confirmation === generation) open = false;
		}, CLOSE_DELAY);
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
