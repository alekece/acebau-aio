<script lang="ts" module>
	export type Metric = 'price' | 'ttc' | 'cost' | 'direct' | 'reseller';
</script>

<script lang="ts">
	import { cn } from '#lib/utils.js';
	import Big from 'big.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import * as Tooltip from '#lib/components/ui/tooltip/index.js';
	import { display } from '#lib/display.svelte.js';
	import { euros, exactly } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { marginTarget, publicPriceIncludingVat, type VariantFigures } from './products.js';

	let {
		metric,
		label,
		active,
		figures,
		highlighted = $bindable(),
		locate,
		sort,
		selected
	}: {
		metric: Metric;
		label: string;
		active: Map<number, string>;
		figures: VariantFigures[];
		highlighted: number[];
		locate: (id: number) => void;
		sort: (metric: Metric) => void;
		selected: boolean;
	} = $props();

	const euro = euros();
	const percent = new Intl.NumberFormat(getLocale(), {
		style: 'percent',
		maximumFractionDigits: 1
	});
	const channel = $derived(metric === 'direct' || metric === 'reseller' ? metric : null);
	const target = $derived(channel ? display[`${channel}_target_margin`] : undefined);
	let width = $state(0);

	const points = $derived(
		figures
			.flatMap((figure) => {
				const id = figure.product_variant_id;
				const sku = active.get(id);
				const margin = channel ? figure[`${channel}_margin`] : null;
				// VAT scales all prices equally, so the two price charts share their positions.
				const amount = channel
					? margin?.rate
					: metric === 'cost'
						? figure.manufacturing_cost?.total
						: figure.price;
				if (!sku || amount == null) return [];
				const value = new Big(amount);
				const bound = figure.complete ? '' : margin ? '≤ ' : metric === 'cost' ? '≥ ' : '';
				const text =
					metric === 'ttc'
						? publicPriceIncludingVat(amount)
						: exactly(margin ? percent : euro, amount);
				const color =
					margin && value.lt(0)
						? 'bg-destructive'
						: margin?.under_target
							? 'bg-warning'
							: 'bg-foreground';
				return [{ id, value, color, text: `${sku} · ${bound}${text}` }];
			})
			.sort((a, b) => a.value.cmp(b.value))
	);

	const range = $derived.by(() => {
		const low = points[0]?.value;
		const high = points.at(-1)?.value;
		if (!low || !high || low.eq(high)) return;
		const min = target !== undefined && low.gt(target) ? new Big(target) : low;
		const max = target !== undefined && high.lt(target) ? new Big(target) : high;
		const position = (value: Big) =>
			value.minus(min).times(80).div(max.minus(min)).plus(10).toNumber();
		// Group neighbours less than one marker apart, keeping every SKU reachable from the group.
		const groups: { left: number; items: typeof points }[] = [];
		for (const point of points) {
			const left = position(point.value);
			const previous = groups.at(-1);
			if (previous && (left - previous.left) * width < 16 * 100) previous.items.push(point);
			else groups.push({ left, items: [point] });
		}
		return {
			groups,
			from: position(low),
			to: position(high),
			target: target === undefined ? null : position(new Big(target))
		};
	});
</script>

{#if points.length}
	<Button
		variant="ghost"
		class="absolute inset-0 size-full cursor-pointer rounded-lg hover:bg-muted/30 aria-pressed:ring-1 aria-pressed:ring-primary"
		aria-label={m.variant_sort_by({ label })}
		aria-pressed={selected}
		onclick={() => sort(metric)}
	/>
{/if}
{#if range}
	<div class="relative mx-1 mt-auto h-5 tracking-normal" bind:clientWidth={width}>
		<div class="absolute inset-x-0 top-1/2 h-0.5 -translate-y-1/2 rounded-full bg-border">
			<div
				class="absolute h-full bg-muted-foreground/60"
				style:left={`${range.from}%`}
				style:width={`${range.to - range.from}%`}
			></div>
		</div>
		<Tooltip.Provider delayDuration={100}>
			{#if range.target !== null && channel}
				<Tooltip.Root>
					<Tooltip.Trigger
						type="button"
						class="absolute top-1/2 h-6 w-0.5 -translate-1/2 rounded-full bg-primary after:absolute after:-inset-1"
						style={`left:${range.target}%`}
						aria-label={marginTarget(channel)}
					/>
					<Tooltip.Content>{marginTarget(channel)}</Tooltip.Content>
				</Tooltip.Root>
			{/if}
			{#each range.groups as group (group.items[0].id)}
				{const items = $derived(group.items)}
				{const ids = $derived(items.map((i) => i.id))}
				{const text = $derived(items.map((i) => i.text).join('\n'))}
				{const marker = $derived([
					'relative cursor-pointer rounded-full ring-offset-1 ring-offset-card after:absolute after:-inset-1 focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none',
					items[0].color,
					items.length > 1 ? 'size-4 text-[10px] text-background' : 'size-2',
					ids.some((id) => highlighted.includes(id)) && 'ring-2 ring-primary'
				])}
				<div
					role="presentation"
					class="absolute top-1/2 flex -translate-1/2 items-center justify-center"
					style:left={`${group.left}%`}
					onpointerenter={() => (highlighted = ids)}
					onpointerleave={() => (highlighted = [])}
					onfocusin={() => (highlighted = ids)}
					onfocusout={() => (highlighted = [])}
				>
					<Tooltip.Root>
						{#if items.length === 1}
							<Tooltip.Trigger
								type="button"
								aria-label={text}
								class={cn(marker)}
								onclick={() => locate(items[0].id)}
							/>
						{:else}
							<DropdownMenu.Root>
								<DropdownMenu.Trigger>
									{#snippet child({ props })}
										<Tooltip.Trigger {...props} type="button" aria-label={text} class={cn(marker)}>
											{items.length}
										</Tooltip.Trigger>
									{/snippet}
								</DropdownMenu.Trigger>
								<DropdownMenu.Content onCloseAutoFocus={(event: Event) => event.preventDefault()}>
									{#each items as item (item.id)}
										<DropdownMenu.Item onSelect={() => locate(item.id)}>
											{item.text}
										</DropdownMenu.Item>
									{/each}
								</DropdownMenu.Content>
							</DropdownMenu.Root>
						{/if}
						<Tooltip.Content class="whitespace-pre-line">{text}</Tooltip.Content>
					</Tooltip.Root>
				</div>
			{/each}
		</Tooltip.Provider>
	</div>
{/if}
