<script lang="ts" generics="Row extends {id: number}, Key extends string">
	import BookOpenIcon from '@lucide/svelte/icons/book-open';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import type { Snippet } from 'svelte';
	import type { SvelteSet } from 'svelte/reactivity';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import ListControls from '#lib/components/ListControls.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { isRowClick } from '#lib/row-click.js';
	import type { TableView } from '#lib/table-view.svelte.js';

	let {
		list,
		view,
		columns,
		fields,
		primary,
		isAmount,
		active,
		searchInput,
		filtersInput,
		toolbarActions,
		complete,
		rowActions,
		cell,
		error,
		detail,
		onreset,
		onclear,
		onopen,
		onadd,
		selectLabel,
		selected,
		columnClass
	}: {
		list: 'receipts' | 'purchases';
		view: TableView<Row>;
		columns: readonly Key[];
		fields: Record<Key, () => string>;
		primary: Key;
		isAmount: (key: Key) => boolean;
		active: number;
		searchInput?: Snippet;
		filtersInput: Snippet;
		toolbarActions?: Snippet;
		complete?: Snippet;
		rowActions?: Snippet<[Row]>;
		cell: Snippet<[Row, Key]>;
		error: string;
		detail?: string;
		onreset: () => void;
		onclear?: () => void;
		onopen: (row: Row) => void;
		onadd: () => void;
		selectLabel: (row: Row) => string;
		selected: SvelteSet<number>;
		columnClass?: (key: Key, header: boolean) => string;
	} = $props();
	const scope = $derived(list === 'receipts' ? view.matching : view.rows);
	const count = $derived(scope.filter((r) => selected.has(r.id)).length);
</script>

<div class="flex flex-wrap items-center gap-2">
	{@render searchInput?.()}
	<ListControls
		{view}
		columns={Object.fromEntries(columns.filter((k) => k !== primary).map((k) => [k, fields[k]()]))}
		{active}
		{onreset}
	>
		{@render filtersInput()}
	</ListControls>
	{#if list === 'receipts' && count}<Button variant="secondary" onclick={() => selected.clear()}>
			{m.receipt_selected({ count })} ×
		</Button>{/if}
	<div class="ml-auto flex flex-wrap justify-end gap-2">
		{@render toolbarActions?.()}
		<Button onclick={onadd}>
			<PlusIcon />{list === 'receipts' ? m.receipt_add() : m.purchase_add()}
		</Button>
	</div>
</div>

{#if error}<p role="alert">{error}</p>
{:else if detail !== undefined && complete && !scope.length}
	{@render complete()}
{:else if detail !== undefined}
	<div class="min-w-0 rounded-lg border">
		<Table.Root
			class={list === 'purchases'
				? 'max-md:[&_td]:h-auto max-md:[&_th]:pt-2 max-md:[&_tr]:flex max-md:[&_tr]:items-center'
				: ''}
		>
			<Table.Header>
				<Table.Row>
					<Table.Head>
						<Checkbox
							class={list === 'purchases'
								? 'aria-[checked=mixed]:bg-primary aria-[checked=mixed]:text-primary-foreground'
								: ''}
							aria-label={list === 'receipts' ? m.receipt_all() : m.purchase_page()}
							disabled={!scope.length}
							checked={count > 0 && count === scope.length}
							indeterminate={count > 0 && count < scope.length}
							onCheckedChange={(checked) => {
								for (const r of scope)
									if (checked) selected.add(r.id);
									else selected.delete(r.id);
							}}
						/>
					</Table.Head>
					{#each columns as key (key)}
						<SortableHead
							class={columnClass?.(key, true)}
							{view}
							column={key}
							label={fields[key]()}
							end={isAmount(key)}
						/>
					{/each}
					{#if rowActions}<Table.Head class="text-right">{m.row_actions()}</Table.Head>{/if}
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each view.rows as row (row.id)}
					<Table.Row
						class="cursor-pointer"
						data-state={list === 'purchases' && selected.has(row.id) ? 'selected' : undefined}
						onclick={(e: MouseEvent) => {
							if (isRowClick(e)) onopen(row);
						}}
					>
						<Table.Cell>
							<Checkbox
								aria-label={selectLabel(row)}
								checked={selected.has(row.id)}
								onCheckedChange={(checked) =>
									checked ? selected.add(row.id) : selected.delete(row.id)}
							/>
						</Table.Cell>
						{#each columns as key (key)}
							{#if !view.hidden.has(key)}
								<Table.Cell
									class={[isAmount(key) && 'text-right tabular-nums', columnClass?.(key, false)]}
								>
									{@render cell(row, key)}
								</Table.Cell>
							{/if}
						{/each}
						{#if rowActions}<Table.Cell>
								<div class="flex items-center justify-end gap-0.5">{@render rowActions(row)}</div>
							</Table.Cell>{/if}
					</Table.Row>
				{:else}
					<EmptyRow
						columns={columns.length + (rowActions ? 2 : 1)}
						icon={BookOpenIcon}
						label={list === 'receipts' ? m.receipt_empty() : m.purchase_empty()}
						filtered={!!active}
						{onclear}
					/>
				{/each}
			</Table.Body>
		</Table.Root>
		<TablePagination {view} {list} {detail} />
	</div>
{:else}<p>{m.action_pending()}</p>{/if}
