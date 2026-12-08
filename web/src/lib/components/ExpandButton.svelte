<script lang="ts">
	import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';

	import { Button } from '#lib/components/ui/button/index.js';

	let {
		open = $bindable(false),
		label
	}: {
		open?: boolean;
		/** What it shows, read by screen readers; its turning chevron says it to everyone else. */
		label: string;
	} = $props();
</script>

<Button
	variant="ghost"
	size="icon-sm"
	class="text-muted-foreground aria-expanded:bg-transparent"
	aria-expanded={open}
	aria-label={label}
	onclick={() => (open = !open)}
>
	<ChevronRightIcon class="transition-transform {open ? 'rotate-90' : ''}" />
</Button>
