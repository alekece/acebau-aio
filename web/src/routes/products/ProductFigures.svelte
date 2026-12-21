<script lang="ts">
	import Big from 'big.js';
	import Figure from '#lib/components/Figure.svelte';
	import { euros, exactly } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import {
		publicPriceIncludingVat,
		marginTarget,
		type VersionFigures,
		type VariantFigures
	} from './products.js';
	import FigureValue from './FigureValue.svelte';
	import SuggestedPriceFigure from './SuggestedPriceFigure.svelte';

	let { figures }: { figures: VersionFigures | VariantFigures } = $props();
	const euro = euros();
	const exactEuro = new Intl.NumberFormat(getLocale(), {
		style: 'currency',
		currency: 'EUR',
		maximumFractionDigits: 28
	});
	const reseller = $derived(figures.reseller_price);
	const resellerText = $derived.by(() => {
		if (!reseller) return '—';
		if (typeof reseller === 'string') return exactly(euro, reseller);
		const lowest = exactly(euro, reseller.lowest);
		return reseller.lowest === reseller.highest
			? lowest
			: `${lowest} – ${exactly(euro, reseller.highest)}`;
	});
	const cost = $derived(figures.manufacturing_cost);
	const split = $derived(cost && 'total' in cost ? cost : null);
</script>

<div class="grid gap-3 sm:grid-cols-2 xl:grid-cols-5">
	{#if 'active_variants' in figures}
		<Figure label={m.product_variants()} value={String(figures.active_variants)} />
	{/if}
	<Figure
		label={m.product_price()}
		detail={reseller ? [{ label: m.product_reseller_price(), value: resellerText }] : []}
	>
		<FigureValue
			value={figures.price}
			unpriced={'unpriced_variants' in figures ? figures.unpriced_variants : 0}
		/>
		{#if 'active_variants' in figures && figures.price}
			<span class="text-xs text-muted-foreground tabular-nums">
				{m.product_price_including_vat()}
				{publicPriceIncludingVat(figures.price)}
			</span>
		{/if}
	</Figure>
	{#if 'suggested_price' in figures}
		<SuggestedPriceFigure suggestion={figures.suggested_price} />
	{/if}
	<Figure label={m.figure_cost()}>
		<FigureValue
			value={cost && 'total' in cost ? cost.total : cost}
			incomplete={!figures.complete}
		/>
	</Figure>
	<Figure label={m.variant_margin_direct()} hint={marginTarget('direct')}>
		<FigureValue value={figures.direct_margin} incomplete={!figures.complete} />
	</Figure>
	<Figure label={m.variant_margin_reseller()} hint={marginTarget('reseller')}>
		<FigureValue value={figures.reseller_margin} incomplete={!figures.complete} />
	</Figure>
</div>

{#if split}
	{@const parts = [
		{ label: m.figure_printing(), amount: split.printing, color: 'bg-chart-5' },
		{ label: m.components_tab_materials(), amount: split.materials, color: 'bg-chart-2' },
		{ label: m.product_labour_cost(), amount: split.labour, color: 'bg-chart-4' },
		{ label: m.recipe_packaging(), amount: split.packaging, color: 'bg-chart-1' }
	]}
	<section aria-label={m.figure_cost_breakdown()} class="space-y-3 rounded-lg border p-3">
		<h2 class="text-sm font-medium">{m.figure_cost_breakdown()}</h2>
		{#if new Big(split.total).gt(0)}
			<div aria-hidden="true" class="flex h-2 overflow-hidden rounded-full bg-muted">
				{#each parts as part (part.label)}
					<div
						class={part.color}
						style:width={`${new Big(part.amount).times(100).div(split.total).toFixed()}%`}
					></div>
				{/each}
			</div>
		{/if}
		<dl class="grid grid-cols-2 gap-3 md:grid-cols-4">
			{#each parts as part (part.label)}
				<div class="min-w-0">
					<dt class="flex items-center gap-1.5 text-xs text-muted-foreground">
						<span aria-hidden="true" class={['size-2 shrink-0 rounded-sm', part.color]}></span>
						{part.label}
					</dt>
					<dd class="text-sm font-medium break-words tabular-nums">
						{exactly(exactEuro, part.amount)}
					</dd>
				</div>
			{/each}
		</dl>
		{#if !figures.complete}
			<p class="text-xs text-muted-foreground">{m.figure_cost_missing_recipe_lines()}</p>
		{/if}
	</section>
{/if}
