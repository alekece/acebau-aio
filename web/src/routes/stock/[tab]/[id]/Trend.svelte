<script lang="ts">
	import { getAbortSignal, untrack } from 'svelte';
	import { snapshot } from '$app/navigation';
	import { page } from '$app/state';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import PeriodPicker from '../../Period.svelte';
	import Section from '#lib/components/Section.svelte';

	import { m } from '#lib/paraglide/messages.js';
	import { periods, type Period, type StockItem } from '../../stock.svelte.js';
	import type { PageData } from './$types';
	import StockCurve from './StockCurve.svelte';

	let {
		params,
		movement
	}: {
		params: NonNullable<PageData['reference']>;
		movement: StockItem['last_movement_id'];
	} = $props();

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
		<PeriodPicker {days} onchange={(period: Period) => (days = period)} />
	{/snippet}
	{#await trend}
		<p class="min-h-56 text-sm text-muted-foreground" role="status">{m.stock_loading()}</p>
	{:then data}
		<StockCurve trend={data} kind={params.path.kind} />
	{:catch error}
		<p role="alert">{ApiError.message(error)}</p>
	{/await}
</Section>
