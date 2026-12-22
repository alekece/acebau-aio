<script lang="ts">
	import TagIcon from '@lucide/svelte/icons/tag';
	import StoreIcon from '@lucide/svelte/icons/store';
	import HammerIcon from '@lucide/svelte/icons/hammer';
	import PercentIcon from '@lucide/svelte/icons/percent';
	import BadgePercentIcon from '@lucide/svelte/icons/badge-percent';
	import VariantRange, { type Metric } from './VariantRange.svelte';
	import Figure from '#lib/components/Figure.svelte';
	import { euros, exactly } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { display } from '#lib/display.svelte.js';
	import {
		publicPriceIncludingVat,
		type VersionFigures,
		type ProductVariant,
		type VariantFigures
	} from './products.js';
	import FigureValue from './FigureValue.svelte';

	let {
		figures,
		variants = [],
		highlighted = $bindable([]),
		locate,
		sort,
		sorted
	}: {
		figures: VersionFigures | VariantFigures;
		variants?: ProductVariant[];
		highlighted?: number[];
		locate?: (id: number) => void;
		sort?: (metric: Metric) => void;
		sorted?: string;
	} = $props();
	const euro = euros();
	const active = $derived(new Map(variants.filter((v) => !v.archived).map((v) => [v.id, v.sku])));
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
</script>

{#snippet markers(metric: Metric, label: string)}
	{#if 'variants' in figures && active.size > 1 && locate && sort}
		<VariantRange
			{metric}
			{label}
			{active}
			figures={figures.variants}
			bind:highlighted
			{locate}
			{sort}
			selected={sorted === metric}
		/>
	{/if}
{/snippet}

<div
	class={[
		'grid gap-3 font-semibold tracking-tight sm:grid-cols-2',
		'active_variants' in figures
			? 'lg:grid-cols-3 xl:grid-cols-5 xl:text-base 2xl:text-lg'
			: 'min-[380px]:grid-cols-2 lg:grid-cols-4 xl:text-lg'
	]}
>
	<Figure
		icon={TagIcon}
		label={m.product_price()}
		detail={reseller ? [{ label: m.product_reseller_price(), value: resellerText }] : []}
	>
		<FigureValue
			value={figures.price}
			unpriced={'unpriced_variants' in figures ? figures.unpriced_variants : 0}
		/>
		{@render markers('price', m.product_price())}
	</Figure>
	{#if 'active_variants' in figures}
		<Figure icon={StoreIcon} label={m.product_price_including_vat()}>
			<span class="tabular-nums">{publicPriceIncludingVat(figures.price)}</span>
			{#if display.vat_rate !== undefined}{@render markers(
					'ttc',
					m.product_price_including_vat()
				)}{/if}
		</Figure>
	{/if}
	<Figure icon={HammerIcon} label={m.figure_cost()}>
		<FigureValue
			value={cost && 'total' in cost ? cost.total : cost}
			incomplete={!figures.complete}
		/>
		{@render markers('cost', m.figure_cost())}
	</Figure>
	<Figure icon={PercentIcon} label={m.variant_margin_direct()}>
		<FigureValue value={figures.direct_margin} incomplete={!figures.complete} />
		{@render markers('direct', m.variant_margin_direct())}
	</Figure>
	<Figure icon={BadgePercentIcon} label={m.variant_margin_reseller()}>
		<FigureValue value={figures.reseller_margin} incomplete={!figures.complete} />
		{@render markers('reseller', m.variant_margin_reseller())}
	</Figure>
</div>
