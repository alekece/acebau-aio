<script lang="ts">
	import CircleCheckIcon from '@lucide/svelte/icons/circle-check';
	import HistoryIcon from '@lucide/svelte/icons/history';
	import LockIcon from '@lucide/svelte/icons/lock';
	import ScanEyeIcon from '@lucide/svelte/icons/scan-eye';
	import SettingsIcon from '@lucide/svelte/icons/settings';
	import Big from 'big.js';
	import { getAbortSignal, untrack } from 'svelte';
	import { toast } from 'svelte-sonner';

	import { resolve } from '$app/paths';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { operations } from '#lib/api/schema.js';
	import { Autosave } from '#lib/autosave.svelte.js';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import Figure from '#lib/components/Figure.svelte';
	import IconButton from '#lib/components/IconButton.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import Section from '#lib/components/Section.svelte';
	import ShownValue from '#lib/components/ShownValue.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import SwatchDot from '#lib/components/SwatchDot.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import Thumbnail from '#lib/components/Thumbnail.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { display } from '#lib/display.svelte.js';
	import { euros, exactly } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { TableView } from '#lib/table-view.svelte.js';
	import { quantityUnits } from '../../../components/materials.js';
	import { photoOf } from '../../../products/products.js';
	import Defects from '../../Defects.svelte';
	import { severities } from '../../defects.js';
	import { operations as movementLabels } from '../../movements.js';
	import { availability, quantity, stockResource, type Tab } from '../../stock.svelte.js';
	import type { PageData } from './$types';

	let {
		tab,
		initial,
		environment,
		params
	}: {
		tab: Tab;
		initial: NonNullable<PageData['detail']>;
		environment: string;
		params: NonNullable<PageData['reference']>;
	} = $props();

	let detail = $state.raw(untrack(() => initial));
	const item = $derived(detail.item);
	let physical = $state<string | null | undefined>(untrack(() => item.physical));
	let bin = $state(untrack(() => item.bin ?? ''));
	const units = $derived(quantityUnits(item.unit));
	const preferred = $derived(item.unit === 'gram' ? display.mass_unit : display.length_unit);
	export const autosave = new Autosave(() => Promise.resolve());
	let latest = 0;
	let counting = $state(false);

	export function saveError() {
		return counting && autosave.error instanceof ApiError && autosave.error.code === 'invalid_input'
			? m.stock_invalid_count()
			: undefined;
	}

	function save(field: 'physical' | 'bin') {
		const edit = ++latest;
		counting = field === 'physical';
		const value = field === 'physical' ? physical : bin.trim() || null;
		void autosave.save(async () => {
			try {
				if (field === 'physical') {
					if (value == null) throw new ApiError('invalid_input');
					if (item.physical !== null && new Big(item.physical).eq(value)) return;
					detail = await ApiError.unwrap(
						api.POST('/api/stock/{kind}/{id}/counts', {
							params,
							body: { quantity: value, unit: item.unit }
						})
					);
				} else {
					detail = await ApiError.unwrap(
						api.PATCH('/api/stock/{kind}/{id}', { params, body: { bin: value ?? null } })
					);
				}
			} catch (error) {
				if (field === 'physical' && physical === value) physical = item.physical;
				if (edit !== latest) toast.error(ApiError.message(error));
				throw error;
			} finally {
				if (field === 'bin' && (bin.trim() || null) === value) bin = item.bin ?? '';
			}
		}, stockResource);
	}

	const date = new Intl.DateTimeFormat(getLocale(), { dateStyle: 'medium', timeStyle: 'short' });
	const view = new TableView({ total: () => detail.history.total }, {}, 'table');
	type MovementQuery = NonNullable<operations['list_stock_movements']['parameters']['query']>;
	const movements = $derived.by(async () => {
		const { records, total } = detail.history;
		const start = (view.page - 1) * view.perPage;
		const end = Math.min(start + view.perPage, total);
		const rows = view.sort ? [] : records.slice(start, end);
		const signal = getAbortSignal();
		const selection: MovementQuery = {
			...params.query,
			...params.path,
			sort: view.sort?.column as MovementQuery['sort'],
			descending: view.sort?.descending
		};
		let offset = start + rows.length;
		while (offset < end) {
			const query = { ...selection, offset, limit: end - offset };
			const page = await ApiError.unwrap(
				api.GET('/api/stock/movements', { params: { query }, signal })
			);
			rows.push(...page.records);
			if (page.next === undefined) break;
			offset = page.next;
		}
		return rows;
	});
</script>

<div class="flex min-w-0 flex-col gap-5 p-4 md:p-6">
	<h1 class="flex items-center gap-2 text-xl font-semibold tracking-tight wrap-anywhere">
		{#if item.shade}<SwatchDot color={item.shade} class="size-4" />{/if}
		{#if item.photo_file_id}<Thumbnail src={photoOf(item)} alt="" class="size-9" />{/if}
		{item.name}
	</h1>
	<div
		class="grid gap-3 {tab === 'products'
			? 'grid-cols-3 max-sm:gap-1.5 max-sm:[&_svg:not(button_svg)]:hidden max-sm:[&>div]:p-2'
			: 'grid-cols-2'}"
	>
		<Figure
			label={m.stock_reserved()}
			hint={m.stock_reserved_hint()}
			icon={LockIcon}
			value={quantity(item.reserved, item.unit)}
		/>
		{#if tab === 'products'}
			<Figure
				label={m.stock_defects()}
				icon={ScanEyeIcon}
				value={item.defects === null ? '—' : String(item.defects)}
			/>
		{/if}
		<Figure label={m.stock_available()} icon={CircleCheckIcon}>
			<span class="text-lg font-semibold tabular-nums {availability(item, tab)}">
				{quantity(item.available, item.unit)}
				{#if item.reorder}<span class="sr-only">{m.stock_reorder()}</span>{/if}
			</span>
		</Figure>
	</div>
	<Section title={m.section_information()} padded>
		<div class="grid gap-4 md:grid-cols-[1fr_1.25fr_1.25fr]">
			<Field.Field onchange={() => save('physical')}>
				<Field.Label for="stock-physical">{m.stock_physical()}</Field.Label>
				<QuantityInput id="stock-physical" bind:value={physical} {units} {preferred} />
			</Field.Field>
			<Field.Field>
				<Field.Label for="stock-bin">{m.stock_bin()}</Field.Label>
				<Input
					id="stock-bin"
					bind:value={bin}
					placeholder={m.stock_optional()}
					onchange={() => save('bin')}
				/>
			</Field.Field>
			<Field.Field>
				<Field.Label for="stock-environment">{m.product_environment()}</Field.Label>
				<ShownValue id="stock-environment" value={environment} />
			</Field.Field>
		</div>
	</Section>
	{#if tab === 'products'}
		<Section title={m.stock_defects()} id="defects">
			{#snippet actions()}
				<IconButton href={resolve('/settings?tab=stock')} label={m.stock_discounts()}>
					<SettingsIcon />
				</IconButton>
			{/snippet}
			<Defects
				environmentId={detail.environment_id}
				variants={[item]}
				defects={detail.defects}
				{autosave}
				onchange={(updated: NonNullable<PageData['detail']>) => {
					if (physical != null && item.physical !== null && new Big(physical).eq(item.physical))
						physical = updated.item.physical;
					detail = updated;
				}}
			/>
		</Section>
	{/if}
	<Section title={m.stock_history()}>
		<Table.Root>
			<Table.Header>
				<Table.Row>
					<SortableHead {view} column="date" label={m.stock_date()} />
					<SortableHead {view} column="movement" label={m.stock_movement()} />
					<SortableHead {view} column="change" label={m.stock_change()} end />
					<SortableHead {view} column="balance" label={m.stock_after()} end />
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#await movements}
					<Table.Row>
						<Table.Cell colspan={4} role="status">{m.stock_loading()}</Table.Cell>
					</Table.Row>
				{:then rows}
					{#each rows as row (row.id)}
						{const sign = $derived(row.change === null ? 0 : new Big(row.change).cmp(0))}
						<Table.Row>
							<Table.Cell>
								<time datetime={row.occurred_at}>{date.format(new Date(row.occurred_at))}</time>
							</Table.Cell>
							<Table.Cell class="wrap-anywhere whitespace-normal">
								{movementLabels[row.operation]()}
								{#if row.operation === 'reserve' || row.operation === 'release'}
									· {quantity(row.quantity, row.unit)}
								{:else if row.severity}
									· {severities[row.severity]()}
								{/if}
								{#if row.other_environment_name}
									{sign > 0 ? '←' : '→'} {row.other_environment_name}
								{/if}
								{#if row.lot_cost !== null}
									· {m.stock_lot_cost()} {exactly(euros(), row.lot_cost)}
								{/if}
								{#if row.note}<span class="block text-xs text-muted-foreground">
										{row.note}
									</span>{/if}
							</Table.Cell>
							<Table.Cell
								class="text-right tabular-nums {sign < 0
									? 'text-destructive'
									: sign > 0
										? 'text-success'
										: ''}"
							>
								{sign > 0 ? '+' : ''}{quantity(row.change, row.unit)}
							</Table.Cell>
							<Table.Cell class="text-right tabular-nums">
								{quantity(row.balance, row.unit)}
							</Table.Cell>
						</Table.Row>
					{:else}
						<EmptyRow columns={4} icon={HistoryIcon} label={m.stock_no_history()} />
					{/each}
				{:catch error}
					<Table.Row>
						<Table.Cell colspan={4} role="alert">{ApiError.message(error)}</Table.Cell>
					</Table.Row>
				{/await}
			</Table.Body>
		</Table.Root>
		<TablePagination {view} list="movements" />
	</Section>
</div>
