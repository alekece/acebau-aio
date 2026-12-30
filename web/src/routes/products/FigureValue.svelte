<script lang="ts">
	import { m } from '#lib/paraglide/messages.js';
	import Big from 'big.js';
	import type { components } from '#lib/api/schema.js';
	import { euros, exactly } from '#lib/format.js';
	import { getLocale } from '#lib/paraglide/runtime.js';

	type Value = string | components['schemas']['Margin'];
	type Span = components['schemas']['Span_Price'] | components['schemas']['Span_Margin'];
	let {
		value,
		incomplete = false,
		unpriced = 0,
		lowestOnly = false
	}: {
		value?: Value | Span | null;
		incomplete?: boolean;
		unpriced?: number;
		lowestOnly?: boolean;
	} = $props();
	const euro = euros();
	const percent = new Intl.NumberFormat(getLocale(), {
		style: 'percent',
		maximumFractionDigits: 1
	});
	const low = $derived(
		value && typeof value === 'object' && 'lowest' in value ? value.lowest : value
	);
	const high = $derived(
		value && typeof value === 'object' && 'highest' in value ? value.highest : low
	);
	const differs = $derived(
		(typeof low === 'object' ? low?.rate : low) !== (typeof high === 'object' ? high?.rate : high)
	);
</script>

{#snippet amount(v: Value, bound: string)}
	{const negative = $derived(typeof v !== 'string' && new Big(v.rate).lt(0))}
	<span
		class={{
			'text-destructive': negative,
			'text-warning': !negative && typeof v !== 'string' && v.under_target === true
		}}
	>
		{bound}{typeof v === 'string' ? exactly(euro, v) : exactly(percent, v.rate)}
	</span>
{/snippet}

<span class="inline-flex items-center gap-1 whitespace-nowrap tabular-nums">
	{#if low != null}
		{@render amount(
			low,
			incomplete ? (typeof low === 'string' ? '≥ ' : '≤ ') : lowestOnly && differs ? '≥ ' : ''
		)}
		{#if differs && !lowestOnly && high != null}
			– {@render amount(high, incomplete ? (typeof high === 'string' ? '≥ ' : '≤ ') : '')}
		{/if}
	{:else}—{/if}
</span>

{#if unpriced}
	<span class="block text-xs text-muted-foreground">{m.product_unpriced({ count: unpriced })}</span>
{/if}
