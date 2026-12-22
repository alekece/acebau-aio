<script lang="ts">
	import ExternalLinkIcon from '@lucide/svelte/icons/external-link';

	import IconButton from '#lib/components/IconButton.svelte';
	import * as InputGroup from '#lib/components/ui/input-group/index.js';
	import { m } from '#lib/paraglide/messages.js';

	let {
		id,
		label,
		value = $bindable()
	}: {
		id: string;
		label?: string;
		value?: string;
	} = $props();

	const href = $derived(webHref(value));

	/** Returns the browser's destination for an absolute HTTP or HTTPS address. */
	function webHref(text: string | undefined) {
		if (!text) return undefined;

		try {
			const url = new URL(text);

			return url.protocol === 'http:' || url.protocol === 'https:' ? url.href : undefined;
		} catch {
			return undefined;
		}
	}
</script>

<InputGroup.Root>
	<InputGroup.Input {id} aria-label={label} type="url" bind:value />
	<InputGroup.Addon align="inline-end" class="w-9 shrink-0 self-stretch border-l p-0">
		<IconButton
			label={m.open_link()}
			{href}
			disabled={!href}
			target={href ? '_blank' : undefined}
			rel={href ? 'noreferrer' : undefined}
			class="size-full rounded-l-none {href ? 'text-foreground' : ''}"
			onclick={(event: MouseEvent) => event.stopPropagation()}
		>
			<ExternalLinkIcon />
		</IconButton>
	</InputGroup.Addon>
</InputGroup.Root>
