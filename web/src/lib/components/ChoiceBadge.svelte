<script lang="ts" module>
	export type StateTone = 'success' | 'warning' | 'destructive' | 'muted';
</script>

<script lang="ts">
	import ChevronDownIcon from '@lucide/svelte/icons/chevron-down';
	import type { Snippet } from 'svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';

	let {
		variant = 'secondary',
		children
	}: { variant?: StateTone | 'secondary'; children: Snippet } = $props();
</script>

<Badge {variant} class="h-7 max-w-full border-transparent text-xs">
	{@render children()}<ChevronDownIcon />
</Badge>
