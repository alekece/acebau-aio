<script lang="ts">
	import Big from 'big.js';

	import type { components } from '#lib/api/schema.js';
	import Hint from '#lib/components/Hint.svelte';
	import { Input } from '#lib/components/ui/input/index.js';
	import { exactly } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { quantity, type StockItem } from '../../stock.svelte.js';

	let { trend, kind }: { trend: components['schemas']['StockTrend']; kind: StockItem['kind'] } =
		$props();

	const date = new Intl.DateTimeFormat(getLocale(), { dateStyle: 'medium', timeZone: 'UTC' });
	const short = new Intl.DateTimeFormat(getLocale(), {
		day: 'numeric',
		month: 'short',
		timeZone: 'UTC'
	});
	const axis = new Intl.NumberFormat(getLocale(), { maximumFractionDigits: 28 });
	const compactAxis = new Intl.NumberFormat(getLocale(), {
		notation: 'scientific',
		maximumSignificantDigits: 2
	});
	const cover = new Intl.NumberFormat(getLocale(), {
		style: 'unit',
		unit: 'day',
		maximumFractionDigits: 0
	});
	const days = $derived(trend.days);
	const finished = $derived(kind === 'product_variant');
	const last = $derived(finished ? trend.last_sale : trend.last_withdrawal);

	function amount(value: string | null) {
		const count = quantity(value, trend.unit);
		return value !== null && trend.unit === 'piece' ? m.stock_pieces_short({ count }) : count;
	}

	const curve = $derived.by(() => {
		let maximum = new Big(0);
		for (const { physical } of days)
			if (physical !== null && maximum.lt(physical)) maximum = new Big(physical);

		let half = maximum.eq(0) ? new Big(1) : maximum.times('0.5').prec(2, Big.roundUp);
		if (trend.unit === 'piece') half = half.round(0, Big.roundUp);
		const ceiling = half.times(2);
		const heights = days.map(({ physical }) =>
			physical === null ? null : ceiling.minus(physical).times(100).div(ceiling).toFixed()
		);
		// A day in another unit can fall between two runs of known balances.
		const segments = [];
		let line = '';
		let start = 0;
		for (const [i, y] of heights.entries()) {
			if (y === null) continue;
			if (!line) start = i;
			line += (line ? 'V' + y : 'M' + i + ' ' + y) + 'H' + (i + 1);
			if (heights[i + 1] == null) {
				segments.push({ start, line, area: line + 'V100H' + start + 'Z' });
				line = '';
			}
		}
		return {
			ticks: [ceiling, half, new Big(0)].map((tick) => {
				const label = exactly(axis, tick);
				return label.length > 9 ? exactly(compactAxis, tick) : label;
			}),
			heights,
			segments
		};
	});

	let index = $derived(days.length - 1);
	const inspected = $derived(days[index]);
	const day = $derived(date.format(new Date(inspected.date)));
	const unknown = $derived(
		index === days.length - 1 ? m.stock_uncounted() : m.stock_past_unknown()
	);
	function position(dayIndex: number) {
		return ((dayIndex + 0.5) * 100) / days.length + '%';
	}
	const x = $derived(position(index));
	const y = $derived(curve.heights[index]);

	let slider = $state<HTMLInputElement | null>(null);
	function inspect(event: PointerEvent & { currentTarget: HTMLDivElement }) {
		// The native thumb insets the range, but each calendar day fills an equal slice of the graph.
		if (event.type === 'pointerdown') {
			event.preventDefault();
			slider?.focus({ preventScroll: true });
			event.currentTarget.setPointerCapture(event.pointerId);
		}
		const bounds = event.currentTarget.getBoundingClientRect();
		const position = (event.clientX - bounds.left) / bounds.width;
		index = Math.max(0, Math.min(days.length - 1, Math.floor(position * days.length)));
	}
</script>

{#snippet metric(label: string, value: string, hint?: string)}
	<div class="min-w-0 space-y-1">
		<dt class="flex items-center gap-1.5 text-xs text-muted-foreground">
			{label}{#if hint}<Hint {hint} />{/if}
		</dt>
		<dd class="text-[0.9375rem] font-semibold wrap-anywhere tabular-nums">{value}</dd>
	</div>
{/snippet}

<dl class="grid grid-cols-2 gap-3 sm:flex sm:flex-wrap sm:gap-x-8">
	{@render metric(m.stock_incoming(), amount(trend.receipts))}
	{@render metric(m.stock_outgoing(), amount(trend.withdrawals))}
	{#if kind === 'filament' || kind === 'material'}
		{@render metric(
			m.stock_cover(),
			trend.cover_days === null ? '—' : exactly(cover, trend.cover_days),
			m.stock_cover_hint()
		)}
	{/if}
	{@render metric(
		finished ? m.stock_last_sale() : m.stock_last_withdrawal(),
		last ? date.format(new Date(last)) : '—'
	)}
</dl>

<div class="mt-4 flex flex-col gap-1.5 text-xs tabular-nums sm:flex-row sm:items-center sm:gap-6">
	<time datetime={inspected.date} class="min-w-24">{day}</time>
	<span class="flex min-w-0 items-center gap-1.5">
		<span class="h-0.5 w-4 bg-primary"></span>
		<span class="shrink-0 text-muted-foreground">{m.stock_physical()}</span>
		<strong class="wrap-anywhere">{amount(inspected.physical)}</strong>
	</span>
</div>

<div class="mt-6 flex h-44 gap-2 text-[0.6875rem] text-muted-foreground">
	<div class="flex min-w-9 flex-col justify-between pb-9 text-right tabular-nums">
		{#each curve.ticks as tick (tick)}
			<span class="h-0"><span class="block -translate-y-1/2">{tick}</span></span>
		{/each}
	</div>
	<div
		role="presentation"
		onpointerdown={inspect}
		onpointermove={inspect}
		class="relative mb-9 min-w-0 flex-1 cursor-crosshair touch-pan-y rounded-sm has-focus-visible:ring-2 has-focus-visible:ring-ring has-focus-visible:ring-offset-2"
	>
		<div aria-hidden="true" class="absolute inset-0 flex flex-col justify-between">
			<div class="border-t border-dashed"></div>
			<div class="border-t border-dashed"></div>
			<div class="border-t"></div>
		</div>
		<svg
			class="absolute inset-0 size-full text-primary"
			aria-hidden="true"
			viewBox="0 0 {days.length} 100"
			preserveAspectRatio="none"
		>
			{#each curve.segments as segment (segment.start)}
				<path d={segment.area} fill="currentColor" fill-opacity="0.07" />
				<path
					d={segment.line}
					fill="none"
					stroke="currentColor"
					stroke-width="2"
					vector-effect="non-scaling-stroke"
				/>
			{/each}
		</svg>
		<div
			class="absolute inset-y-0 border-l border-dashed border-foreground/30"
			style:left={x}
		></div>
		{#if y !== null}
			<span
				class="absolute size-2 -translate-x-1/2 -translate-y-1/2 rounded-full border border-background bg-primary"
				style:left={x}
				style:top={y + '%'}
			></span>
		{/if}
		<Input
			type="range"
			bind:ref={slider}
			min={0}
			max={days.length - 1}
			step={1}
			value={index}
			class="pointer-events-none absolute inset-0 size-full opacity-0"
			aria-label={m.stock_daily_balance()}
			aria-valuetext={day +
				' · ' +
				(inspected.physical === null ? unknown : amount(inspected.physical))}
			oninput={(event: Event & { currentTarget: HTMLInputElement }) =>
				(index = event.currentTarget.valueAsNumber)}
		/>
		{#each [3, days.length === 7 ? 7 : 6] as count (count)}
			<div
				aria-hidden="true"
				class="pointer-events-none absolute inset-x-0 top-full mt-2 {count === 3
					? 'sm:hidden'
					: 'hidden sm:block'}"
			>
				{#each Array.from( { length: count }, (_, i) => Math.round((i * (days.length - 1)) / (count - 1)) ) as tick (tick)}
					<span
						class="absolute -translate-x-1/2 whitespace-nowrap"
						style:left={'clamp(1.5rem, ' + position(tick) + ', 100% - 1.5rem)'}
					>
						{short.format(new Date(days[tick].date))}
					</span>
				{/each}
			</div>
		{/each}
	</div>
</div>
