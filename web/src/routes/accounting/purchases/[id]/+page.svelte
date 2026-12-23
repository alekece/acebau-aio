<script lang="ts">
	import { afterNavigate, goto, snapshot } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { ApiError } from '#lib/api/errors.js';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import { m } from '#lib/paraglide/messages.js';

	import PurchaseForm from '../../PurchaseForm.svelte';
	import type { PageProps } from './$types';
	let { data }: PageProps = $props();
	const row = $derived(data.detail);
	let fromList = $state(false);

	snapshot({ capture: () => fromList, restore: (value: boolean) => (fromList = value) });
	afterNavigate(({ from, type, to }) => {
		if (type !== 'enter' && type !== 'popstate') fromList = from?.route.id === '/accounting';
		if (to?.url.hash === '#proof') document.getElementById('proof')?.focus();
	});
	function back() {
		if (fromList) history.back();
		else void goto(resolve('/accounting?tab=purchases'));
	}
</script>

<svelte:head><title>{row?.payment.supplier ?? m.purchases()} · {m.app_name()}</title></svelte:head>
<PageHeader>
	<Breadcrumb.Root>
		<Breadcrumb.List class="flex-nowrap">
			<Breadcrumb.Item class="max-md:hidden">
				<Breadcrumb.Link href={resolve('/accounting')}>{m.accounting()}</Breadcrumb.Link>
			</Breadcrumb.Item>
			<Breadcrumb.Separator class="max-md:hidden" />
			<Breadcrumb.Item>
				<Breadcrumb.Link
					href={resolve('/accounting?tab=purchases')}
					onclick={(event: MouseEvent) => {
						if (fromList && !event.ctrlKey && !event.metaKey && !event.shiftKey && !event.altKey) {
							event.preventDefault();
							back();
						}
					}}
				>
					{m.purchases()}
				</Breadcrumb.Link>
			</Breadcrumb.Item>
			{#if row}<Breadcrumb.Separator /><Breadcrumb.Item class="min-w-0">
					<Breadcrumb.Page class="truncate">{row.payment.supplier}</Breadcrumb.Page>
				</Breadcrumb.Item>{/if}
		</Breadcrumb.List>
	</Breadcrumb.Root>
</PageHeader>
<div class="min-w-0 space-y-6 p-4 text-sm md:p-6">
	{#if row}
		<h1 class="text-xl font-semibold wrap-anywhere">{row.payment.supplier}</h1>
		{#key row.id}
			<PurchaseForm {row} onsaved={back} onclose={back} />{/key}
	{:else}<p role="alert">{ApiError.message(data.error)}</p>{/if}
</div>
