<script lang="ts">
	import { snapshot } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { ApiError } from '#lib/api/errors.js';
	import TabbedHeader from '#lib/components/TabbedHeader.svelte';
	import { selectedEnvironment } from '#lib/atelier-stock.svelte.js';
	import StockEnvironment from '#lib/components/StockEnvironment.svelte';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { UrlTab } from '#lib/url-tab.svelte.js';
	import type { PageProps } from './$types';
	import { labels, listStock, workshop } from './stock.svelte.js';
	import StockTable from './StockTable.svelte';

	let { data }: PageProps = $props();
	const tab = new UrlTab(labels);
	const environment = $derived(selectedEnvironment(data.environments));
	const stock = $derived(environment && listStock(tab.current, environment.id));

	snapshot({
		reset: () => {
			if (!page.shallow) tab.current = new UrlTab(labels).current;
		},
		capture: () => ({ tab: tab.current, environment: workshop.id }),
		restore: (state) => {
			tab.current = state.tab;
			workshop.id ??= state.environment;
		}
	});
</script>

<svelte:head><title>{tab.label} · {m.stock()} · {m.app_name()}</title></svelte:head>
<TabbedHeader title={m.stock()} href={resolve('/stock')} {tab} />
<div class="flex min-w-0 flex-col gap-4 p-4 md:p-6">
	<Tabs.Root value={tab.current} onValueChange={(value: string) => tab.open(value)}>
		<Tabs.List
			class="max-sm:flex-wrap max-sm:gap-x-3 max-sm:gap-y-0 max-sm:group-data-horizontal/tabs:h-auto max-sm:[&>[role=tab]]:h-10"
		>
			{#each Object.entries(labels) as [key, label] (key)}
				<Tabs.Trigger value={key}>{label()}</Tabs.Trigger>
			{/each}
		</Tabs.List>
		<Tabs.Content value={tab.current} class="mt-2 space-y-4">
			{#if data.error}
				<p role="alert">{ApiError.message(data.error)}</p>
			{:else if !data.environments.length}
				<p class="text-muted-foreground">{m.environment_none()}</p>
			{:else}
				<StockEnvironment environments={data.environments} />
			{/if}
			{#if stock}
				{#await stock}
					<p class="text-muted-foreground" role="status">{m.stock_loading()}</p>
				{:then list}
					<StockTable tab={tab.current} {list} environments={data.environments} />
				{:catch error}
					<p role="alert">{ApiError.message(error)}</p>
				{/await}
			{/if}
		</Tabs.Content>
	</Tabs.Root>
</div>
