<script lang="ts">
	import Big from 'big.js';
	import SwatchDot from '#lib/components/SwatchDot.svelte';
	import type { components } from '#lib/api/schema.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { exactly } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { periodLabel } from '../declarations/declarations.js';
	import { money } from './book.js';
	let {
		monthly,
		activity,
		activities,
		period,
		metric = $bindable(),
		choose
	}: {
		monthly: components['schemas']['PeriodIndicators'][];
		activity: string;
		activities: string[];
		period: string;
		metric: string;
		choose: (date: string) => void;
	} = $props();

	const colors = [
		'var(--primary)',
		'var(--info)',
		'var(--warning)',
		'var(--success)',
		'var(--chart-2)'
	];
	const labels = $derived(
		metric === 'turnover'
			? activity
				? [activity]
				: activities
			: metric === 'net'
				? [m.overview_net()]
				: activity
					? [m.overview_collected(), m.overview_charges()]
					: [m.overview_vat(), m.overview_urssaf()]
	);
	const yearly = $derived(!period);
	const bars = $derived(
		monthly
			.filter((row) => row.period.startsWith(period.slice(0, 4)))
			.map(({ period, indicators: t, activities: rows }) => {
				const values =
					metric === 'turnover'
						? labels.map((name) => rows.find((r) => r.activity === name)?.turnover ?? '0')
						: metric === 'net'
							? [t.net_income]
							: [t.vat, t.urssaf];
				const description = values
					.map((v, i) => labels[i] + ' ' + (v == null ? m.declaration_missing() : money(v)))
					.join(' · ');
				return {
					period,
					values,
					description: (yearly ? period.slice(0, 4) : periodLabel(period)) + ' · ' + description,
					extent: metric === 'turnover' ? [t.turnover] : values
				};
			})
	);
	const axis = $derived.by(() => {
		let low = new Big(0);
		let high = new Big(0);
		for (const bar of bars)
			for (const value of bar.extent) {
				if (value == null) continue;
				if (low.gt(value)) low = new Big(value);
				if (high.lt(value)) high = new Big(value);
			}
		const span = high.minus(low);
		const step = span.eq(0) ? new Big(1) : span.div(4).round(Math.max(0, 1 - span.e), Big.roundUp);
		const first = low.div(step).round(0, Big.roundUp);
		const count = high.div(step).round(0, Big.roundUp).minus(first).toNumber() || 4;
		const ticks = Array.from({ length: count + 1 }, (_, i) => step.times(first.plus(i)));
		const scale = (value: string | Big) => new Big(value).div(step.times(count)).times(100);
		return { ticks, scale, zero: scale(ticks[0].abs()) };
	});
	const compact = new Intl.NumberFormat(getLocale(), {
		style: 'currency',
		currency: 'EUR',
		notation: 'compact',
		maximumFractionDigits: 2
	});
	const short = new Intl.DateTimeFormat(getLocale(), { month: 'short', timeZone: 'UTC' });
</script>

<section class="flex min-w-0 flex-col rounded-xl border p-4 xl:p-5">
	<div class="flex flex-wrap items-center justify-between gap-2">
		<Tabs.Root bind:value={metric} class="min-w-0">
			<Tabs.List variant="default" class="max-w-full">
				<Tabs.Trigger value="turnover" class="text-xs md:text-[13px]">
					{m.overview_turnover()}
				</Tabs.Trigger>
				<Tabs.Trigger value="net" class="text-xs md:text-[13px]">{m.overview_net()}</Tabs.Trigger>
				<Tabs.Trigger value="payments" class="text-xs md:text-[13px]">
					{activity ? m.overview_amounts() : m.overview_payments()}
				</Tabs.Trigger>
			</Tabs.List>
		</Tabs.Root>
		<div class="flex flex-wrap gap-3 text-xs">
			{#each labels as label, i (i)}<span class="wrap-anywhere">
					<SwatchDot color={colors[i % colors.length]} class="mr-1.5 size-2.5" />{label}
				</span>{/each}
		</div>
	</div>
	<div class="mt-6 flex min-h-76 flex-1 gap-2 text-xs text-muted-foreground">
		<div class="flex flex-col-reverse justify-between pb-7">
			{#each axis.ticks as tick, i (i)}<span class="h-0 leading-none whitespace-nowrap">
					<span class="block -translate-y-1/2">{exactly(compact, tick)}</span>
				</span>{/each}
		</div>
		<div class="relative min-w-0 flex-1 overflow-x-auto">
			<div class="absolute inset-0 flex pb-7" style:min-width={bars.length * 24 + 'px'}>
				<div class="absolute inset-0 bottom-7 flex flex-col-reverse justify-between">
					{#each axis.ticks as tick (tick.toString())}<div
							class="border-t border-dashed"
						></div>{/each}
				</div>
				{#each bars as bar, i (bar.period)}
					{const active = $derived(bar.period.slice(0, 7) === period)}
					<Button
						variant="ghost"
						noRipple
						class="relative h-full min-w-0 flex-1 rounded-none p-0 hover:bg-muted/60 focus-visible:ring-inset aria-pressed:bg-muted"
						aria-label={bar.description}
						title={bar.description}
						aria-pressed={active}
						onclick={() =>
							choose(yearly ? bar.period.slice(0, 4) : active ? period.slice(0, 4) : bar.period)}
					>
						<span
							class={[
								'absolute inset-0 mx-auto flex max-w-4 overflow-hidden rounded-t-sm',
								metric === 'turnover' && 'flex-col-reverse'
							]}
						>
							{#each bar.values as value, j (j)}
								{#if value == null}<span
										class="flex-1 self-end text-xs"
										title={m.declaration_missing()}
									>
										—
									</span>
								{:else}
									{const height = $derived(axis.scale(value))}
									<span
										class={['w-full', metric !== 'turnover' && 'relative self-end']}
										style:bottom={(height.lt(0) ? axis.zero.plus(height) : axis.zero).toString() +
											'%'}
										style:height={height.abs().toString() + '%'}
										style:background={colors[j % colors.length]}
									></span>
								{/if}
							{/each}
						</span>
						<span
							class={[
								'absolute top-full mt-2 text-[11px] capitalize',
								!yearly && i % 3 !== 0 && 'max-md:hidden'
							]}
						>
							{yearly ? bar.period.slice(0, 4) : short.format(new Date(bar.period))}
						</span>
					</Button>
				{/each}
			</div>
		</div>
	</div>
</section>
