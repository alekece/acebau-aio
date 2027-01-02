<script lang="ts">
	import type { components } from '#lib/api/schema.js';
	import * as Popover from '#lib/components/ui/popover/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { quantity } from './stock.svelte.js';

	let { row }: { row: components['schemas']['StockPurchase'] } = $props();

	function amount(value: string | null) {
		const count = quantity(value, row.item.unit);
		return value !== null && row.item.unit === 'piece' ? m.stock_pieces_short({ count }) : count;
	}
	const size = $derived(
		row.spools_per_pack === null
			? amount(row.lot_size)
			: m.stock_spool_pack({ count: row.spools_per_pack })
	);
	const label = $derived.by(() => {
		if (row.shortfall === null) return m.stock_no_demand();
		if (row.shortfall === '0') return m.stock_covered();
		if (row.purchase === null) return m.stock_no_offer();
		if (row.spools === null) return amount(row.purchase);
		return row.spools === '1'
			? m.stock_spools_one({ count: row.spools })
			: m.stock_spools_other({ count: row.spools });
	});
	const lots = $derived.by(() => {
		if (!row.lots || row.lots === '0') return;
		if (row.spools_per_pack === 1) return m.stock_single_spool();
		const pack =
			row.spools_per_pack === null
				? quantity(row.lot_size, row.item.unit)
				: String(row.spools_per_pack);
		return (row.lots === '1' ? m.stock_packs_one : m.stock_packs_other)({
			count: row.lots,
			size: pack
		});
	});
</script>

<Popover.Root>
	<Popover.Trigger
		class="max-w-full cursor-pointer rounded-sm text-right text-xs font-medium wrap-anywhere whitespace-normal underline decoration-dotted underline-offset-4 outline-none hover:text-primary focus-visible:ring-2 focus-visible:ring-ring sm:text-sm"
	>
		{label}
	</Popover.Trigger>
	{#if lots}<span class="block text-xs wrap-anywhere whitespace-normal text-muted-foreground">
			{lots}
		</span>{/if}
	<Popover.Content
		align="end"
		collisionPadding={12}
		aria-label={m.stock_breakdown({ name: row.item.name })}
		class="w-80 max-w-[calc(100vw-1.5rem)]"
	>
		<Popover.Title class="font-semibold wrap-anywhere">{row.item.name}</Popover.Title>
		<dl
			class="grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 gap-y-2 text-sm [&_dd]:text-right [&_dd]:wrap-anywhere [&_dd]:tabular-nums [&_dt]:text-muted-foreground"
		>
			<dt>{m.stock_month()}</dt>
			<dd>{amount(row.withdrawals)}</dd>
			<dt>{m.stock_available()}</dt>
			<dd>{amount(row.item.available)}</dd>
			<dt>{m.stock_shortfall()}</dt>
			<dd>{amount(row.shortfall)}</dd>
			<dt>{m.stock_pack()}</dt>
			<dd>{size}</dd>
			<dt>{m.stock_purchase()}</dt>
			<dd>{amount(row.purchase)}</dd>
			<dt>{m.stock_projected()}</dt>
			<dd>{amount(row.after_receipt)}</dd>
		</dl>
	</Popover.Content>
</Popover.Root>
