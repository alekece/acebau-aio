<script lang="ts" generics="Row">
	import * as Pagination from '#lib/components/ui/pagination/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { TableView } from '#lib/table-view.svelte.js';

	let { view }: { view: TableView<Row> } = $props();

	const count = $derived(view.matching.length);
	const first = $derived(count === 0 ? 0 : (view.page - 1) * view.perPage + 1);
	const last = $derived(Math.min(view.page * view.perPage, count));
</script>

<!-- Shown only when the rows do not fit on one page. -->
{#if count > view.perPage}
	<div class="flex flex-wrap items-center justify-between gap-4 border-t px-4 py-2">
		<p class="text-sm whitespace-nowrap text-muted-foreground tabular-nums">
			{m.pagination_range({ first, last, count })}
		</p>
		<Pagination.Root {count} perPage={view.perPage} bind:page={view.page} class="mx-0 w-auto">
			{#snippet children({ pages, currentPage })}
				<Pagination.Content class="flex-wrap">
					<Pagination.Item><Pagination.Previous /></Pagination.Item>
					{#each pages as page (page.key)}
						{#if page.type === 'ellipsis'}
							<Pagination.Item><Pagination.Ellipsis /></Pagination.Item>
						{:else}
							<Pagination.Item>
								<Pagination.Link {page} isActive={currentPage === page.value} />
							</Pagination.Item>
						{/if}
					{/each}
					<Pagination.Item><Pagination.Next /></Pagination.Item>
				</Pagination.Content>
			{/snippet}
		</Pagination.Root>
	</div>
{/if}
