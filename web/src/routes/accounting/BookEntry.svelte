<script lang="ts">
	import type { Snippet } from 'svelte';
	import { afterNavigate, goto, snapshot } from '$app/navigation';
	import { resolve } from '$app/paths';

	import PageHeader from '#lib/components/PageHeader.svelte';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import { m } from '#lib/paraglide/messages.js';

	let {
		book,
		title,
		children
	}: { book: 'receipts' | 'purchases'; title?: string; children: Snippet<[() => void]> } = $props();
	const label = $derived(book === 'receipts' ? m.receipts() : m.finance_purchases());
	const href = $derived(
		book === 'receipts' ? resolve('/accounting?tab=receipts') : resolve('/accounting?tab=purchases')
	);
	let fromList = $state(false);

	snapshot({ capture: () => fromList, restore: (value: boolean) => (fromList = value) });
	afterNavigate(({ from, to, type }) => {
		if (type !== 'enter' && type !== 'popstate')
			fromList =
				from?.route.id === '/accounting' && to?.url.searchParams.get('from') !== 'overview';
	});
	function back() {
		if (fromList) history.back();
		else void goto(href);
	}
</script>

<svelte:head><title>{title ?? label} · {m.app_name()}</title></svelte:head>
<PageHeader>
	<Breadcrumb.Root>
		<Breadcrumb.List class="flex-nowrap">
			<Breadcrumb.Item class="max-md:hidden">
				<Breadcrumb.Link href={resolve('/accounting')}>{m.accounting()}</Breadcrumb.Link>
			</Breadcrumb.Item>
			<Breadcrumb.Separator class="max-md:hidden" />
			<Breadcrumb.Item>
				<Breadcrumb.Link
					{href}
					onclick={(event: MouseEvent) => {
						if (fromList && !event.ctrlKey && !event.metaKey && !event.shiftKey && !event.altKey) {
							event.preventDefault();
							back();
						}
					}}
				>
					{label}
				</Breadcrumb.Link>
			</Breadcrumb.Item>
			{#if title}<Breadcrumb.Separator /><Breadcrumb.Item class="min-w-0">
					<Breadcrumb.Page class="truncate">{title}</Breadcrumb.Page>
				</Breadcrumb.Item>{/if}
		</Breadcrumb.List>
	</Breadcrumb.Root>
</PageHeader>
{@render children(back)}
