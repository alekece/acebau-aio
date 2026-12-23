<script lang="ts">
	import { untrack } from 'svelte';
	import EyeIcon from '@lucide/svelte/icons/eye';
	import FileIcon from '@lucide/svelte/icons/file-text';
	import DownloadIcon from '@lucide/svelte/icons/download';
	import ReplaceIcon from '@lucide/svelte/icons/replace';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { fileContent, fileUpload, getFile } from '#lib/files.js';
	import { m } from '#lib/paraglide/messages.js';
	import Original from './Original.svelte';
	import {
		amounts,
		fields,
		information,
		review,
		valueOfPurchase,
		type Purchase,
		type PurchaseRow
	} from './purchases.js';
	let {
		row,
		uploading = $bindable(false),
		saving
	}: {
		row: PurchaseRow;
		uploading: boolean;
		saving: boolean;
	} = $props();
	let versions = $derived(row.evidence_ids);
	const evidence = $derived(versions[0]);
	let fileInput = $state<HTMLInputElement | null>(null);
	let preview = $state(false);
	const file = $derived(evidence ? getFile(evidence) : undefined);
	const path = $derived({ purchase_id: row.id });
	function loadHistory() {
		return ApiError.unwrap(api.GET('/api/purchases/{purchase_id}/history', { params: { path } }));
	}
	let history = $state(untrack(loadHistory));

	let error = $state('');
	async function upload(event: Event & { currentTarget: HTMLInputElement }) {
		const input = event.currentTarget;
		const file = input.files?.[0];
		if (!file || uploading) return;
		uploading = true;
		error = '';
		try {
			const proof = await ApiError.unwrap(
				api.POST('/api/purchases/{purchase_id}/evidence', { params: { path }, ...fileUpload(file) })
			);
			versions = [proof.id, ...versions];
			history = loadHistory();
		} catch (e) {
			error = ApiError.message(e);
		} finally {
			input.value = '';
			uploading = false;
		}
	}
</script>

{#snippet values(purchase: Purchase, keys: readonly (keyof Purchase)[])}
	<dl class="grid grid-cols-2 gap-x-4 gap-y-1.5 tabular-nums sm:grid-cols-[auto_1fr]">
		{#each keys as key (key)}
			{#if purchase[key] || key === 'activity'}
				<dt class="wrap-anywhere text-muted-foreground">{fields[key]()}</dt>
				<dd class="text-right font-medium wrap-anywhere">{valueOfPurchase(purchase, key)}</dd>
			{/if}
		{/each}
	</dl>
{/snippet}
<h2 class="font-semibold">{m.purchase_evidence()}</h2>
<div class="min-w-0 space-y-3 rounded-lg border p-4">
	<Field.Field class={evidence ? 'hidden' : ''}>
		<Field.Label for="proof">
			{evidence ? m.purchase_replace() : m.purchase_attach()}
		</Field.Label>
		<Input
			type="file"
			bind:ref={fileInput}
			id="proof"
			accept=".pdf,.png,.jpeg,.jpg"
			onchange={upload}
			disabled={uploading || saving}
		/>
		<Field.Description>{m.purchase_formats()}</Field.Description>
	</Field.Field>
	{#if uploading}<p role="status">{m.action_pending()}</p>{/if}
	{#if error}<p role="alert" class="text-destructive">{error}</p>{/if}
	{#if evidence}
		<div class="flex items-center gap-1">
			<FileIcon class="size-4 shrink-0" />
			<span class="mr-auto truncate font-medium">
				{#await file}
					{m.action_pending()}
				{:then proof}
					{proof?.name}
				{:catch e}
					<span role="alert">{ApiError.message(e)}</span>
				{/await}
			</span>
			<Button
				variant="ghost"
				size="icon-sm"
				aria-label={m.file_library_preview()}
				title={m.file_library_preview()}
				aria-expanded={preview}
				onclick={() => (preview = !preview)}
			>
				<EyeIcon />
			</Button>
			<Button
				variant="ghost"
				size="icon-sm"
				aria-label={m.download()}
				title={m.download()}
				href={fileContent(evidence)}
				download=""
			>
				<DownloadIcon />
			</Button>
			<Button
				variant="ghost"
				size="icon-sm"
				aria-label={m.purchase_replace()}
				title={m.purchase_replace()}
				disabled={saving || uploading}
				onclick={() => fileInput?.click()}
			>
				<ReplaceIcon />
			</Button>
		</div>
		{#if preview}{#key evidence}<Original id={evidence} title={row.payment.reference} />{/key}{/if}
		{#if versions.length > 1}
			<details>
				<summary class="cursor-pointer">{m.purchase_previous()}</summary>
				{#each versions.slice(1) as id, i (id)}
					<Button variant="link" href={fileContent(id)} download="">
						{m.purchase_version({ number: versions.length - i - 1 })}
					</Button>
				{/each}
			</details>
		{/if}
	{/if}
	{#await history}
		<p>{m.action_pending()}</p>
	{:then entries}
		{#if entries.length > 1}
			<h3 class="font-semibold">{m.receipt_history()}</h3>
			{#each entries as entry, i (i)}
				<details class="space-y-2 border-t pt-2">
					<summary class="cursor-pointer wrap-anywhere">
						{entry.recorded_on} · {entry.reason ?? m.receipt_original()}
					</summary>
					{@render values(entry.purchase, [...information, ...amounts, ...review])}
					{#if entry.evidence_id}
						<Button variant="link" href={fileContent(entry.evidence_id)} download="">
							{m.purchase_evidence()}
						</Button>
					{:else}<p>{m.purchase_missing()}</p>{/if}
				</details>
			{/each}
		{/if}
	{:catch e}<p role="alert">{ApiError.message(e)}</p>{/await}
</div>
