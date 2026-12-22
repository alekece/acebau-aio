<script lang="ts">
	import SearchIcon from '@lucide/svelte/icons/search';
	import type { Component } from 'svelte';

	import EmptyState from '#lib/components/EmptyState.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';

	let {
		columns,
		icon,
		label,
		filtered = false,
		onclear
	}: {
		/** How many columns the table has, so the row spans them all. */
		columns: number;
		icon: Component<{ class?: string; 'aria-hidden'?: 'true' }>;
		label: string;
		filtered?: boolean;
		/** Clears a search with no matches when the collection has records. */
		onclear?: () => void;
	} = $props();
</script>

<!-- A table without rows says so in its body; the row does not react to the pointer, as it opens nothing. -->
<Table.Row class="hover:bg-transparent">
	<Table.Cell colspan={columns} class="p-0">
		{#if onclear}
			<EmptyState icon={SearchIcon} label={m.search_no_results()}>
				<Button variant="outline" size="sm" onclick={onclear}>
					{filtered ? m.list_clear() : m.search_clear()}
				</Button>
			</EmptyState>
		{:else}
			<EmptyState {icon} {label} />
		{/if}
	</Table.Cell>
</Table.Row>
