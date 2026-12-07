<script lang="ts">
	import type { Snippet } from 'svelte';

	import { Badge } from '#lib/components/ui/badge/index.js';
	import * as Sheet from '#lib/components/ui/sheet/index.js';

	let {
		open,
		title,
		badge,
		swatch,
		description,
		onclose,
		children
	}: {
		open: boolean;
		title: string;
		/** A short label shown beside the title, such as a category. */
		badge?: string;
		/** A colour of the item itself, such as a filament's shade, shown before the title. */
		swatch?: string;
		description?: string;
		onclose: () => void;
		children: Snippet;
	} = $props();
</script>

<!-- Wide enough for a table of related items; it takes the whole width on a small screen. -->
<Sheet.Root {open} onOpenChange={(isOpen) => !isOpen && onclose()}>
	<Sheet.Content class="w-full gap-0 data-[side=right]:sm:max-w-3xl">
		<Sheet.Header class="border-b">
			<Sheet.Title class="flex items-center gap-2 text-lg">
				{#if swatch}
					<span class="size-4 shrink-0 rounded-full border" style:background-color={swatch}></span>
				{/if}
				{title}
				{#if badge}<Badge variant="outline">{badge}</Badge>{/if}
			</Sheet.Title>
			{#if description}<Sheet.Description>{description}</Sheet.Description>{/if}
		</Sheet.Header>
		<div class="flex flex-col gap-6 overflow-y-auto p-4">
			{@render children()}
		</div>
	</Sheet.Content>
</Sheet.Root>
