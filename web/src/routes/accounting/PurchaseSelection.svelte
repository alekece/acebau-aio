<script lang="ts">
	import DownloadIcon from '@lucide/svelte/icons/download';
	import XIcon from '@lucide/svelte/icons/x';
	import { onDestroy } from 'svelte';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { operations } from '#lib/api/schema.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { PurchaseRow } from './purchases.js';
	let {
		rows,
		query,
		all,
		onclear,
		onselect
	}: {
		rows: PurchaseRow[];
		query: operations['export_evidence']['parameters']['query'];
		all: boolean;
		onclear: () => void;
		onselect: () => void;
	} = $props();
	const count = $derived(rows.length);
	const missing = $derived(rows.filter((row) => !row.evidence_ids.length).length);
	let downloading = $state(false);
	let error = $state('');
	const controller = new AbortController();
	onDestroy(() => controller.abort());
	async function download() {
		if (downloading) return;
		downloading = true;
		error = '';
		const options = { params: { query }, parseAs: 'blob', signal: controller.signal } as const;
		try {
			const blob = await ApiError.unwrap(
				all
					? api.GET('/api/purchases/evidence', options)
					: api.POST('/api/purchases/evidence', {
							...options,
							body: { purchase_ids: rows.map((row) => row.id) }
						})
			);
			const link = document.createElement('a');
			link.href = URL.createObjectURL(blob);
			link.download = m.purchase_filename();
			link.click();
			setTimeout(() => URL.revokeObjectURL(link.href), 30000);
		} catch (e) {
			error = ApiError.message(e);
		} finally {
			downloading = false;
		}
	}
</script>

<div class="flex justify-center pb-28 md:pb-20">
	<div
		class="fixed bottom-5 z-10 flex w-[calc(100vw-1rem)] flex-wrap items-center justify-center gap-1 rounded-xl border bg-background p-2 text-sm shadow-lg md:w-auto md:max-w-xl md:gap-3 md:px-4 md:py-3"
	>
		<Button
			size="icon-sm"
			variant="ghost"
			aria-label={m.purchase_close()}
			title={m.purchase_close()}
			onclick={onclear}
		>
			<XIcon />
		</Button>
		<div class="md:mr-16" aria-live="polite">
			<p class="font-semibold">
				{count === 1 ? m.purchase_selected_one({ count }) : m.purchase_selected_other({ count })}
			</p>
			{#if missing}<p class="text-xs text-muted-foreground">
					{missing === 1
						? m.purchase_missing_one({ count: missing })
						: m.purchase_missing_other({ count: missing })}
				</p>{/if}
		</div>
		<Button variant="ghost" onclick={all ? onclear : onselect}>
			{all ? m.purchase_clear() : m.purchase_all()}
		</Button>
		<Button variant="outline" disabled={downloading} onclick={download}>
			<DownloadIcon />{downloading ? m.action_pending() : m.purchase_zip()}
		</Button>
		{#if error}<p role="alert" class="w-full text-destructive">{error}</p>{/if}
	</div>
</div>
