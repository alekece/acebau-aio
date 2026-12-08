<script lang="ts">
	import CheckIcon from '@lucide/svelte/icons/check';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';
	import XIcon from '@lucide/svelte/icons/x';
	import type { Snippet } from 'svelte';

	import { Button } from '#lib/components/ui/button/index.js';
	import { m } from '#lib/paraglide/messages.js';

	let {
		pending,
		ready = false,
		onconfirm,
		oncancel,
		onremove,
		children
	}: {
		/** A row being added, confirmed or cancelled; a saved row can only be removed. */
		pending: boolean;
		/** Whether the row being added has its required fields, so it can be confirmed. */
		ready?: boolean;
		onconfirm?: () => void;
		oncancel?: () => void;
		onremove: () => void;
		/** Actions shown before these ones. */
		children?: Snippet;
	} = $props();
</script>

<!-- The actions keep their place: confirming and cancelling replace removing, on the right. -->
<div class="flex justify-end gap-2">
	{@render children?.()}
	{#if pending}
		<Button
			variant="ghost"
			size="icon-sm"
			class="hover:text-success"
			disabled={!ready}
			aria-label={m.row_confirm()}
			onclick={onconfirm}
		>
			<CheckIcon />
		</Button>
		<Button
			variant="ghost"
			size="icon-sm"
			class="text-muted-foreground hover:text-destructive"
			aria-label={m.cancel()}
			onclick={oncancel}
		>
			<XIcon />
		</Button>
	{:else}
		<Button
			variant="ghost"
			size="icon-sm"
			class="text-muted-foreground hover:text-destructive"
			aria-label={m.recipe_remove()}
			onclick={onremove}
		>
			<Trash2Icon />
		</Button>
	{/if}
</div>
