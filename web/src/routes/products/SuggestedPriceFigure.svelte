<script lang="ts">
	import Figure from '#lib/components/Figure.svelte';
	import { euros, exactly } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import type { SuggestedPrice } from './products.js';

	let { suggestion }: { suggestion: SuggestedPrice } = $props();

	const euro = euros();
	const signedEuro = new Intl.NumberFormat(getLocale(), {
		style: 'currency',
		currency: 'EUR',
		signDisplay: 'exceptZero'
	});
</script>

{#if suggestion.status === 'available'}
	<Figure
		label={m.product_suggested_price()}
		hint={m[`product_suggestion_${suggestion.binding_target}`]()}
	>
		<span class="text-lg font-semibold tabular-nums">
			{m.product_suggested_price_amount({ amount: exactly(euro, suggestion.price) })}
		</span>
		{#if suggestion.delta !== null}
			<span class="text-xs text-muted-foreground tabular-nums">
				{exactly(signedEuro, suggestion.delta).replace('-', '−')}
			</span>
		{/if}
	</Figure>
{:else}
	<Figure label={m.product_suggested_price()}>
		<span class="text-xs text-muted-foreground">
			{m[`product_suggestion_${suggestion.status}`]()}
		</span>
	</Figure>
{/if}
