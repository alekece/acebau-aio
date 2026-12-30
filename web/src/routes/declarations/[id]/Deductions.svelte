<script lang="ts">
	import XIcon from '@lucide/svelte/icons/x';
	import { goto, pushState, refreshAll } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import IconButton from '#lib/components/IconButton.svelte';
	import RowLink from '#lib/components/RowLink.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { isRowClick } from '#lib/row-click.js';
	import { bookDate, money } from '../../accounting/book.js';
	import type { Detail } from './urssaf.js';
	import type { Ca3 } from './ca3.js';
	import Source from './Source.svelte';

	let { ca3, detail }: { ca3: Ca3; detail: Detail } = $props();
	const row = $derived(ca3.declaration);
	const draft = $derived(row.status === 'preparing');
	const calculation = $derived(ca3.filed ?? ca3.current);
	const proposed = $derived(
		new Map(
			calculation.fields.flatMap((box) =>
				box.source === 'purchases'
					? box.activities.flatMap((activity) =>
							activity.lines.map((line) => [line.purchase_id, line] as const)
						)
					: []
			)
		)
	);
	const excluded = $derived(row.excluded_purchases);
	const purchases = $derived(
		(detail.filed ?? detail.current).purchases
			.filter(({ id }) => proposed.has(id) || excluded.includes(id))
			.toSorted((a, b) => b.payment.payment_date.localeCompare(a.payment.payment_date))
	);
	let checked = $state<number[]>([]);
	const subtract = $derived(checked.filter((id) => proposed.has(id)));
	const restore = $derived(checked.filter((id) => excluded.includes(id)));
	let saving = $state(false);
	let error = $state('');

	async function update(body: components['schemas']['Ca3Selection']) {
		if (saving) return;
		saving = true;
		error = '';
		try {
			await ApiError.unwrap(
				api.PATCH('/api/declarations/{id}/purchases', {
					params: { path: { id: row.id } },
					body
				})
			);
			checked = [];
			await refreshAll();
		} catch (reason) {
			error = ApiError.message(reason);
		} finally {
			saving = false;
		}
	}
</script>

{#if purchases.length}
	<section class="space-y-4">
		<h2 class="font-semibold">{draft ? m.ca3_deduct() : m.ca3_deducted()}</h2>
		<div class="overflow-hidden rounded-lg border">
			<Table.Root>
				<Table.Header>
					<Table.Row>
						{#if draft}<Table.Head class="w-10">
								<Checkbox
									aria-label={m.purchase_all()}
									checked={checked.length === purchases.length}
									indeterminate={!!checked.length && checked.length < purchases.length}
									disabled={saving}
									onCheckedChange={(yes) => (checked = yes ? purchases.map(({ id }) => id) : [])}
								/>
							</Table.Head>{/if}
						<Table.Head>{m.purchase_payment()}</Table.Head>
						<Table.Head>{m.purchase_supplier()}</Table.Head>
						<Table.Head class="max-md:hidden">{m.purchase_category()}</Table.Head>
						<Table.Head>{m.purchase_status()}</Table.Head>
						<Table.Head class="text-right">{m.purchase_retained_vat()}</Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each purchases as { id, payment } (id)}
						{const href = $derived(resolve('/accounting/purchases/[id]', { id: String(id) }))}
						{const omitted = $derived(excluded.includes(id))}
						{const sourceId = $derived('deduction-' + id)}
						<Table.Row
							class="cursor-pointer"
							onclick={(event: MouseEvent) => {
								if (!isRowClick(event)) return;
								if (draft) void goto(href);
								else void pushState('', { ca3Source: sourceId });
							}}
						>
							{#if draft}<Table.Cell>
									<Checkbox
										aria-label={m.purchase_select({ reference: payment.supplier })}
										checked={checked.includes(id)}
										disabled={saving}
										onCheckedChange={(yes) =>
											(checked = yes ? [...checked, id] : checked.filter((value) => value !== id))}
									/>
								</Table.Cell>{/if}
							<Table.Cell>{bookDate(payment.payment_date)}</Table.Cell>
							<Table.Cell>
								{#if draft}
									<RowLink {href}>{payment.supplier}</RowLink>
								{:else}
									<Source
										id={sourceId}
										source={proposed.get(id) ?? { purchase_id: id }}
										{calculation}
										lines={detail.filed}
										label={payment.supplier}
									/>
								{/if}
							</Table.Cell>
							<Table.Cell class="max-md:hidden">{payment.category ?? '—'}</Table.Cell>
							<Table.Cell>
								<Badge variant={omitted ? 'muted' : 'info'} class="rounded-md text-xs">
									{omitted
										? m.purchase_excluded()
										: !draft
											? m.declaration_filed()
											: payment.original_month && payment.original_month < row.period
												? m.ca3_earlier()
												: m.purchase_retained()}
								</Badge>
							</Table.Cell>
							<Table.Cell
								class={[
									'text-right font-semibold tabular-nums',
									omitted && 'text-muted-foreground line-through'
								]}
							>
								{money(payment.retained_vat)}
							</Table.Cell>
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		</div>
		{#if draft && checked.length}
			<div class="flex justify-center pb-20">
				<div
					class="fixed bottom-5 z-10 flex max-w-[calc(100vw-1rem)] flex-wrap items-center justify-center gap-3 rounded-xl border bg-background px-4 py-3 shadow-lg"
				>
					<IconButton label={m.purchase_close()} disabled={saving} onclick={() => (checked = [])}>
						<XIcon />
					</IconButton>
					<strong aria-live="polite">
						{checked.length === 1
							? m.purchase_selected_one({ count: checked.length })
							: m.purchase_selected_other({ count: checked.length })}
					</strong>
					{#if subtract.length}<Button
							variant="outline"
							disabled={saving}
							onclick={() => update({ exclude: subtract })}
						>
							{m.ca3_exclude()}
						</Button>{/if}
					{#if restore.length}<Button
							variant="outline"
							disabled={saving}
							onclick={() => update({ restore })}
						>
							{m.ca3_restore()}
						</Button>{/if}
					{#if error}<p role="alert" class="text-destructive">{error}</p>{/if}
				</div>
			</div>
		{/if}
	</section>
{/if}
