<script lang="ts">
	import FileIcon from '@lucide/svelte/icons/file';
	import type { Snippet } from 'svelte';

	import EmptyState from '#lib/components/EmptyState.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import Thumbnail from '#lib/components/Thumbnail.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import {
		fileTypeLabel,
		formatDate,
		formatFileSize,
		previewOf,
		type LibraryEntry
	} from '#lib/files.js';
	import { m } from '#lib/paraglide/messages.js';
	import { isRowClick } from '#lib/row-click.js';
	import type { TableView } from '#lib/table-view.svelte.js';

	let {
		view,
		onactivate,
		picking = false,
		selected,
		scroll = false,
		totalSize,
		actions
	}: {
		view: TableView<LibraryEntry>;
		onactivate: (file: LibraryEntry) => void;
		/** Puts a checkbox before each row, which a click on the row checks. */
		picking?: boolean;
		/** The checked files, when picking. */
		selected?: number[];
		/** Keeps the header and pagination in place while only the rows scroll. */
		scroll?: boolean;
		/** Size of every upload, including those outside the current search. */
		totalSize?: string;
		/** The actions at the end of a row; a table without any has no such column. */
		actions?: Snippet<[LibraryEntry]>;
	} = $props();
</script>

<div class={['min-w-0 rounded-lg border', { 'scroll-table': scroll }]}>
	{#if view.matching.length}
		<Table.Root>
			<Table.Header class="sticky top-0 z-10 bg-background">
				<Table.Row>
					{#if picking}<Table.Head class="w-10"></Table.Head>{/if}
					{#if !view.hidden.has('preview')}
						<Table.Head class="w-14">
							<span class="sr-only">{m.file_library_preview()}</span>
						</Table.Head>
					{/if}
					<SortableHead {view} column="name" label={m.file_library_name()} />
					<SortableHead {view} column="kind" label={m.product_file_kind()} />
					<SortableHead {view} column="added" label={m.file_library_added()} />
					<SortableHead {view} column="size" label={m.file_library_size()} end />
					<SortableHead {view} column="uses" label={m.file_library_usage()} end />
					{#if actions}
						<Table.Head class="row-actions text-right lg:w-24">
							<span class="max-lg:sr-only">{m.row_actions()}</span>
						</Table.Head>
					{/if}
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each view.rows as file (file.id)}
					<Table.Row
						class="cursor-pointer has-[[data-row-click-ignore]:hover]:bg-transparent"
						data-state={selected?.includes(file.id) ? 'selected' : undefined}
						onclick={(event: MouseEvent) => isRowClick(event) && onactivate(file)}
					>
						{#if picking}
							<Table.Cell>
								<Checkbox
									checked={selected?.includes(file.id)}
									aria-label={m.file_library_select({ name: file.name })}
									onCheckedChange={() => onactivate(file)}
								/>
							</Table.Cell>
						{/if}
						{#if !view.hidden.has('preview')}
							<Table.Cell>
								<Thumbnail src={previewOf(file)} kind={file.file_type} alt="" class="size-10" />
							</Table.Cell>
						{/if}
						<Table.Cell class="max-w-80 min-w-52 wrap-anywhere whitespace-normal">
							{#if picking}
								{file.name}
							{:else}
								<Button
									variant="link"
									class="h-auto max-w-80 p-0 text-left wrap-anywhere whitespace-normal text-foreground"
									aria-label={m.file_library_view({ name: file.name })}
									onclick={() => onactivate(file)}
								>
									{file.name}
								</Button>
							{/if}
						</Table.Cell>
						{#if !view.hidden.has('kind')}
							<Table.Cell>
								{fileTypeLabel(file.file_type)}
							</Table.Cell>
						{/if}
						{#if !view.hidden.has('added')}
							<Table.Cell>
								{formatDate(file.added_at)}
							</Table.Cell>
						{/if}
						{#if !view.hidden.has('size')}
							<Table.Cell class="text-right tabular-nums">
								{file.missing_content ? '—' : formatFileSize(file.size)}
							</Table.Cell>
						{/if}
						{#if !view.hidden.has('uses')}
							<Table.Cell class="text-right tabular-nums">
								{file.uses}
							</Table.Cell>
						{/if}
						{#if actions}<Table.Cell class="row-actions">{@render actions(file)}</Table.Cell>{/if}
					</Table.Row>
				{/each}
			</Table.Body>
		</Table.Root>
	{:else}
		<EmptyState icon={FileIcon} label={m.file_library_empty()} />
	{/if}
	<TablePagination
		{view}
		detail={totalSize ? m.file_library_total({ size: totalSize }) : undefined}
		list={picking ? 'picker' : 'files'}
	/>
</div>

<style>
	.scroll-table {
		display: flex;
		flex-direction: column;
		min-height: 0;
		overflow: hidden;
	}
	.scroll-table :global([data-slot='table-container']) {
		overflow: auto;
		min-height: 0;
	}
	.scroll-table > :global(div:not([data-slot='table-container'])) {
		flex-shrink: 0;
		overflow-x: auto;
	}
</style>
