<script lang="ts">
	import ClipboardListIcon from '@lucide/svelte/icons/clipboard-list';
	import { tick, type Snippet } from 'svelte';

	import type { AtelierStock, Balance } from '#lib/atelier-stock.svelte.js';
	import IconButton from '#lib/components/IconButton.svelte';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import MovementDialog from '../../routes/stock/MovementDialog.svelte';

	let { stock, row, children }: { stock: AtelierStock; row: Balance; children?: Snippet } =
		$props();
	const missing = $derived(
		row ? ('items' in row ? row.items : [row]).filter((item) => item.physical === null) : []
	);
	let trigger = $state<HTMLButtonElement>();

	function start(event: MouseEvent) {
		if (event.currentTarget instanceof HTMLButtonElement) trigger = event.currentTarget;
	}

	async function cancel() {
		const button = trigger;
		trigger = undefined;
		await tick();
		button?.focus();
	}

	async function saved() {
		const target = trigger?.closest('tr')?.querySelector<HTMLElement>('a, button[aria-expanded]');
		trigger = undefined;
		await stock.reload();
		await tick();
		target?.focus();
	}
</script>

<Table.Cell class="row-actions">
	<div class="flex justify-end gap-1">
		{#if row && missing.length}
			<IconButton label={m.atelier_stock_count({ name: row.name })} onclick={start}>
				<ClipboardListIcon />
			</IconButton>
		{/if}
		{@render children?.()}
	</div>
</Table.Cell>
{#if trigger && stock.environment}
	<MovementDialog
		environmentId={stock.environment.id}
		items={missing}
		missingOnly
		onclose={cancel}
		onsaved={saved}
	/>
{/if}
