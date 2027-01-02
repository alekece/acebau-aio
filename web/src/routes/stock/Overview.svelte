<script lang="ts">
	import BoxesIcon from '@lucide/svelte/icons/boxes';
	import ClipboardListIcon from '@lucide/svelte/icons/clipboard-list';
	import PackageIcon from '@lucide/svelte/icons/package';
	import PackagePlusIcon from '@lucide/svelte/icons/package-plus';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import ScanEyeIcon from '@lucide/svelte/icons/scan-eye';
	import SpoolIcon from '@lucide/svelte/icons/spool';
	import Big from 'big.js';
	import { getAbortSignal, tick, untrack } from 'svelte';
	import { snapshot, goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { components, operations } from '#lib/api/schema.js';
	import { settled } from '#lib/autosave.svelte.js';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import Figure from '#lib/components/Figure.svelte';
	import IconButton from '#lib/components/IconButton.svelte';
	import RowLink from '#lib/components/RowLink.svelte';
	import Section from '#lib/components/Section.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import SwatchDot from '#lib/components/SwatchDot.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Progress } from '#lib/components/ui/progress/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';
	import MovementDialog from './MovementDialog.svelte';
	import MovementHistory from './MovementHistory.svelte';
	import PanelPages from './PanelPages.svelte';
	import PeriodPicker from './Period.svelte';
	import Purchase from './Purchase.svelte';
	import { availability, quantity, stockResource, type Period } from './stock.svelte.js';

	let { environmentId }: { environmentId: number } = $props();
	type PurchaseRow = components['schemas']['StockPurchase'];
	type Query = NonNullable<operations['get_stock_overview']['parameters']['query']>;
	const limit = 5;
	let data = $state.raw<components['schemas']['StockOverview']>();
	let error = $state<string>();
	let pending = $state(true);
	let refresh = $state(0);
	let days = $state<Period>('30');
	let idlePage = $state(1);
	let purchasePage = $state(1);
	const view = new TableView({ total: () => data?.purchases.total ?? 0 }, {});
	const shortcuts = [
		{
			field: 'filaments',
			label: m.stock_reorder_filaments,
			icon: SpoolIcon,
			href: '/stock?tab=filaments&reorder=1'
		},
		{
			field: 'materials',
			label: m.stock_reorder_materials,
			icon: BoxesIcon,
			href: '/stock?tab=materials&reorder=1'
		},
		{
			field: 'uncounted',
			label: m.stock_uncounted_list,
			icon: ClipboardListIcon,
			href: '/stock?uncounted=1'
		},
		{
			field: 'defects',
			label: m.stock_defective_products,
			icon: ScanEyeIcon,
			href: '/stock?tab=products&defects=all'
		}
	] as const;
	snapshot({
		id: untrack(() => 'overview.' + environmentId),
		capture: () => ({ days, idlePage, purchasePage, sort: $state.snapshot(view.sort) }),
		restore: (saved) => {
			days = saved.days;
			idlePage = saved.idlePage;
			purchasePage = saved.purchasePage;
			view.sort = saved.sort;
		}
	});
	$effect(() => {
		void refresh;
		const signal = getAbortSignal();
		const query: Query = {
			environment_id: environmentId,
			days,
			limit,
			idle_offset: (idlePage - 1) * limit,
			purchase_offset: (purchasePage - 1) * limit,
			sort: view.sort?.column as Query['sort'],
			descending: view.sort?.descending
		};
		pending = true;
		error = undefined;
		settled(stockResource)
			.then(() => ApiError.unwrap(api.GET('/api/stock/overview', { params: { query }, signal })))
			.then(
				(result) => {
					if (signal.aborted) return;
					const purchases = Math.max(1, Math.ceil(result.purchases.total / limit));
					const idle = Math.max(1, Math.ceil(result.idle.total / limit));
					if (purchasePage > purchases || idlePage > idle) {
						purchasePage = Math.min(purchasePage, purchases);
						idlePage = Math.min(idlePage, idle);
						return;
					}
					data = result;
					pending = false;
				},
				(cause: unknown) => {
					if (!signal.aborted) {
						error = ApiError.message(cause);
						pending = false;
					}
				}
			);
	});
	let dialog = $state.raw<{ trigger: HTMLElement; row?: PurchaseRow }>();
	function start(event: MouseEvent, row?: PurchaseRow) {
		if (event.currentTarget instanceof HTMLElement) dialog = { trigger: event.currentTarget, row };
	}
	async function close(saved = false) {
		const trigger = dialog?.trigger;
		dialog = undefined;
		if (saved) refresh++;
		await tick();
		trigger?.focus();
	}
	function width(value: string | null, maximum: string | null) {
		if (!value || !maximum || new Big(maximum).eq(0)) return 0;
		return new Big(value).times(100).div(maximum).round(2).toNumber();
	}
</script>

{#if error}<p role="alert">{error}</p>
{:else if !data}<p role="status">{m.stock_loading()}</p>
{:else}
	<div
		class="grid min-w-0 grid-cols-2 gap-px overflow-hidden rounded-lg border bg-border lg:grid-cols-4 [&>div]:rounded-none [&>div]:border-0 max-sm:[&>div]:p-2"
	>
		{#each shortcuts as shortcut (shortcut.field)}
			<Figure label={shortcut.label()} icon={shortcut.icon}>
				<a
					href={resolve(shortcut.href)}
					class="text-xl font-semibold tabular-nums outline-none after:absolute after:inset-0 hover:after:bg-muted/30 focus-visible:after:ring-2 focus-visible:after:ring-ring focus-visible:after:ring-inset"
					aria-label={shortcut.label() + ' · ' + data[shortcut.field]}
				>
					{data[shortcut.field]}
				</a>
			</Figure>
		{/each}
	</div>
	<div class="flex justify-end">
		<Button class="max-sm:w-full" onclick={(event: MouseEvent) => start(event)}>
			<PlusIcon />{m.stock_enter()}
		</Button>
	</div>
	<div class="grid min-w-0 gap-4 lg:grid-cols-2" aria-busy={pending}>
		<Section title={m.stock_reorder()}>
			<div class="flex h-[23.5rem] flex-col">
				<div class="min-h-0 flex-1 overflow-auto">
					<Table.Root
						class="max-sm:text-xs [&_td]:px-2 max-sm:[&_td]:px-1 [&_th]:px-2 max-sm:[&_th]:px-1"
					>
						<Table.Header>
							<Table.Row>
								<SortableHead {view} column="name" label={m.piece_reference()} />
								<SortableHead {view} column="available" label={m.stock_available()} end />
								<Table.Head class="text-right">{m.stock_purchase()}</Table.Head>
								<Table.Head class="w-px"><span class="sr-only">{m.row_actions()}</span></Table.Head>
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each data.purchases.records as row (row.item.kind + row.item.id)}
								{const item = $derived(row.item)}
								{const tab = $derived(item.kind === 'filament' ? 'filaments' : 'materials')}
								{const href = $derived(
									resolve(`/stock/[tab]/[id]?environment=${environmentId}`, {
										tab,
										id: String(item.id)
									})
								)}
								<Table.Row
									class="h-[3.75rem] cursor-pointer"
									onclick={(event: MouseEvent) => isRowClick(event) && goto(href)}
								>
									<Table.Cell class="w-full wrap-anywhere whitespace-normal">
										<span class="flex items-center gap-1.5">
											{#if item.shade}<SwatchDot color={item.shade} />{:else}<PackageIcon
													class="size-4 shrink-0 text-muted-foreground"
												/>{/if}
											<RowLink {href}>{item.name}</RowLink>
										</span>
									</Table.Cell>
									<Table.Cell class="text-right tabular-nums {availability(item, tab)}">
										{quantity(item.available, item.unit)}
									</Table.Cell>
									<Table.Cell class="min-w-24 text-right tabular-nums">
										<Purchase {row} />
									</Table.Cell>
									<Table.Cell>
										<IconButton
											label={m.stock_receive_item({ name: item.name })}
											disabled={pending}
											onclick={(event: MouseEvent) => start(event, row)}
										>
											<PackagePlusIcon />
										</IconButton>
									</Table.Cell>
								</Table.Row>
							{:else}
								<EmptyRow columns={4} icon={PackageIcon} label={m.stock_nothing_to_buy()} />
							{/each}
						</Table.Body>
					</Table.Root>
				</div>
				<PanelPages count={data.purchases.total} {limit} bind:page={purchasePage} />
			</div>
		</Section>
		<Section title={m.stock_idle()}>
			{#snippet actions()}
				<PeriodPicker
					{days}
					onchange={(period: Period) => {
						days = period;
						idlePage = 1;
					}}
				/>
			{/snippet}
			<div class="flex h-[23.5rem] flex-col">
				<div class="grid min-h-0 flex-1 grid-rows-5 gap-1 overflow-auto p-3">
					{#each data.idle.records as { item, range } (item.id)}
						<a
							href={resolve(`/stock/[tab]/[id]?environment=${environmentId}&days=${days}`, {
								tab: 'filaments',
								id: String(item.id)
							})}
							class="flex min-w-0 flex-col justify-center gap-1 rounded-sm p-1 text-sm outline-none hover:bg-muted/50 focus-visible:ring-2 focus-visible:ring-ring"
						>
							<span class="flex min-w-0 items-center gap-2 font-medium">
								{#if item.shade}<SwatchDot color={item.shade} />{/if}
								<span class="truncate">{item.label}</span>
								<span class="ml-auto tabular-nums">{quantity(item.physical, item.unit)}</span>
							</span>
							<span class="truncate text-xs text-muted-foreground">{range}</span>
							<Progress
								aria-hidden="true"
								value={width(item.physical, data.heaviest)}
								class="shrink-0"
							/>
						</a>
					{:else}<p class="row-span-5 self-center text-center text-sm text-muted-foreground">
							{m.stock_no_idle()}
						</p>{/each}
				</div>
				<PanelPages count={data.idle.total} {limit} bind:page={idlePage} />
			</div>
		</Section>
	</div>
{/if}
<MovementHistory query={{ environment_id: environmentId }} {refresh} />
{#if dialog}
	<MovementDialog
		{environmentId}
		items={dialog.row ? [dialog.row.item] : []}
		receipt={dialog.row ? (dialog.row.purchase === '0' ? null : dialog.row.purchase) : undefined}
		onclose={() => close()}
		onsaved={() => close(true)}
	/>
{/if}
