<script lang="ts">
	import PlusIcon from '@lucide/svelte/icons/plus';
	import { tick } from 'svelte';

	import { Button } from '#lib/components/ui/button/index.js';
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
		table
			?.querySelector<HTMLElement>('[data-pending] :is(input, button, textarea)')
			?.focus({ preventScroll: true });
	}
</script>

<Table.Row class="hover:bg-muted/40">
	<Table.Cell colspan={columns} class="p-0" bind:ref={cell}>
		<Button
			variant="ghost"
			noRipple
			class="h-auto w-full justify-start rounded-none px-4 py-2.5 text-foreground active:not-aria-[haspopup]:translate-y-0"
			onclick={add}
		>
			<PlusIcon class="text-muted-foreground" />{label}
		</Button>
	</Table.Cell>
</Table.Row>
