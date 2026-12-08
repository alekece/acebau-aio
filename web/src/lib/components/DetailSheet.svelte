<script lang="ts">
	import type { Snippet } from 'svelte';

	import SwatchBadge from '#lib/components/SwatchBadge.svelte';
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
		/** The badge's own colour, such as a filament's shade. */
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
				{title}
				{#if badge && swatch}
					<SwatchBadge color={swatch} label={badge} />
				{:else if badge}
					<Badge variant="outline">{badge}</Badge>
				{/if}
			</Sheet.Title>
			{#if description}<Sheet.Description>{description}</Sheet.Description>{/if}
		</Sheet.Header>
		<div class="flex flex-col gap-6 overflow-y-auto p-4">
			{@render children()}
		</div>
	</Sheet.Content>
</Sheet.Root>
