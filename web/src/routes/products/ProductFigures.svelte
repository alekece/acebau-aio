<script lang="ts">
	import Figure from '#lib/components/Figure.svelte';
	import { euros, exactly } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { marginTarget, type VersionFigures, type VariantFigures } from './products.js';
	import FigureValue from './FigureValue.svelte';

	let { figures }: { figures: VersionFigures | VariantFigures } = $props();
	const euro = euros();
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

<div
	class={[
		'grid gap-3 sm:grid-cols-2',
		'active_variants' in figures ? 'xl:grid-cols-5' : 'xl:grid-cols-4'
	]}
>
	{#if 'active_variants' in figures}
		<Figure label={m.product_variants()} value={String(figures.active_variants)} />
	{/if}
	<Figure
		label={m.product_price()}
		detail={[{ label: m.product_reseller_price(), value: resellerText }]}
	>
		<FigureValue value={figures.price} />
	</Figure>
	<Figure
		label={m.figure_cost()}
		detail={split
			? [
					{ label: m.figure_printing(), value: exactly(euro, split.printing) },
					{ label: m.components_tab_materials(), value: exactly(euro, split.materials) },
					{ label: m.recipe_packaging(), value: exactly(euro, split.packaging) },
					{ label: m.product_labour_cost(), value: exactly(euro, split.labour) }
				]
			: []}
	>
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
