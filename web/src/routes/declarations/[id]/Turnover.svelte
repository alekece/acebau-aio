<script lang="ts">
	import CopyIcon from '@lucide/svelte/icons/copy';
	import EyeIcon from '@lucide/svelte/icons/eye';
	import Big from 'big.js';
	import { page } from '$app/state';
	import { resolve } from '$app/paths';
	import { pushState } from '$app/navigation';
	import IconButton from '#lib/components/IconButton.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { isRowClick } from '#lib/row-click.js';
	import { bookDate, money } from '../../accounting/book.js';
	import { fields, keys, valueOfReceipt, type RecordRow } from '../../accounting/receipts.js';
	import { copyAmount, type Declaration } from '../declarations.js';
	import { categories, reportedCategories, type Lines } from './urssaf.js';

	let {
		lines,
		figures,
		filed = false
	}: { lines: Lines; figures?: Declaration['figures']; filed?: boolean } = $props();
	const receipts = $derived(new Map(lines.receipts.map((row) => [row.id, row])));
	const unassigned = $derived(lines.urssaf?.find((group) => group.category === null));
	const rows = $derived(
		categories.filter(
			(category) =>
				reportedCategories(lines).includes(category) ||
				figures?.some((figure) => figure.field === category.field && !new Big(figure.amount).eq(0))
		)
	);
	const difference = $derived(
		figures?.some(
			(figure) =>
				!new Big(figure.amount).eq(
					lines.urssaf?.find((group) => group.category === figure.field)?.net ?? '0'
				)
		)
	);
	const showCollected = $derived(!figures?.length || difference);
	let selected = $state<(typeof categories)[number]>();
	const group = $derived(lines.urssaf?.find((item) => item.category === selected?.field));
	const selection = $derived(page.state.declarationReceipt);
	const receipt = $derived(selection?.filed === filed ? receipts.get(selection.id) : undefined);
	let lastReceipt: number | undefined;
	function inspect(row: RecordRow) {
		lastReceipt = row.id;
		void pushState('', { declarationReceipt: { id: row.id, filed } });
	}
	function restoreFocus() {
		if (lastReceipt != null) {
			document
				.getElementById('receipt-' + filed + '-' + lastReceipt)
				?.focus({ preventScroll: true });
		}
	}
</script>

{#snippet mapping()}
	<Button
		href={resolve('/settings?tab=business')}
		variant="link"
		class="h-auto p-0 whitespace-normal"
	>
		{m.urssaf_review_mapping()}
	</Button>
{/snippet}

{#snippet source(row: RecordRow, short = false)}
	<Button
		id={'receipt-' + filed + '-' + row.id}
		variant="ghost"
		class="h-auto w-full justify-between gap-3 px-0 text-left font-medium whitespace-normal"
		onclick={() => inspect(row)}
	>
		<span class="wrap-anywhere">
			{row.customer}{#if !short}
				· {bookDate(row.collection_date)}{/if}
		</span>
		{#if !short}<span class="shrink-0 tabular-nums">{money(row.net)}</span>{/if}
	</Button>
{/snippet}

<section class="space-y-4">
	<h2 class="font-semibold">{m.declaration_turnover()}</h2>
	{#if difference}<p role="status">{m.declaration_difference()}</p>{/if}
	<div class="overflow-hidden rounded-lg border">
		<Table.Root>
			<Table.Header>
				<Table.Row>
					<Table.Head class="w-28 max-sm:hidden">{m.purchase_category()}</Table.Head>
					<Table.Head class="whitespace-normal">{m.urssaf_nature()}</Table.Head>
					{#if figures}<Table.Head class="text-right whitespace-normal">
							{m.urssaf_declared()}
						</Table.Head>{/if}
					{#if showCollected}<Table.Head class="text-right whitespace-normal">
							{figures ? m.urssaf_turnover() : m.urssaf_reportable()}
						</Table.Head>{/if}
					<Table.Head class="w-28 text-right max-sm:w-10 max-sm:px-1">{m.row_actions()}</Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each rows as category (category.field)}
					{const item = $derived(lines.urssaf?.find((line) => line.category === category.field))}
					{const amount = $derived(item?.net ?? '0')}
					{const declared = $derived(figures?.find((figure) => figure.field === category.field))}
					{const open = $derived(() => (selected = category))}
					<Table.Row
						class={item ? 'cursor-pointer' : ''}
						onclick={(event: MouseEvent) => {
							if (item && isRowClick(event)) open();
						}}
					>
						<Table.Cell class="max-sm:hidden">
							<Badge variant="secondary" class="min-w-10 rounded-md text-xs">{category.code}</Badge>
						</Table.Cell>
						<Table.Cell class="whitespace-normal max-sm:px-2">
							<span class="mr-1 text-xs text-muted-foreground sm:hidden">{category.code}</span>
							{category.label()}
						</Table.Cell>
						{#if figures}<Table.Cell class="text-right font-semibold tabular-nums max-sm:px-1">
								{declared ? money(declared.amount) : '—'}
							</Table.Cell>{/if}
						{#if showCollected}<Table.Cell
								class="text-right font-semibold tabular-nums max-sm:px-1"
							>
								{lines.urssaf ? money(amount) : '—'}
							</Table.Cell>{/if}
						<Table.Cell class="text-right max-sm:px-1">
							{#if item}<IconButton
									label={m.declaration_detail({ label: category.label() })}
									onclick={open}
								>
									<EyeIcon />
								</IconButton>{/if}
							{#if !filed}<IconButton
									label={m.declaration_copy({ category: category.label() })}
									onclick={() => copyAmount(amount)}
								>
									<CopyIcon />
								</IconButton>{/if}
						</Table.Cell>
					</Table.Row>
				{/each}
			</Table.Body>
			{#if lines.collected_net != null && rows.length > 1 && showCollected}
				<Table.Footer>
					<Table.Row class="font-semibold">
						<Table.Cell class="max-sm:hidden"></Table.Cell>
						<Table.Cell colspan={figures ? 2 : 1} class="whitespace-normal">
							{m.urssaf_turnover()}
						</Table.Cell>
						<Table.Cell class="text-right tabular-nums">{money(lines.collected_net)}</Table.Cell>
						<Table.Cell />
					</Table.Row>
				</Table.Footer>
			{/if}
		</Table.Root>
	</div>
</section>
{#if !lines.urssaf}
	{#each lines.receipts as row (row.id)}{@render source(row)}{/each}
{:else if unassigned}
	<section class="space-y-2">
		<h2 class="font-semibold">{m.urssaf_review()} · {m.urssaf_unassigned()}</h2>
		{@render mapping()}
		<div class="divide-y rounded-lg border">
			{#each unassigned.activities as activity (activity.activity)}
				<div class="p-3">
					<div class="mb-1 flex justify-between gap-2 font-semibold">
						<span class="wrap-anywhere">{activity.activity}</span>
						{#if activity.receipt_ids.length > 1}{money(activity.net)}{/if}
					</div>
					{#each activity.receipt_ids as id (id)}
						{const row = $derived(receipts.get(id))}
						{#if row}{@render source(row)}{/if}
					{/each}
				</div>
			{/each}
		</div>
	</section>
{/if}

{#if receipt || (selected && group)}
	<Dialog.Root
		open
		onOpenChange={(open) => {
			if (open) return;
			if (receipt) history.back();
			else selected = undefined;
		}}
	>
		<Dialog.Content
			class="wrap-anywhere sm:max-w-4xl"
			onCloseAutoFocus={(event: Event) => {
				if (
					lastReceipt != null &&
					document.getElementById('receipt-' + filed + '-' + lastReceipt)
				) {
					event.preventDefault();
					restoreFocus();
				}
			}}
		>
			{#if receipt}
				<Dialog.Header><Dialog.Title>{receipt.customer}</Dialog.Title></Dialog.Header>
				<Dialog.Body>
					<dl class="divide-y tabular-nums">
						{#each keys as key (key)}
							{#if receipt[key]}<div class="flex justify-between gap-3 py-2">
									<dt class="text-muted-foreground">{fields[key]()}</dt>
									<dd class="text-right font-medium">{valueOfReceipt(receipt, key)}</dd>
								</div>{/if}
						{/each}
					</dl>
				</Dialog.Body>
				{#if group}
					<Dialog.Footer>
						<Button variant="outline" onclick={() => history.back()}>
							{m.urssaf_receipts_back()}
						</Button>
					</Dialog.Footer>
				{/if}
			{:else if selected && group}
				<Dialog.Header>
					<Dialog.Title>{selected.label()} · {money(group.net)}</Dialog.Title>
				</Dialog.Header>
				<Dialog.Body>
					<div class="rounded-lg border" {@attach restoreFocus}>
						<Table.Root>
							<Table.Header>
								<Table.Row>
									<Table.Head>{m.receipt_activity()}</Table.Head>
									<Table.Head>{m.receipt_collected()}</Table.Head>
									<Table.Head>{m.receipt_customer()}</Table.Head>
									<Table.Head>{m.receipt_reference()}</Table.Head>
									<Table.Head class="text-right">{m.receipt_net()}</Table.Head>
								</Table.Row>
							</Table.Header>
							<Table.Body>
								{#each group.activities as activity (activity.activity)}
									{#each activity.receipt_ids as id (id)}
										{const row = $derived(receipts.get(id))}
										{#if row}
											<Table.Row
												class="cursor-pointer"
												onclick={(event: MouseEvent) => {
													if (isRowClick(event)) inspect(row);
												}}
											>
												<Table.Cell>{activity.activity}</Table.Cell>
												<Table.Cell>{bookDate(row.collection_date)}</Table.Cell>
												<Table.Cell>{@render source(row, true)}</Table.Cell>
												<Table.Cell>{row.reference ?? '—'}</Table.Cell>
												<Table.Cell class="text-right tabular-nums">{money(row.net)}</Table.Cell>
											</Table.Row>
										{/if}
									{/each}
								{/each}
							</Table.Body>
						</Table.Root>
					</div>
				</Dialog.Body>
				<Dialog.Footer>{@render mapping()}</Dialog.Footer>
			{/if}
		</Dialog.Content>
	</Dialog.Root>
{/if}
