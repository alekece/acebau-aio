<script lang="ts">
	import { snapshot } from '$app/navigation';
	import { page } from '$app/state';
	import { resolve } from '$app/paths';
	import TabbedHeader from '#lib/components/TabbedHeader.svelte';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { UrlTab } from '#lib/url-tab.svelte.js';
	import Overview from './Overview.svelte';
	import Purchases from './Purchases.svelte';
	import Receipts from './Receipts.svelte';
	import Invoices from '../invoices/Invoices.svelte';

	const labels = {
		overview: m.overview,
		invoices: m.invoices,
		receipts: m.receipts,
		purchases: m.finance_purchases
	};
	const tab = new UrlTab(labels);
	snapshot({
		reset: () => {
			if (!page.shallow) tab.current = new UrlTab(labels).current;
		},
		capture: () => tab.current,
		restore: (current) => (tab.current = current)
	});
</script>

<svelte:head><title>{tab.label} · {m.accounting()} · {m.app_name()}</title></svelte:head>
<TabbedHeader title={m.accounting()} href={resolve('/accounting')} {tab} />
<div class="flex min-w-0 flex-col gap-4 p-4 md:p-6">
	<Tabs.Root value={tab.current} onValueChange={(value: string) => tab.open(value)}>
		<Tabs.List
			class="max-sm:flex-wrap max-sm:gap-x-3 max-sm:gap-y-0 max-sm:group-data-horizontal/tabs:h-auto max-sm:[&>[role=tab]]:h-10"
		>
			<Tabs.Trigger value="overview">{m.overview()}</Tabs.Trigger>
			<Tabs.Trigger value="invoices">{m.invoices()}</Tabs.Trigger>
			{#if tab.current === 'receipts'}
				<Tabs.Trigger value="receipts">{m.receipts()}</Tabs.Trigger>
			{/if}
			<Tabs.Trigger value="purchases">{m.finance_purchases()}</Tabs.Trigger>
		</Tabs.List>
		<Tabs.Content value="overview" class="mt-2 space-y-4">
			{#if tab.current === 'overview'}<Overview />{/if}
		</Tabs.Content>
		<Tabs.Content value="invoices" class="mt-2 space-y-4">
			{#if tab.current === 'invoices'}<Invoices />{/if}
		</Tabs.Content>
		<Tabs.Content value="receipts" class="mt-2 space-y-4">
			{#if tab.current === 'receipts'}<Receipts />{/if}
		</Tabs.Content>
		<Tabs.Content value="purchases" class="mt-2 space-y-4">
			{#if tab.current === 'purchases'}<Purchases />{/if}
		</Tabs.Content>
	</Tabs.Root>
</div>
