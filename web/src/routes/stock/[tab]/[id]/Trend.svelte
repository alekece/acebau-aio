<script lang="ts">
	import { getAbortSignal, untrack } from 'svelte';
	import { snapshot } from '$app/navigation';
	import { page } from '$app/state';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { operations } from '#lib/api/schema.js';
	import Section from '#lib/components/Section.svelte';
	import * as Select from '#lib/components/ui/select/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { StockItem } from '../../stock.svelte.js';
	import type { PageData } from './$types';
	import StockCurve from './StockCurve.svelte';

	let {
		params,
		movement
	}: {
		params: NonNullable<PageData['reference']>;
		movement: StockItem['last_movement_id'];
	} = $props();

	type Query = NonNullable<operations['get_stock_trend']['parameters']['query']>;
	const periods = ['7', '30', '90', '365'] as const satisfies readonly Query['days'][];
	type Period = (typeof periods)[number];
	let days = $state<Period>(
		untrack(() => periods.find((value) => value === page.url.searchParams.get('days')) ?? '30')
	);
	snapshot({ capture: () => days, restore: (saved: Period) => (days = saved) });

	const trend = $derived.by(() => {
		// A count or sale on this page changes today's balance without changing the address.
		void movement;
		const query = { ...params.query, days };
		return ApiError.unwrap(
			api.GET('/api/stock/{kind}/{id}/trend', {
				params: { path: params.path, query },
				signal: getAbortSignal()
			})
		);
	});
</script>

<Section title={m.stock_trend()} padded>
	{#snippet actions()}
		<Select.Root
			type="single"
			value={days}
			onValueChange={(value: string) => {
				if (value) days = value as Period;
			}}
		>
			<Select.Trigger size="sm" aria-label={m.stock_period()}>
				{m.stock_days({ count: days })}
			</Select.Trigger>
			<Select.Content>
				{#each periods as value (value)}
					<Select.Item {value} label={m.stock_days({ count: value })} />
				{/each}
			</Select.Content>
		</Select.Root>
	{/snippet}
	{#await trend}
		<p class="min-h-56 text-sm text-muted-foreground" role="status">{m.stock_loading()}</p>
	{:then data}
		<StockCurve trend={data} kind={params.path.kind} />
	{:catch error}
		<p role="alert">{ApiError.message(error)}</p>
	{/await}
</Section>
