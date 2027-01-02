<script lang="ts">
	import { afterNavigate, goto, snapshot } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { ApiError } from '#lib/api/errors.js';
	import { Autosave } from '#lib/autosave.svelte.js';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import TabbedHeader from '#lib/components/TabbedHeader.svelte';
	import { selectedEnvironment } from '#lib/atelier-stock.svelte.js';
	import StockEnvironment from '#lib/components/StockEnvironment.svelte';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { UrlTab } from '#lib/url-tab.svelte.js';
	import type { PageProps } from './$types';
	import { labels, listStock, workshop } from './stock.svelte.js';
	import { listDefects } from './defects.js';
	import DefectList from './DefectList.svelte';
	import StockTable from './StockTable.svelte';

	let { data }: PageProps = $props();
	const tab = new UrlTab(labels);
	const environment = $derived(selectedEnvironment(data.environments));
	const defects = $derived(tab.current === 'products' && page.url.searchParams.get('defects'));
	const autosave = new Autosave(() => Promise.resolve());
	const stock = $derived(
		environment &&
			(defects ? listDefects(environment.id, defects) : listStock(tab.current, environment.id))
	);

	let fromProducts = $state(false);
	afterNavigate(({ from, type }) => {
		if (type === 'popstate' || type === 'enter') return;
		// Expanding a product's defects to the whole workshop replaces the same history entry.
		if (defects && from?.route.id === '/stock' && from.url.searchParams.has('defects')) return;
		fromProducts =
			!!defects && from?.route.id === '/stock' && from.url.searchParams.get('tab') === 'products';
	});

	function openTab(value: string) {
		if (!defects) tab.open(value);
		else if (fromProducts && value === 'products') history.back();
		else void goto(resolve(`/stock?tab=${value}`), { replaceState: true });
	}

	snapshot({
		reset: () => {
			if (!page.shallow) tab.current = new UrlTab(labels).current;
		},
		capture: () => ({ tab: tab.current, environment: workshop.id, fromProducts }),
		restore: (state) => {
			tab.current = state.tab;
			fromProducts = state.fromProducts;
			workshop.id ??= state.environment;
		}
	});
</script>

<svelte:head>
	<title>{defects ? m.stock_defects() : tab.label} · {m.stock()} · {m.app_name()}</title>
</svelte:head>
{#if defects}
	<PageHeader {autosave}>
		<Breadcrumb.Root>
			<Breadcrumb.List>
				<Breadcrumb.Item>
					<Breadcrumb.Link href={resolve('/stock')}>{m.stock()}</Breadcrumb.Link>
				</Breadcrumb.Item>
				<Breadcrumb.Separator />
				<Breadcrumb.Item><Breadcrumb.Page>{m.stock_defects()}</Breadcrumb.Page></Breadcrumb.Item>
			</Breadcrumb.List>
		</Breadcrumb.Root>
	</PageHeader>
{:else}
	<TabbedHeader title={m.stock()} href={resolve('/stock')} {tab} />
{/if}
<div class="flex min-w-0 flex-col gap-4 p-4 md:p-6">
	<Tabs.Root value={defects ? 'defects' : tab.current} onValueChange={openTab}>
		<Tabs.List
			class="max-sm:flex-wrap max-sm:gap-x-3 max-sm:gap-y-0 max-sm:group-data-horizontal/tabs:h-auto max-sm:[&>[role=tab]]:h-10"
		>
			{#each Object.entries(labels) as [key, label] (key)}
				<Tabs.Trigger value={key}>{label()}</Tabs.Trigger>
			{/each}
		</Tabs.List>
		<Tabs.Content value={defects ? 'defects' : tab.current} class="mt-2 space-y-4">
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
					{#if 'defects' in list}
						<DefectList {list} {autosave} onclose={() => openTab('products')} />
					{:else}
						<StockTable tab={tab.current} {list} environments={data.environments} />
					{/if}
				{:catch error}
					<p role="alert">{ApiError.message(error)}</p>
				{/await}
			{/if}
		</Tabs.Content>
	</Tabs.Root>
</div>
