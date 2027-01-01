<script lang="ts">
	import ShoppingBagIcon from '@lucide/svelte/icons/shopping-bag';
	import Big from 'big.js';
	import { getAbortSignal, tick } from 'svelte';
	import { toast } from 'svelte-sonner';

	import { resolve } from '$app/paths';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import type { Autosave } from '#lib/autosave.svelte.js';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import AddRow from '#lib/components/AddRow.svelte';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import IconButton from '#lib/components/IconButton.svelte';
	import RowEditActions from '#lib/components/RowEditActions.svelte';
	import RowLink from '#lib/components/RowLink.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import * as AlertDialog from '#lib/components/ui/alert-dialog/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { editableRow, requiredCell } from '#lib/editable-row.js';
	import { euros, exactly } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { TableView } from '#lib/table-view.svelte.js';
	import {
		readDefects,
		severities,
		severityOrder,
		type Defect,
		type DefectQuery,
		type Severity
	} from './defects.js';
	import { nameOf } from './movements.js';
	import { stockResource, stockRows, type StockItem } from './stock.svelte.js';

	type Detail = components['schemas']['StockDetail'];
	let {
		environmentId,
		variants,
		defects,
		listing = false,
		productId,
		autosave,
		onchange
	}: {
		environmentId: number;
		variants: StockItem[];
		defects: Detail['defects'];
		productId?: number;
		listing?: boolean;
		autosave: Autosave;
		onchange: (detail: Detail) => void | Promise<void>;
	} = $props();

	const query = $derived({ environment_id: environmentId });
	const options = $derived(
		variants.filter((item) => item.available !== null && new Big(item.available).gt(0))
	);
	const names = $derived(
		Object.fromEntries(variants.map((item) => [String(item.id), nameOf(item)]))
	);
	const view = new TableView({ total: () => defects.total }, {}, 'table');
	let rows = $state.raw<Defect[]>([]);
	let readError = $state<string>();

	// Keep the inputs mounted during a refresh so the next field keeps focus.
	$effect(() => {
		const signal = getAbortSignal();
		const selection: DefectQuery = {
			...query,
			product_id: productId,
			variant_id: listing ? undefined : variants[0].id,
			sort: view.sort?.column as DefectQuery['sort'],
			descending: view.sort?.descending
		};
		void stockRows(defects.records, view, (offset, limit) =>
			readDefects({ ...selection, offset, limit }, signal)
		).then(
			(records) => {
				if (signal.aborted) return;
				rows = records;
				readError = undefined;
			},
			(error) => {
				if (!signal.aborted) readError = ApiError.message(error);
			}
		);
	});

	let draft = $state<{ variant: string; description: string; severity: Severity }>();
	let adding = $state(false);
	let confirmation = $state.raw<{ row: Defect; sale: boolean }>();
	let submitting = $state(false);
	let failure = $state<string>();

	function save(
		request: () => Promise<Detail>,
		success?: () => void,
		failed?: (error: unknown) => void
	) {
		return autosave.save(async () => {
			try {
				await onchange(await request());
				success?.();
			} catch (error) {
				failed?.(error);
				throw error;
			}
		}, stockResource);
	}

	async function add() {
		if (!draft || adding) return;
		const params = { query };
		const body = {
			variant_id: Number(draft.variant),
			description: draft.description.trim(),
			severity: draft.severity
		};
		adding = true;
		await save(
			() => ApiError.unwrap(api.POST('/api/stock/defects', { params, body })),
			() => {
				draft = undefined;
				void tick().then(() => {
					if (!view.sort) view.page = Math.ceil(view.total / view.perPage);
				});
			}
		);
		adding = false;
	}

	function edit(
		row: Defect,
		body: components['schemas']['StockDefectPatch'],
		rollback?: () => void
	) {
		const params = { query, path: { id: row.id } };
		void save(
			() => ApiError.unwrap(api.PATCH('/api/stock/defects/{id}', { params, body })),
			undefined,
			rollback
		);
	}

	function describe(row: Defect, field: HTMLInputElement) {
		const description = field.value.trim();
		field.value = description || row.description;
		if (!description) toast.error(m.stock_defect_required());
		else if (description !== row.description)
			edit(row, { description }, () => {
				if (field.value === description) field.value = row.description;
			});
	}

	async function confirm() {
		if (!confirmation || submitting) return;
		const { row, sale } = confirmation;
		const params = { query, path: { id: row.id } };
		submitting = true;
		failure = undefined;
		await save(
			() =>
				sale
					? ApiError.unwrap(api.POST('/api/stock/defects/{id}/sale', { params }))
					: ApiError.unwrap(api.DELETE('/api/stock/defects/{id}', { params })),
			() => (confirmation = undefined),
			(error) => (failure = ApiError.message(error))
		);
		submitting = false;
		if (failure) throw new Error(failure);
	}
</script>

{#snippet severityField(value: Severity, choose: (severity: Severity) => void)}
	<Select.Root
		type="single"
		{value}
		onValueChange={(next: string) => {
			if (next && next !== value) choose(next as Severity);
		}}
	>
		<Select.Trigger aria-label={m.stock_severity()} class="w-full">
			{severities[value]()}
		</Select.Trigger>
		<Select.Content>
			{#each severityOrder as severity (severity)}
				<Select.Item value={severity} label={severities[severity]()} />
			{/each}
		</Select.Content>
	</Select.Root>
{/snippet}

<Table.Root class="max-sm:block">
	<Table.Header class="max-sm:sr-only">
		<Table.Row>
			{#if listing}<SortableHead
					{view}
					column="name"
					label={m.item_kind_product()}
					class="w-[30%]"
				/>{/if}
			<SortableHead {view} column="description" label={m.stock_defect()} />
			<SortableHead
				{view}
				column="severity"
				label={m.stock_severity()}
				class={listing ? 'w-[22%]' : 'w-[32%]'}
			/>
			<SortableHead {view} column="discount" label={m.stock_discount()} end class="w-[16%]" />
			<Table.Head class="w-px"><span class="sr-only">{m.row_actions()}</span></Table.Head>
		</Table.Row>
	</Table.Header>
	<Table.Body
		class="max-sm:block max-sm:[&_td:only-child]:block max-sm:[&>tr:has(td:only-child)]:block"
	>
		{#if draft}
			{const pending = $derived(draft)}
			<Table.Row
				data-pending
				class="{editableRow} max-sm:grid max-sm:grid-cols-[minmax(0,1fr)_auto] max-sm:items-center"
			>
				{#if listing}
					<Table.Cell class="{requiredCell(true)} max-sm:col-span-2">
						<CreatableCombobox
							id="defect-variant"
							label={m.item_kind_product()}
							options={options.map((item) => String(item.id))}
							optionLabel={(id: string) => names[id]}
							bind:value={pending.variant}
							placeholder={m.stock_choose_reference()}
							wrap
							required
						/>
					</Table.Cell>
				{/if}
				<Table.Cell class="{requiredCell(true)} max-sm:col-span-2">
					<Input
						aria-label={m.stock_defect()}
						placeholder={m.stock_defect()}
						bind:value={pending.description}
						required
						disabled={adding}
					/>
				</Table.Cell>
				<Table.Cell class={requiredCell(true)}>
					{@render severityField(pending.severity, (value) => (pending.severity = value))}
				</Table.Cell>
				<Table.Cell class="text-right max-sm:hidden">—</Table.Cell>
				<Table.Cell>
					<RowEditActions
						pending
						ready={!adding &&
							!!pending.description.trim() &&
							options.some((item) => item.id === Number(pending.variant))}
						onconfirm={add}
						oncancel={() => {
							if (!adding) draft = undefined;
						}}
						onremove={() => (draft = undefined)}
					/>
				</Table.Cell>
			</Table.Row>
		{:else if options.length}
			<AddRow
				columns={listing ? 5 : 4}
				label={m.stock_defect_add()}
				onclick={() =>
					(draft = {
						variant: listing ? '' : String(options[0].id),
						description: '',
						severity: 'minor'
					})}
			/>
		{:else if !defects.total}
			<Table.Row>
				<Table.Cell colspan={listing ? 5 : 4} class="whitespace-normal text-muted-foreground">
					{m.stock_no_defect_candidate()}
				</Table.Cell>
			</Table.Row>
		{/if}
		{#if readError}
			<Table.Row>
				<Table.Cell colspan={listing ? 5 : 4} role="alert">{readError}</Table.Cell>
			</Table.Row>
		{/if}
		{#each readError ? [] : rows as row (row.id)}
			<Table.Row
				class="{editableRow} max-sm:grid max-sm:grid-cols-[minmax(0,1fr)_auto] max-sm:items-center"
			>
				{#if listing}
					<Table.Cell class="wrap-anywhere whitespace-normal max-sm:col-span-2">
						<RowLink
							href={resolve(`/stock/[tab]/[id]?environment=${environmentId}#defects`, {
								tab: 'products',
								id: String(row.variant_id)
							})}
						>
							{row.name}
						</RowLink>
					</Table.Cell>
				{/if}
				<Table.Cell class="max-sm:col-span-2">
					<Input
						aria-label={m.stock_defect()}
						required
						value={row.description}
						onchange={(event: Event & { currentTarget: HTMLInputElement }) =>
							describe(row, event.currentTarget)}
					/>
				</Table.Cell>
				<Table.Cell>
					{@render severityField(row.severity, (severity) => edit(row, { severity }))}
				</Table.Cell>
				<Table.Cell class="text-right tabular-nums">
					<span class="font-medium">{row.discount ? '−' : ''}{row.discount} %</span>
					<span class="block text-xs text-muted-foreground">
						{#if row.discounted_price !== null}{exactly(euros(), row.discounted_price)}
							{m.unit_excluding_vat()}{:else}—{/if}
					</span>
				</Table.Cell>
				<Table.Cell class="max-sm:col-span-2">
					<RowEditActions pending={false} onremove={() => (confirmation = { row, sale: false })}>
						<IconButton
							label={m.stock_defect_sell()}
							onclick={() => (confirmation = { row, sale: true })}
						>
							<ShoppingBagIcon />
						</IconButton>
					</RowEditActions>
				</Table.Cell>
			</Table.Row>
		{/each}
	</Table.Body>
</Table.Root>
<TablePagination {view} list="stock" />

{#if confirmation}
	{const action = $derived(confirmation)}
	{const current = $derived(rows.find((row) => row.id === action.row.id) ?? action.row)}
	<AlertDialog.Root
		open
		onOpenChange={(open) => {
			if (!open && !submitting) {
				confirmation = undefined;
				failure = undefined;
			}
		}}
	>
		<AlertDialog.Content>
			<AlertDialog.Header>
				<AlertDialog.Title>
					{action.sale ? m.stock_defect_sell_title() : m.stock_defect_remove_title()}
				</AlertDialog.Title>
				<AlertDialog.Description>
					<span class="block font-medium wrap-anywhere text-foreground">
						{current.name} · {current.description}
					</span>
					{action.sale ? m.stock_defect_sell_detail() : m.stock_defect_remove_detail()}
				</AlertDialog.Description>
			</AlertDialog.Header>
			{#if failure}<p role="alert">{failure}</p>{/if}
			<AlertDialog.Footer>
				<AlertDialog.Cancel disabled={submitting}>{m.cancel()}</AlertDialog.Cancel>
				<ActionButton variant={action.sale ? 'default' : 'destructive'} action={confirm}>
					{action.sale ? m.stock_defect_sell() : m.delete()}
				</ActionButton>
			</AlertDialog.Footer>
		</AlertDialog.Content>
	</AlertDialog.Root>
{/if}
