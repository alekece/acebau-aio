<script lang="ts">
	import { afterNavigate, snapshot } from '$app/navigation';
	import { resolve } from '$app/paths';
	import type { Autosave } from '#lib/autosave.svelte.js';
	import { ApiError } from '#lib/api/errors.js';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import InvoiceDetail from './InvoiceDetail.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
	let detail = $state<{ title: () => string; autosave: Autosave }>();
	const title = $derived(detail?.title() ?? data.detail?.issued.reference ?? m.invoices());
	let fromList = $state(false);
	snapshot({ capture: () => fromList, restore: (value: boolean) => (fromList = value) });
	afterNavigate(({ from, type }) => {
		if (type !== 'enter' && type !== 'popstate')
			fromList =
				from?.route.id === '/invoices' ||
				(from?.route.id === '/accounting' && from.url.searchParams.get('tab') === 'invoices');
	});
	function back(event: MouseEvent) {
		if (fromList && !event.metaKey && !event.ctrlKey && !event.altKey && !event.shiftKey) {
			event.preventDefault();
			history.back();
		}
	}
</script>

<svelte:head><title>{title} · {m.app_name()}</title></svelte:head>
<PageHeader
	autosave={detail?.autosave}
	saveError={detail?.autosave.error instanceof ApiError &&
	detail.autosave.error.code === 'invalid_input'
		? m.invoice_edit_invalid()
		: undefined}
>
	<Breadcrumb.Root>
		<Breadcrumb.List class="flex-nowrap">
			<Breadcrumb.Item class="hidden sm:flex">
				<Breadcrumb.Link href={resolve('/accounting')}>{m.accounting()}</Breadcrumb.Link>
			</Breadcrumb.Item>
			<Breadcrumb.Separator class="hidden sm:block" />
			<Breadcrumb.Item>
				<Breadcrumb.Link href={resolve('/accounting') + '?tab=invoices'} onclick={back}>
					{m.invoices()}
				</Breadcrumb.Link>
			</Breadcrumb.Item>
			{#if data.detail}<Breadcrumb.Separator /><Breadcrumb.Item class="min-w-0">
					<Breadcrumb.Page class="truncate">{title}</Breadcrumb.Page>
				</Breadcrumb.Item>{/if}
		</Breadcrumb.List>
	</Breadcrumb.Root>
</PageHeader>
{#if data.detail}
	{#key data.detail.id}
		<InvoiceDetail initial={data.detail} bind:this={detail} />
	{/key}
{:else}<p role="alert" class="p-4">{ApiError.message(data.error)}</p>{/if}
