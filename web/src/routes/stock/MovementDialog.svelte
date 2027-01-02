<script lang="ts">
	import TrashIcon from '@lucide/svelte/icons/trash-2';
	import Big from 'big.js';
	import { getAbortSignal, untrack } from 'svelte';

	import { ApiError } from '#lib/api/errors.js';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import AddRow from '#lib/components/AddRow.svelte';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import IconButton from '#lib/components/IconButton.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import ShownValue from '#lib/components/ShownValue.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { display } from '#lib/display.svelte.js';
	import { m } from '#lib/paraglide/messages.js';
	import { TableView } from '#lib/table-view.svelte.js';
	import { quantityUnits } from '../components/materials.js';
	import type { Environment } from '../machines/machines.js';
	import {
		catalogue,
		key,
		nameOf,
		operations,
		preview,
		record,
		reference,
		type Batch,
		type Effect,
		type Operation
	} from './movements.js';
	import { labels, quantity, type StockItem } from './stock.svelte.js';

	let {
		environmentId,
		items,
		environments = [],
		transfer = false,
		receipt,
		missingOnly = false,
		missingChoices,
		onclose,
		onsaved
	}: {
		environmentId: number;
		items: StockItem[];
		environments?: Environment[];
		transfer?: boolean;
		/** Suggested receipt in the reference unit. Null starts a receipt with no estimate. */
		receipt?: string | null;
		missingOnly?: boolean;
		missingChoices?: Catalogue;
		onclose: () => void;
		onsaved: () => void;
	} = $props();

	type Line = {
		id: number;
		item?: StockItem;
		amount?: string | null;
		opening?: string | null;
		cost: string;
	};
	type Movement = Exclude<Operation, 'reset'>;
	const reasons = {
		count: m.stock_inventory,
		receipt: operations.receipt,
		withdraw: operations.withdraw,
		reserve: operations.reserve,
		release: operations.release
	};
	const amounts = {
		count: m.stock_counted,
		receipt: m.stock_received,
		withdraw: m.stock_to_withdraw,
		reserve: m.stock_to_reserve,
		release: m.stock_to_release,
		transfer: m.stock_to_transfer
	};

	let sequence = 0;
	function line(item?: StockItem): Line {
		return { id: ++sequence, item, cost: '' };
	}

	let lines = $state<Line[]>(
		untrack(() => {
			const rows = items.length ? items.map(line) : [line()];
			if (receipt != null) rows[0].amount = receipt;
			return rows;
		})
	);
	let operation = $state<Movement>(
		untrack(() => (transfer ? 'transfer' : receipt !== undefined ? 'receipt' : 'count'))
	);
	let source = $state(untrack(() => environmentId));
	const destinations = $derived(environments.filter((entry) => entry.id !== source));
	let destination = $derived(
		transfer && destinations.length === 1 ? destinations[0].id : undefined
	);
	const destinationName = $derived(destinations.find((entry) => entry.id === destination)?.name);
	let note = $state('');
	let costs = $state(false);
	const showCosts = $derived(operation === 'receipt' && costs);
	const reserving = $derived(operation === 'reserve' || operation === 'release');
	const balance = $derived(reserving ? 'available' : 'physical');
	const amountLabel = $derived(amounts[operation]());
	let saving = $state(false);

	type Catalogue = Awaited<ReturnType<typeof catalogue>>;
	let stock = $state.raw<{ from: Catalogue; to?: Catalogue }>();
	let loadError = $state<string>();

	$effect(() => {
		if (missingOnly) {
			stock = missingChoices ? { from: missingChoices } : undefined;
			return;
		}
		const signal = getAbortSignal();
		const arrival = destination;
		const departure = source;
		Promise.all([catalogue(departure), arrival ? catalogue(arrival) : undefined]).then(
			([from, to]) => {
				if (!signal.aborted) stock = { from, to };
			},
			(error: unknown) => {
				if (!signal.aborted) loadError = ApiError.message(error);
			}
		);
	});

	function changeWorkshop(from: number, to?: number) {
		if (from === source && (to === undefined || to === destination)) return;
		stock = undefined;
		loadError = undefined;
		source = from;
		destination = destinations.length === 1 ? destinations[0].id : to;
		for (const row of lines) row.opening = undefined;
	}

	function select(row: Line, choice: string) {
		const item = stock?.from[choice]?.item;
		if (!item || (row.item && key(row.item) === choice)) return;
		row.item = item;
		row.amount = undefined;
		row.opening = undefined;
		row.cost = '';
	}

	function needsOpening(item: StockItem) {
		if (operation === 'receipt') return item.physical === null;
		return transfer && stock?.to && stock.to[key(item)]?.item.physical == null;
	}

	const batch = $derived.by((): Batch | undefined => {
		if ((!missingOnly && !stock) || !lines.length || (transfer && !destination)) return;
		const entries: Batch['lines'] = [];
		for (const row of lines) {
			if (!row.item || row.amount == null) return;
			const item = missingOnly ? row.item : stock?.from[key(row.item)]?.item;
			if (!item || (needsOpening(item) && row.opening == null)) return;
			entries.push({
				reference: reference(item),
				unit: item.unit,
				quantity: row.amount,
				opening_count: needsOpening(item) ? row.opening : undefined,
				lot_cost: showCosts ? row.cost.trim().replace(',', '.') || undefined : undefined
			});
		}
		return {
			operation,
			uncounted_only: missingOnly,
			lines: entries,
			note: note.trim() || undefined,
			destination_id: destination
		};
	});

	// A preview belongs to the exact inputs sent to the server, in entry order even when the table is sorted.
	let checked = $state.raw<{ batch: Batch; effects?: Effect[]; error?: string }>();
	const result = $derived(checked?.batch === batch ? checked : undefined);
	$effect(() => {
		const request = batch;
		if (!request) return;
		const signal = getAbortSignal();
		preview(source, request, signal).then(
			({ lines: effects }) => {
				if (!signal.aborted) checked = { batch: request, effects };
			},
			(error: unknown) => {
				if (!signal.aborted) checked = { batch: request, error: ApiError.message(error) };
			}
		);
	});

	async function save() {
		if (!result?.effects || saving) return;
		const request = result.batch;
		saving = true;
		try {
			await record(source, request);
			onsaved();
		} catch (error) {
			checked = { batch: request, error: ApiError.message(error) };
			throw error;
		} finally {
			saving = false;
		}
	}

	const rows = $derived(
		lines.map((row, index) => {
			const item = row.item && (stock?.from[key(row.item)]?.item ?? row.item);
			const effect = result?.effects?.[index];
			return {
				row,
				item,
				effect,
				before: (effect?.before ?? item)?.[balance] ?? null,
				after: effect?.after[balance] ?? null
			};
		})
	);
	const view = new TableView<(typeof rows)[number]>(
		() => rows,
		{
			name: ({ item }) => (item ? nameOf(item) : ''),
			before: ({ before }) => new Big(before ?? -1),
			quantity: ({ row }) => new Big(row.amount ?? -1),
			after: ({ after }) => new Big(after ?? -1)
		},
		'whole',
		({ item }) => (item ? 1 : 0)
	);

	function focusAmount(event: Event) {
		const field = document.getElementById('movement-amount-1');
		if (!field) return;
		event.preventDefault();
		field.focus();
	}
</script>

{#snippet workshop(
	label: string,
	options: Environment[],
	value: number | undefined,
	change: (id: number) => void
)}
	<Field.Field>
		<Field.Label for={label}>{label}</Field.Label>
		<Select.Root
			type="single"
			value={String(value ?? '')}
			onValueChange={(id) => change(Number(id))}
		>
			<Select.Trigger id={label} aria-label={label} class="w-full">
				<span class="truncate">
					{options.find((entry) => entry.id === value)?.name ?? m.stock_select_environment()}
				</span>
			</Select.Trigger>
			<Select.Content>
				{#each options as entry (entry.id)}
					<Select.Item value={String(entry.id)} label={entry.name} />
				{/each}
			</Select.Content>
		</Select.Root>
	</Field.Field>
{/snippet}

<Dialog.Root open onOpenChange={(open) => !open && !saving && onclose()}>
	<Dialog.Content
		class="max-sm:p-4 sm:max-w-[824px]"
		showCloseButton={!saving}
		onOpenAutoFocus={focusAmount}
	>
		<Dialog.Header>
			<Dialog.Title>{transfer ? m.stock_transfer_title() : m.stock_enter()}</Dialog.Title>
		</Dialog.Header>
		<Dialog.Body class="min-w-0 space-y-4">
			<div class="flex flex-col gap-3 sm:flex-row">
				{#if transfer}
					<div class="min-w-0 sm:w-50 sm:shrink-0">
						{@render workshop(m.stock_departure(), environments, source, (id) =>
							changeWorkshop(id)
						)}
					</div>
					<div class="min-w-0 sm:w-50 sm:shrink-0">
						{#if destinations.length === 1}
							<Field.Field>
								<Field.Label for="movement-destination">{m.stock_destination()}</Field.Label>
								<ShownValue id="movement-destination" value={destinations[0].name} />
							</Field.Field>
						{:else}
							{@render workshop(m.stock_destination(), destinations, destination, (id) =>
								changeWorkshop(source, id)
							)}
						{/if}
					</div>
				{:else}
					<Field.Field class="sm:w-50 sm:shrink-0">
						<Field.Label for="movement-reason">{m.stock_reason()}</Field.Label>
						<Select.Root
							type="single"
							value={operation}
							disabled={missingOnly}
							onValueChange={(value) => {
								if (operation === 'receipt' && receipt != null && value !== 'receipt')
									for (const row of lines)
										if (row.amount === receipt && row.item && key(row.item) === key(items[0]))
											row.amount = undefined;
								operation = value as Movement;
								note = '';
							}}
						>
							<Select.Trigger id="movement-reason" aria-label={m.stock_reason()} class="w-full">
								{operation === 'count' ? m.stock_inventory() : operations[operation]()}
							</Select.Trigger>
							<Select.Content>
								{#each Object.entries(reasons) as [value, label] (value)}
									<Select.Item {value} label={label()} />
								{/each}
							</Select.Content>
						</Select.Root>
					</Field.Field>
				{/if}
				{#if operation !== 'count'}
					<Field.Field>
						<Field.Label for="movement-note">
							{operation === 'receipt'
								? m.stock_supplier_or_reference()
								: transfer
									? m.piece_reference()
									: m.stock_note()}
						</Field.Label>
						<Input id="movement-note" bind:value={note} placeholder={m.stock_optional()} />
					</Field.Field>
				{/if}
			</div>

			<div class="rounded-lg border">
				<Table.Root class="max-sm:block [&_td]:px-2.5 [&_th]:px-2.5">
					<Table.Header class="max-sm:sr-only">
						<Table.Row>
							<SortableHead {view} column="name" label={m.piece_reference()} class="w-2/5" />
							<SortableHead
								{view}
								column="before"
								label={reserving ? m.stock_available() : m.stock_physical()}
								end
							/>
							<SortableHead {view} column="quantity" label={amountLabel} />
							<SortableHead {view} column="after" label={m.stock_after()} end />
							{#if showCosts}<Table.Head>{m.stock_lot_cost()}</Table.Head>{/if}
							<Table.Head class="w-px"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body
						class="max-sm:block max-sm:[&_td:only-child]:block max-sm:[&>tr:has(td:only-child)]:block"
					>
						{#if (!missingOnly || (missingChoices && lines.length < Object.keys(missingChoices).length)) && !lines.some((row) => !row.item)}
							<AddRow
								columns={showCosts ? 6 : 5}
								label={m.stock_add_reference()}
								onclick={() => lines.unshift(line())}
							/>
						{/if}
						{#each view.rows as { row, item, before, after, effect } (row.id)}
							<Table.Row
								data-pending={!item || undefined}
								class="max-sm:grid max-sm:grid-cols-[minmax(0,1fr)_auto] max-sm:items-center max-sm:[&_td]:h-auto"
							>
								<Table.Cell class="min-w-48 max-sm:row-start-1 max-sm:min-w-0">
									{#if stock}
										{const choices = $derived(stock.from)}
										<CreatableCombobox
											id={'movement-reference-' + row.id}
											label={m.piece_reference()}
											options={Object.keys(choices).filter(
												(choice) =>
													!lines.some(
														(other) => other !== row && other.item && key(other.item) === choice
													)
											)}
											optionLabel={(choice: string) => nameOf(choices[choice].item)}
											group={(choice: string) => labels[choices[choice].tab]()}
											bind:value={
												() => (item && choices[key(item)] ? key(item) : ''),
												(choice) => select(row, choice)
											}
											placeholder={m.stock_choose_reference()}
											wrap
										/>
									{:else}
										<span class="whitespace-normal">{item ? nameOf(item) : m.stock_loading()}</span>
									{/if}
								</Table.Cell>
								{#if item}
									{const units = $derived(quantityUnits(item.unit))}
									{const preferred = $derived(
										item.unit === 'gram' ? display.mass_unit : display.length_unit
									)}
									<Table.Cell class="text-right tabular-nums max-sm:col-span-2 max-sm:row-start-2">
										<span class="float-left text-muted-foreground sm:hidden">
											{reserving ? m.stock_available() : m.stock_physical()}
										</span>
										{quantity(before, item.unit)}
										{#if destination}
											<span class="block text-xs text-muted-foreground">
												→ {quantity(
													effect?.destination_before?.physical ??
														stock?.to?.[key(item)]?.item.physical ??
														null,
													item.unit
												)}
											</span>
										{/if}
									</Table.Cell>
									<Table.Cell class="min-w-36 max-sm:col-span-2">
										{#key key(item)}
											<div class="space-y-2">
												{#if needsOpening(item)}
													{const opening = $derived(
														destinationName
															? m.stock_opening_at({ workshop: destinationName })
															: m.stock_opening()
													)}
													<Field.Label class="whitespace-normal" for={'movement-opening-' + row.id}>
														{opening}
													</Field.Label>
													<QuantityInput
														id={'movement-opening-' + row.id}
														bind:value={row.opening}
														{units}
														{preferred}
														required
													/>
												{/if}
												<Field.Label
													for={'movement-amount-' + row.id}
													class={!needsOpening(item) ? 'sm:sr-only' : ''}
												>
													{amountLabel}
												</Field.Label>
												<QuantityInput
													id={'movement-amount-' + row.id}
													label={amountLabel + ' · ' + item.name}
													bind:value={row.amount}
													{units}
													{preferred}
													required
												/>
											</div>
										{/key}
									</Table.Cell>
									<Table.Cell class="text-right tabular-nums max-sm:col-span-2">
										<span class="float-left text-muted-foreground sm:hidden">
											{m.stock_after()}
										</span>
										<span
											class={after === null || before === after
												? ''
												: before === null || new Big(after).gt(before)
													? 'text-success'
													: 'text-destructive'}
										>
											{quantity(after, item.unit)}
										</span>
										{#if destination}
											<span class="block text-xs text-muted-foreground">
												→ {quantity(effect?.destination_after?.physical ?? null, item.unit)}
											</span>
										{/if}
									</Table.Cell>
									{#if showCosts}
										<Table.Cell class="min-w-24 max-sm:col-span-2">
											<Field.Label for={'movement-cost-' + row.id} class="mb-2 sm:sr-only">
												{m.stock_lot_cost()}
											</Field.Label>
											<Input
												id={'movement-cost-' + row.id}
												inputmode="decimal"
												bind:value={row.cost}
											/>
										</Table.Cell>
									{/if}
								{:else}
									<Table.Cell colspan={showCosts ? 4 : 3} class="max-sm:hidden" />
								{/if}
								<Table.Cell class="max-sm:col-start-2 max-sm:row-start-1">
									{#if !missingOnly || lines.length > 1}
										<IconButton
											label={m.delete()}
											tone="destructive"
											onclick={() => (lines = lines.filter((entry) => entry !== row))}
										>
											<TrashIcon />
										</IconButton>
									{/if}
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			</div>

			{#if operation === 'receipt'}
				<Field.Field orientation="horizontal">
					<Checkbox id="movement-costs" bind:checked={costs} />
					<Field.Label for="movement-costs">{m.stock_with_costs()}</Field.Label>
				</Field.Field>
			{/if}
			{#if loadError || result?.error}
				<p role="alert" class="text-destructive">{loadError ?? result?.error}</p>
			{/if}
		</Dialog.Body>
		<Dialog.Footer>
			<Button variant="outline" disabled={saving} onclick={onclose}>{m.cancel()}</Button>
			<ActionButton action={save} disabled={!result?.effects}>{m.stock_validate()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
