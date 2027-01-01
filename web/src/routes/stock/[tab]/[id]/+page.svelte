<script lang="ts">
	import { afterNavigate, snapshot } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { ApiError } from '#lib/api/errors.js';
	import type { Autosave } from '#lib/autosave.svelte.js';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { labels, workshop } from '../../stock.svelte.js';
	import StockTable from '../../StockTable.svelte';
	import Reference from './Reference.svelte';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
	let editor = $state<{ autosave: Autosave; saveError: () => string | undefined }>();
	const title = $derived(data.group?.name ?? data.detail?.item.name ?? m.stock());
	let fromList = $state(false);
	snapshot({ capture: () => fromList, restore: (value: boolean) => (fromList = value) });
	afterNavigate(({ from, type }) => {
		if (data.environment) workshop.id = data.environment.id;
		if (type !== 'popstate' && type !== 'enter')
			fromList = from?.route.id === '/stock' || from?.params?.id === 'group';
	});

	function back(event: MouseEvent) {
		if (fromList && !event.ctrlKey && !event.metaKey && !event.shiftKey && !event.altKey) {
			event.preventDefault();
			history.back();
		}
	}
</script>

<svelte:head><title>{title} · {m.stock()} · {m.app_name()}</title></svelte:head>
<PageHeader autosave={editor?.autosave} saveError={editor?.saveError()}>
	<Breadcrumb.Root>
		<Breadcrumb.List class="flex-nowrap">
			<Breadcrumb.Item class="shrink-0">
				<Breadcrumb.Link href={resolve('/stock')}>{m.stock()}</Breadcrumb.Link>
			</Breadcrumb.Item>
			{#if data.tab}
				<Breadcrumb.Separator />
				<Breadcrumb.Item class="shrink-0">
					<Breadcrumb.Link href={resolve('/stock') + '?tab=' + data.tab} onclick={back}>
						{labels[data.tab]()}
					</Breadcrumb.Link>
				</Breadcrumb.Item>
				<Breadcrumb.Separator />
				<Breadcrumb.Item class="min-w-0">
					<Breadcrumb.Page class="truncate">{title}</Breadcrumb.Page>
				</Breadcrumb.Item>
			{/if}
		</Breadcrumb.List>
	</Breadcrumb.Root>
</PageHeader>
{#if data.group && data.list}
	<div class="flex min-w-0 flex-col gap-4 p-4 md:p-6">
		<h1 class="text-xl font-semibold tracking-tight">{data.group.name}</h1>
		<StockTable
			tab={data.tab}
			list={data.list}
			group={data.group}
			environments={data.environments}
		/>
	</div>
{:else if data.detail}
	{#key data.detail}
		<Reference
			tab={data.tab}
			bind:this={editor}
			initial={data.detail}
			environment={data.environment.name}
			params={data.reference}
		/>
	{/key}
{:else}
	<p class="p-4" role="alert">{ApiError.message(data.error)}</p>
{/if}
