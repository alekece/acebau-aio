<script lang="ts">
	import type { Component } from 'svelte';

	import EmptyState from '#lib/components/EmptyState.svelte';
	import * as Table from '#lib/components/ui/table/index.js';

	let {
		columns,
		icon,
		label
	}: {
		/** How many columns the table has, so the row spans them all. */
		columns: number;
		icon: Component<{ class?: string; 'aria-hidden'?: 'true' }>;
		label: string;
	} = $props();
</script>

<!-- A table without rows says so in its body; the row does not react to the pointer, as it opens nothing. -->
<Table.Row class="hover:bg-transparent">
	<Table.Cell colspan={columns} class="p-0"><EmptyState {icon} {label} /></Table.Cell>
</Table.Row>
