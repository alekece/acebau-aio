<script lang="ts">
	import { afterNavigate, snapshot } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { ApiError } from '#lib/api/errors.js';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import Urssaf from './Urssaf.svelte';
	import type { PageProps } from './$types';
	import { headings, shown, statuses } from '../declarations.js';

	let { data }: PageProps = $props();
	const row = $derived(data.detail?.declaration);
	const title = $derived(
		row ? shown(row, 'authority') + ' · ' + shown(row, 'period') : m.declarations()
	);
	let fromList = $state(false);
	const summary = ['status', 'filing_date', 'payment_date', 'amount'] as const;

	snapshot({
		capture: () => fromList,
		restore: (value: boolean) => (fromList = value)
	});

	afterNavigate(({ from, type }) => {
		if (type !== 'enter' && type !== 'popstate') fromList = from?.route.id === '/declarations';
	});

	function back(event: MouseEvent) {
		if (fromList && !event.metaKey && !event.ctrlKey && !event.shiftKey && !event.altKey) {
			event.preventDefault();
			history.back();
		}
	}
</script>

<svelte:head><title>{title} · {m.app_name()}</title></svelte:head>
<PageHeader>
	<Breadcrumb.Root>
		<Breadcrumb.List class="flex-nowrap">
			<Breadcrumb.Item>
				<Breadcrumb.Link href={resolve('/declarations')} onclick={back}>
					{m.declarations()}
				</Breadcrumb.Link>
			</Breadcrumb.Item>
			{#if row}
				<Breadcrumb.Separator />
				<Breadcrumb.Item>
					<Breadcrumb.Page>
						{#if row.authority === 'urssaf'}{title}{:else}<h1>{title}</h1>{/if}
					</Breadcrumb.Page>
				</Breadcrumb.Item>
			{/if}
		</Breadcrumb.List>
	</Breadcrumb.Root>
</PageHeader>
<div class="p-4 md:p-6">
	{#if data.detail?.declaration.authority === 'urssaf'}
		{#key data.detail.declaration.id}<Urssaf detail={data.detail} {title} />{/key}
	{:else if row}
		<dl class="grid gap-4 rounded-lg border p-4 sm:grid-cols-2 lg:grid-cols-4">
			{#each summary as column (column)}
				<div class="space-y-1">
					<dt class="text-sm text-muted-foreground">{headings[column]()}</dt>
					<dd class="font-medium tabular-nums">
						{#if column === 'status'}
							<Badge variant={statuses[row.status].variant}>{shown(row, column)}</Badge>
						{:else}
							{shown(row, column)}
						{/if}
					</dd>
				</div>
			{/each}
		</dl>
	{:else}
		<p role="alert">{ApiError.message(data.error)}</p>
	{/if}
</div>
