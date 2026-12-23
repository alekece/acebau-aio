<script lang="ts">
	import { snapshot } from '$app/navigation';
	import { resolve } from '$app/paths';
	import TabbedHeader from '#lib/components/TabbedHeader.svelte';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { UrlTab } from '#lib/url-tab.svelte.js';
	import Purchases from './Purchases.svelte';
	import Receipts from './Receipts.svelte';

	const tab = new UrlTab({ receipts: m.receipts, purchases: m.purchases });
	snapshot({ capture: () => tab.current, restore: (current) => (tab.current = current) });
</script>

<TabbedHeader title={m.accounting()} href={resolve('/accounting')} {tab} />
<div class="flex min-w-0 flex-col gap-4 p-4 md:p-6">
	<Tabs.Root value={tab.current} onValueChange={(value: string) => tab.open(value)}>
		<Tabs.List>
			<Tabs.Trigger value="receipts">{m.receipts()}</Tabs.Trigger>
			<Tabs.Trigger value="purchases">{m.purchases()}</Tabs.Trigger>
		</Tabs.List>
		<Tabs.Content value="receipts" class="mt-2 space-y-4">
			{#if tab.current === 'receipts'}<Receipts />{/if}
		</Tabs.Content>
		<Tabs.Content value="purchases" class="mt-2 space-y-4">
			{#if tab.current === 'purchases'}<Purchases />{/if}
		</Tabs.Content>
	</Tabs.Root>
</div>
