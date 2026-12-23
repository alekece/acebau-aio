<script lang="ts">
	import CopyIcon from '@lucide/svelte/icons/copy';
	import { toast } from 'svelte-sonner';
	import { pushState } from '$app/navigation';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { exactly } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { isRowClick } from '#lib/row-click.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { bookDate, money } from '../../accounting/book.js';
	import type { RecordRow } from '../../accounting/receipts.js';
	import type { Declaration } from '../declarations.js';
	import { categories, type Lines } from './urssaf.js';

	let {
		lines,
		figures,
		filed = false
	}: { lines: Lines; figures?: Declaration['figures']; filed?: boolean } = $props();
	const euro = new Intl.NumberFormat(getLocale(), {
		style: 'currency',
		currency: 'EUR',
		minimumFractionDigits: 0
	});
	const receipts = $derived(new Map(lines.receipts.map((row) => [row.id, row])));
	const unassigned = $derived(lines.urssaf?.find((group) => group.category === null));
	let expanded = $state<string>();

	async function copy(amount: string) {
		try {
			await navigator.clipboard.writeText(amount);
			toast.success(m.urssaf_copied());
		} catch {
			toast.error(m.urssaf_copy_failed());
		}
	}
</script>

{#snippet source(row: RecordRow)}
	<Button
		id={'receipt-' + filed + '-' + row.id}
		variant="ghost"
		class="h-auto w-full justify-between gap-3 text-left whitespace-normal"
		onclick={() => pushState('', { declarationReceipt: { id: row.id, filed } })}
	>
		<span class="wrap-anywhere">{row.customer} · {bookDate(row.collection_date)}</span>
		<span class="shrink-0 tabular-nums">{money(row.net)}</span>
	</Button>
{/snippet}

{#snippet activities(group: NonNullable<Lines['urssaf']>[number])}
	{#each group.activities as activity (activity.activity)}
		<div class="p-3">
			<div class="mb-1 flex justify-between gap-2 font-semibold">
				<span class="wrap-anywhere">{activity.activity}</span><span class="shrink-0 tabular-nums">
					{money(activity.net)}
				</span>
			</div>
			{#each activity.receipt_ids as id (id)}
				{@const row = receipts.get(id)}
				{#if row}{@render source(row)}{/if}
			{/each}
		</div>
	{/each}
{/snippet}

<div class="overflow-hidden rounded-lg border">
	<Table.Root>
		<Table.Header>
			<Table.Row class="bg-muted/40">
				<Table.Head class="w-20 max-sm:hidden">{m.purchase_category()}</Table.Head>
				<Table.Head class="whitespace-normal">{m.urssaf_nature()}</Table.Head>
				{#if figures}<Table.Head class="text-right whitespace-normal">
						{m.urssaf_declared()}
					</Table.Head>{/if}
				<Table.Head class="text-right whitespace-normal">{m.urssaf_turnover()}</Table.Head>
				{#if !filed}<Table.Head class="w-10 p-0"></Table.Head>{/if}
			</Table.Row>
		</Table.Header>
		<Table.Body>
			{#each categories as category (category.field)}
				{@const group = lines.urssaf?.find((item) => item.category === category.field)}
				{@const amount = group?.net ?? '0'}
				{@const declared = figures?.find((item) => item.field === category.field)}
				{@const open = expanded === category.field}
				{@const toggle = () => (expanded = open ? undefined : category.field)}
				<Table.Row
					class={group ? 'cursor-pointer' : ''}
					onclick={(event: MouseEvent) => {
						if (group && isRowClick(event)) toggle();
					}}
				>
					<Table.Cell class="h-11 max-sm:hidden">
						<Badge variant="secondary" class="rounded-md text-xs">{category.code}</Badge>
					</Table.Cell>
					<Table.Cell class="h-11 whitespace-normal max-sm:px-2">
						<span class="mr-1 text-xs text-muted-foreground sm:hidden">{category.code}</span>
						{#if group}
							<Button
								variant="link"
								class="inline h-auto p-0 text-left font-normal whitespace-normal text-foreground"
								aria-expanded={open}
								onclick={toggle}
							>
								{category.label()}
							</Button>
						{:else}{category.label()}{/if}
					</Table.Cell>
					{#if figures}<Table.Cell class="h-11 text-right tabular-nums max-sm:px-1">
							{declared ? money(declared.amount) : '—'}
						</Table.Cell>{/if}
					<Table.Cell class="h-11 text-right font-semibold tabular-nums max-sm:px-1">
						{lines.urssaf ? exactly(euro, amount) : '—'}
					</Table.Cell>
					{#if !filed}
						<Table.Cell class="h-11 py-1 pr-3 pl-0">
							<Button
								variant="ghost"
								size="icon-sm"
								aria-label={m.urssaf_copy({ category: category.label() })}
								onclick={() => copy(amount)}
							>
								<CopyIcon />
							</Button>
						</Table.Cell>
					{/if}
				</Table.Row>
				{#if group && open}
					<Table.Row>
						<Table.Cell
							colspan={3 + Number(!!figures) + Number(!filed)}
							class="divide-y bg-muted/25 whitespace-normal"
						>
							{@render activities(group)}
						</Table.Cell>
					</Table.Row>
				{/if}
			{/each}
		</Table.Body>
	</Table.Root>
</div>

{#if !lines.urssaf}
	{#each lines.receipts as row (row.id)}{@render source(row)}{/each}
{:else if unassigned}
	<section class="space-y-2">
		<h2 class="font-semibold">{m.urssaf_review()} · {m.urssaf_unassigned()}</h2>
		<div class="divide-y rounded-lg border">{@render activities(unassigned)}</div>
	</section>
{:else if !filed}
	<p class="text-muted-foreground">{m.urssaf_clear()}</p>
{/if}
