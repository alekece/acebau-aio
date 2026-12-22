<script lang="ts">
	import LightbulbIcon from '@lucide/svelte/icons/lightbulb';
	import * as Tooltip from '#lib/components/ui/tooltip/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import Figure from '#lib/components/Figure.svelte';
	import { euros, exactly } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import type { SuggestedPrice } from './products.js';

	let { suggestion, onapply }: { suggestion: SuggestedPrice; onapply?: (price: string) => void } =
		$props();

	const euro = euros();
	const signedEuro = new Intl.NumberFormat(getLocale(), {
		style: 'currency',
		currency: 'EUR',
		signDisplay: 'exceptZero'
	});
</script>

{#snippet amount(price: string, delta: string | null)}
	<span>{m.product_suggested_price_amount({ amount: exactly(euro, price) })}</span>
	{#if delta !== null}
		<span class="text-xs font-normal opacity-80">
			{exactly(signedEuro, delta).replace('-', '−')}
		</span>
	{/if}
{/snippet}

{#if onapply}
	<Tooltip.Provider delayDuration={200}>
		<Tooltip.Root>
			<Tooltip.Trigger>
				{#snippet child({ props })}
					<Button
						{...props}
						variant="outline"
						aria-disabled={suggestion.status !== 'available'}
						class="self-start px-2 text-xs aria-disabled:cursor-default aria-disabled:text-muted-foreground"
						onclick={() => {
							if (suggestion.status === 'available') onapply?.(suggestion.price);
						}}
					>
						{m.product_use_suggested_price()}
					</Button>
				{/snippet}
			</Tooltip.Trigger>
			<Tooltip.Content class="flex flex-col items-start">
				{#if suggestion.status === 'available'}
					<div class="flex items-center gap-2 font-semibold tabular-nums">
						{m.product_suggested_price()}
						{@render amount(suggestion.price, suggestion.delta)}
					</div>
					{m[`product_suggestion_${suggestion.binding_target}`]()}
				{:else}
					{m[`product_suggestion_${suggestion.status}`]()}
				{/if}
			</Tooltip.Content>
		</Tooltip.Root>
	</Tooltip.Provider>
{:else if suggestion.status === 'available'}
	<Figure
		icon={LightbulbIcon}
		label={m.product_suggested_price()}
		hint={m[`product_suggestion_${suggestion.binding_target}`]()}
	>
		<div class="flex items-center gap-2 text-lg font-semibold tabular-nums">
			{@render amount(suggestion.price, suggestion.delta)}
		</div>
	</Figure>
{:else}
	<Figure icon={LightbulbIcon} label={m.product_suggested_price()}>
		<span class="text-xs text-muted-foreground">
			{m[`product_suggestion_${suggestion.status}`]()}
		</span>
	</Figure>
{/if}
