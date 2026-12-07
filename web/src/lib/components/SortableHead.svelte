<script lang="ts" generics="Row">
	import ArrowDownIcon from '@lucide/svelte/icons/arrow-down';
	import ArrowUpIcon from '@lucide/svelte/icons/arrow-up';
	import ChevronsUpDownIcon from '@lucide/svelte/icons/chevrons-up-down';

	import { Button } from '#lib/components/ui/button/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import type { TableView } from '#lib/table-view.svelte.js';

	let {
		view,
		column,
		label,
		end = false,
		class: className
	}: {
		view: TableView<Row>;
		column: string;
		label: string;
		/** Aligns the header with numbers at the end of their cells. */
		end?: boolean;
		class?: string;
	} = $props();

	const sorted = $derived(view.sort?.column === column ? view.sort : null);
</script>

<Table.Head
	class={className}
	aria-sort={sorted ? (sorted.descending ? 'descending' : 'ascending') : undefined}
>
	<div class={end ? 'flex justify-end' : 'flex'}>
		<Button
			variant="ghost"
			size="xs"
			class="-mx-2 font-medium {sorted ? '' : 'text-muted-foreground'}"
			onclick={() => view.toggle(column)}
		>
			{label}
			{#if !sorted}
				<ChevronsUpDownIcon class="opacity-50" />
			{:else if sorted.descending}
				<ArrowDownIcon />
			{:else}
				<ArrowUpIcon />
			{/if}
		</Button>
	</div>
</Table.Head>
