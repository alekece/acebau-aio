<script lang="ts">
	import { afterNavigate } from '$app/navigation';
	import { ApiError } from '#lib/api/errors.js';
	import BookEntry from '../../BookEntry.svelte';
	import PurchaseForm from '../../PurchaseForm.svelte';
	import PurchaseStatus from '../../PurchaseStatus.svelte';
	import type { PurchaseRow } from '../../purchases.js';
	import type { PageProps } from './$types';
	let { data }: PageProps = $props();
	let row = $derived(data.detail);
	afterNavigate(({ to }) => {
		if (to?.url.hash === '#proof') document.getElementById('proof')?.focus();
	});
</script>

<BookEntry book="purchases" title={row?.payment.supplier}>
	{#snippet children(back: () => void)}
		<div class="min-w-0 space-y-6 p-4 text-sm md:p-6">
			{#if row}
				<div class="flex flex-wrap items-center gap-2">
					<h1 class="text-xl font-semibold wrap-anywhere">{row.payment.supplier}</h1>
					<PurchaseStatus {row} />
				</div>
				{#key row.id}
					<PurchaseForm
						{row}
						onsaved={(saved: PurchaseRow) => {
							if (row?.id === saved.id) row = saved;
						}}
						onclose={back}
					/>{/key}
			{:else}<p role="alert">{ApiError.message(data.error)}</p>{/if}
		</div>
	{/snippet}
</BookEntry>
