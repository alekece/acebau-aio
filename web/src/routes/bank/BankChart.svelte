<script lang="ts">
	import Big from 'big.js';
	import { parseDate } from '@internationalized/date';
	import SwatchDot from '#lib/components/SwatchDot.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { exactly } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { periodLabel } from '../declarations/declarations.js';
	import type { Bank } from './bank.js';

	let { series, period = $bindable() }: { series: Bank['history']; period: string } = $props();
	const month = $derived(series.find((row) => row.period === period) ?? series[0]);
	const labels = $derived({
		incoming: m.bank_import_incoming(),
		outgoing: m.bank_import_outgoing(),
		balance: m.bank_balance()
	});
	const currency = $derived(
		new Intl.NumberFormat(getLocale(), { style: 'currency', currency: month.currency })
	);
	const short = new Intl.DateTimeFormat(getLocale(), { month: 'short', timeZone: 'UTC' });
	const values = $derived.by(() => {
		let min = new Big(0);
		let max = new Big(0);
		for (const { incoming, outgoing, balance } of series) {
			for (const value of [incoming, outgoing, balance]) {
				if (min.gt(value)) min = new Big(value);
				if (max.lt(value)) max = new Big(value);
			}
		}
		const range = max.minus(min);
		const step = range.eq(0)
			? new Big(1)
			: range.div(4).round(Math.max(0, 1 - range.e), Big.roundUp);
		const first = min.div(step).round(0, Big.roundUp);
		const count = max.div(step).round(0, Big.roundUp).minus(first).toNumber() || 4;
		const ticks = Array.from({ length: count + 1 }, (_, i) => step.times(first.plus(i)));
		const scale = (value: string) => new Big(value).div(step).minus(first).times(100).div(count);
		const bars = series.map((row, i) => {
			const description = (Object.keys(labels) as (keyof typeof labels)[])
				.map((key) => labels[key] + ' ' + exactly(currency, row[key]))
				.join(' · ');
			return {
				...row,
				description: periodLabel(row.period) + ' · ' + description,
				x: ((i + 0.5) * 100) / series.length,
				y: new Big(100).minus(scale(row.balance)).toString()
			};
		});
		return { ticks, scale, bars, zero: scale('0') };
	});
</script>

<div class="flex flex-wrap gap-4 text-xs">
	{#each ['incoming', 'outgoing', 'balance'] as key (key)}
		{const field = $derived(key as keyof typeof labels)}
		<div class="space-y-1">
			<span class="flex items-center gap-1.5 text-muted-foreground">
				{#if field === 'balance'}
					<span class="flex h-0.5 w-5 items-center justify-center bg-foreground">
						<span class="size-1.5 rounded-full bg-foreground"></span>
					</span>
				{:else}
					<SwatchDot
						class={field === 'incoming'
							? 'size-2.5 border-none bg-success'
							: 'size-2.5 border-none bg-destructive'}
					/>
				{/if}
				{labels[field]}
			</span>
			<p class="text-base font-semibold tabular-nums">{exactly(currency, month[field])}</p>
		</div>
	{/each}
</div>
<div class="mt-7 flex h-80 gap-3 text-xs text-muted-foreground">
	<div class="flex flex-col-reverse justify-between pb-8">
		{#each values.ticks as tick (tick.toString())}
			<span class="h-0 whitespace-nowrap">
				<span class="block -translate-y-1/2">{exactly(currency, tick)}</span>
			</span>
		{/each}
	</div>
	<div class="relative min-w-0 flex-1 overflow-x-auto">
		<div class="absolute inset-0 bottom-8 flex" style:min-width={series.length * 38 + 'px'}>
			<div class="absolute inset-0 flex flex-col-reverse justify-between">
				{#each values.ticks as tick (tick.toString())}<div
						class="border-t border-dashed"
					></div>{/each}
			</div>
			{#each values.bars as bar (bar.period)}
				<Button
					variant="ghost"
					noRipple
					class="relative h-full min-w-0 flex-1 rounded-none p-0 hover:bg-muted/60 focus-visible:ring-inset aria-pressed:bg-muted/50"
					aria-label={bar.description}
					title={bar.description}
					aria-pressed={bar.period === period}
					onclick={() => (period = bar.period)}
				>
					<span class="absolute inset-0 mx-auto flex max-w-6 items-end gap-0.5">
						{#each [bar.incoming, bar.outgoing] as value, index (index)}
							<span
								class={[
									'relative flex-1 rounded-t-full',
									index === 0 ? 'bg-success' : 'bg-destructive'
								]}
								style:bottom={values.zero.toString() + '%'}
								style:height={values.scale(value).minus(values.zero).toString() + '%'}
							></span>
						{/each}
					</span>
					<span class="absolute top-full mt-2 text-xs capitalize">
						{short.format(new Date(bar.period))}
					</span>
				</Button>
			{/each}
			<svg
				class="pointer-events-none absolute inset-0 size-full text-foreground"
				aria-hidden="true"
				viewBox="0 0 100 100"
				preserveAspectRatio="none"
			>
				{#each values.bars as point, index (point.period)}
					{const previous = $derived(values.bars[index - 1])}
					{#if previous && parseDate(previous.period)
							.add({ months: 1 })
							.toString() === point.period}
						<line
							x1={previous.x}
							y1={previous.y}
							x2={point.x}
							y2={point.y}
							stroke="currentColor"
							stroke-width="2"
							vector-effect="non-scaling-stroke"
						/>
					{/if}
				{/each}
			</svg>
			{#each values.bars as dot (dot.period)}
				<span
					class={[
						'pointer-events-none absolute -translate-x-1/2 -translate-y-1/2 rounded-full border border-background bg-foreground',
						dot.period === period ? 'size-3' : 'size-2'
					]}
					style:left={dot.x + '%'}
					style:top={dot.y + '%'}
				></span>
			{/each}
		</div>
	</div>
</div>
