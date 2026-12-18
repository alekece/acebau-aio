<script lang="ts">
	import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
	import type { components } from '#lib/api/schema.js';
	import Hint from '#lib/components/Hint.svelte';
	import { euros, exactly } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';

	type Value = string | components['schemas']['Margin'];
	type Span = components['schemas']['Span_Price'] | components['schemas']['Span_Margin'];
	let {
		value,
		unpriced = 0,
		target,
		lowestOnly = false
	}: {
		value?: Value | Span | null;
		unpriced?: number;
		target?: string;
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
	<span class:text-warning={typeof v !== 'string' && v.under_target === true}>
		{bound}{typeof v === 'string' ? exactly(euro, v) : exactly(percent, v.rate)}
	</span>
	{#if typeof v !== 'string' && v.under_target && target}
		<Hint
			icon={TriangleAlert}
			warning
			hint={m.figure_target({ target: exactly(percent, target) })}
		/>
	{/if}
{/snippet}

<span class="inline-flex items-center gap-1 whitespace-nowrap tabular-nums">
	{#if low != null}
		{@render amount(
			low,
			unpriced ? (typeof low === 'string' ? '≥ ' : '≤ ') : lowestOnly && differs ? '≥ ' : ''
		)}
		{#if differs && !lowestOnly && high != null}
			– {@render amount(high, unpriced ? (typeof high === 'string' ? '≥ ' : '≤ ') : '')}
		{/if}
		{#if unpriced}<Hint hint={m.figure_unpriced({ count: unpriced })} />{/if}
	{:else}—{/if}
</span>
