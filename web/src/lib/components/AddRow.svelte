<script lang="ts">
	import PlusIcon from '@lucide/svelte/icons/plus';
	import { tick } from 'svelte';

	import * as Table from '#lib/components/ui/table/index.js';

	let {
		columns,
		label,
		onclick
	}: {
		/** How many columns the table has, so the row spans them all. */
		columns: number;
		label: string;
		/** Adds the row to fill in, which takes this one's place. */
		onclick: () => void;
	} = $props();

	let cell = $state<HTMLElement | null>(null);

	// The row to fill in replaces this one; its first field takes the focus, so typing goes on right away.
	async function add() {
		const table = cell?.closest('table');

		onclick();
		await tick();
		table?.querySelector<HTMLElement>('[data-pending] :is(input, button, textarea)')?.focus();
	}
</script>

<!-- A table's last row adds an entry: it turns into the row to fill in, and comes back under it once done. -->
<Table.Row class="hover:bg-transparent">
	<Table.Cell colspan={columns} class="p-0" bind:ref={cell}>
		<button
			type="button"
			class="flex w-full items-center gap-2 px-4 py-3 text-sm text-muted-foreground outline-none hover:bg-muted/50 hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:ring-inset [&_svg]:size-4"
			onclick={add}
		>
			<PlusIcon />{label}
		</button>
	</Table.Cell>
</Table.Row>
