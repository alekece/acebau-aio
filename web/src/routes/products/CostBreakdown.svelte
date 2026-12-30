<script lang="ts">
	import Big from 'big.js';
	import type { components } from '#lib/api/schema.js';
	import Section from '#lib/components/Section.svelte';
	import { euros, exactly } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';

	let { split, complete }: { split: components['schemas']['CostSplit']; complete: boolean } =
		$props();

	const euro = euros();
	const percent = new Intl.NumberFormat(getLocale(), { style: 'percent' });
	const parts = $derived.by(() => {
		let start = new Big(0);
		return [
			{ label: m.figure_printing(), amount: split.printing, color: 'text-primary' },
			{ label: m.components_tab_materials(), amount: split.materials, color: 'text-chart-2' },
			{ label: m.product_labour_cost(), amount: split.labour, color: 'text-chart-4' },
			{ label: m.recipe_packaging(), amount: split.packaging, color: 'text-chart-1' }
		].map((part) => {
			const share = new Big(split.total).gt(0) ? new Big(part.amount).div(split.total) : new Big(0);
			const arc = share.times(100);
			const offset = start.times(-1);
			start = start.plus(arc);
			return { ...part, offset, arc, share };
		});
	});
	let active = $state<number | null>(null);
	const selected = $derived(active === null ? null : parts[active]);
</script>

<Section title={m.figure_cost_breakdown()} padded class="md:col-span-2 xl:col-span-1">
	<div class="@container flex flex-1 flex-col justify-center gap-2">
		<div
			class="grid items-center gap-3 @min-[330px]:grid-cols-[minmax(108px,0.65fr)_minmax(200px,1fr)]"
		>
			<div class="relative mx-auto w-full max-w-36">
				<svg
					viewBox="0 0 128 128"
					class="size-full -rotate-90"
					fill="none"
					stroke-width="16"
					aria-hidden="true"
				>
					<circle r="51" cx="64" cy="64" class="stroke-muted" />
					{#each parts as part, index (part.label)}
						{#if part.arc.gt(0)}
							<circle
								r="51"
								cx="64"
								cy="64"
								role="presentation"
								pathLength="100"
								stroke="currentColor"
								class={[
									part.color,
									'transition-opacity',
									selected && selected !== part && 'opacity-30'
								]}
								stroke-dasharray={`${part.arc.toFixed()} 100`}
								stroke-dashoffset={part.offset.toFixed()}
								onpointerenter={() => (active = index)}
								onpointerleave={() => (active = null)}
							/>
						{/if}
					{/each}
				</svg>
				<div
					aria-hidden="true"
					class="pointer-events-none absolute inset-0 flex flex-col items-center justify-center text-center text-xs"
				>
					<span class="max-w-3/4 text-[10px] leading-tight text-muted-foreground">
						{selected?.label ?? m.figure_total()}
					</span>
					<span class="font-semibold tabular-nums">
						{!selected && !complete ? '≥ ' : ''}{exactly(euro, selected?.amount ?? split.total)}
					</span>
				</div>
			</div>
			<dl class="grid gap-1">
				{#each parts as part, index (part.label)}
					<div
						role="group"
						class={[
							'flex items-center gap-1.5 py-1 text-xs tabular-nums transition-opacity',
							{ 'opacity-50': selected && selected !== part }
						]}
						onpointerenter={() => (active = index)}
						onpointerleave={() => (active = null)}
					>
						<dt class="mr-auto flex items-center gap-1.5">
							<span class={['size-2.5 shrink-0 rounded-xs bg-current', part.color]}></span>
							{part.label}
						</dt>
						<span class="text-muted-foreground">
							{part.share.gt(0) && part.share.lt('0.005')
								? '< ' + exactly(percent, '0.01')
								: exactly(percent, part.share)}
						</span>
						<dd class="min-w-14 text-right font-medium wrap-anywhere">
							{exactly(euro, part.amount)}
						</dd>
					</div>
				{/each}
			</dl>
		</div>
		{#if !complete}
			<p class="text-xs text-muted-foreground">{m.figure_cost_missing_recipe_lines()}</p>
		{/if}
	</div>
</Section>
