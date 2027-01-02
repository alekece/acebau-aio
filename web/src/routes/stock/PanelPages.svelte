<script lang="ts">
	import * as Pagination from '#lib/components/ui/pagination/index.js';
	import { m } from '#lib/paraglide/messages.js';
	let {
		count,
		limit,
		page = $bindable()
	}: { count: number; limit: number; page: number } = $props();
</script>

{#if count > limit}
	<Pagination.Root {count} perPage={limit} bind:page class="mx-0 w-auto justify-end px-2">
		<Pagination.Content class="gap-1">
			<Pagination.Item class="text-xs text-muted-foreground tabular-nums" aria-live="polite">
				{m.pagination_range({
					first: (page - 1) * limit + 1,
					last: Math.min(count, page * limit),
					count: String(count)
				})}
			</Pagination.Item>
			<Pagination.Item><Pagination.Previous class="size-8 p-0! [&>span]:hidden" /></Pagination.Item>
			<Pagination.Item><Pagination.Next class="size-8 p-0! [&>span]:hidden" /></Pagination.Item>
		</Pagination.Content>
	</Pagination.Root>
{/if}
