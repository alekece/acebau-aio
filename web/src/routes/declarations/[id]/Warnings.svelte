<script lang="ts">
	import { parseDate } from '@internationalized/date';
	import { onDestroy } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { ApiError } from '#lib/api/errors.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { periodLabel, prepareReturn } from '../declarations.js';
	import { warnings, type Ca3 } from './ca3.js';

	let { ca3 }: { ca3: Ca3 } = $props();
	const previous = $derived(parseDate(ca3.declaration.period).subtract({ months: 1 }).toString());
	const saleCount = $derived(ca3.sales_review.length);
	const purchaseCount = $derived(ca3.purchases_review.length);
	const link = 'h-auto p-0 text-xs whitespace-normal underline';
	const controller = new AbortController();
	onDestroy(() => controller.abort());
	let busy = $state(false);
	let error = $state('');

	async function openPrevious() {
		if (busy) return;
		busy = true;
		error = '';
		const signal = controller.signal;
		try {
			const row = await prepareReturn(previous, 'tva', signal);
			if (signal.aborted) return;
			if (row) await goto(resolve('/declarations/[id]', { id: String(row.id) }));
			else error = m.declaration_none_for_month();
		} catch (reason) {
			if (!signal.aborted) error = ApiError.message(reason);
		} finally {
			busy = false;
		}
	}
</script>

{#if ca3.current.warnings.length}
	<div class="flex flex-wrap gap-x-4 gap-y-1">
		{#each ca3.current.warnings as warning (warning)}
			{#if warning === 'missing_previous_return'}
				<Button variant="link" class={link} disabled={busy} onclick={openPrevious}>
					{m.ca3_review_previous({ period: periodLabel(previous) })}
				</Button>
			{:else if warning === 'uncertain_allocation' && ca3.current.previous}
				<Button
					variant="link"
					class={link}
					href={resolve('/declarations/[id]', { id: String(ca3.current.previous.id) })}
				>
					{warnings[warning]()}
				</Button>
			{:else if warning === 'unconfirmed_liability'}
				<Button variant="link" class={link} href={resolve('/settings?tab=business')}>
					{warnings[warning]()}
				</Button>
			{:else if warning === 'unresolved_sales' || warning === 'unresolved_purchases'}
				<Button
					variant="link"
					class={link}
					href={resolve('/declarations/[id]', { id: String(ca3.declaration.id) }) + '#review'}
				>
					{warning === 'unresolved_sales'
						? (saleCount === 1 ? m.ca3_review_sale_one : m.ca3_review_sale_other)({
								count: saleCount
							})
						: (purchaseCount === 1 ? m.ca3_review_purchase_one : m.ca3_review_purchase_other)({
								count: purchaseCount
							})}
				</Button>
			{:else}
				<span class="text-sm text-warning">{warnings[warning]()}</span>
			{/if}
		{/each}
		{#if error}<p role="alert">{error}</p>{/if}
	</div>
{/if}
