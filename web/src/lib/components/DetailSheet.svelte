<script lang="ts">
	import type { Snippet } from 'svelte';

	import * as Sheet from '#lib/components/ui/sheet/index.js';

	let {
		open,
		title,
		description,
		onclose,
		children
	}: {
		open: boolean;
		title: string;
		description: string;
		onclose: () => void;
		children: Snippet;
	} = $props();
</script>

<!-- Wide enough for a table of related items; it takes the whole width on a small screen. -->
<Sheet.Root {open} onOpenChange={(isOpen) => !isOpen && onclose()}>
	<Sheet.Content class="w-full gap-0 data-[side=right]:sm:max-w-3xl">
		<Sheet.Header class="border-b">
			<Sheet.Title class="text-lg">{title}</Sheet.Title>
			<Sheet.Description>{description}</Sheet.Description>
		</Sheet.Header>
		<div class="flex flex-col gap-6 overflow-y-auto p-4">
			{@render children()}
		</div>
	</Sheet.Content>
</Sheet.Root>
