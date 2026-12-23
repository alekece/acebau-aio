<script lang="ts">
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { fileContent, fileUpload } from '#lib/files.js';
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
		onclose,
		onedit,
		onupload
	}: {
		row: PurchaseRow;
		onclose: () => void;
		onedit: () => void;
		onupload: (row: PurchaseRow) => void;
	} = $props();
	const evidence = $derived(row.evidence_ids[0]);
	const path = $derived({ purchase_id: row.id });
	const history = $derived(
		ApiError.unwrap(api.GET('/api/purchases/{purchase_id}/history', { params: { path } }))
	);
	let uploading = $state(false);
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
			onupload({ ...row, evidence_ids: [proof.id, ...row.evidence_ids] });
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
<Dialog.Root
	open
	onOpenChange={(open) => {
		if (!open && !uploading) onclose();
	}}
>
	<Dialog.Content class="sm:max-w-5xl">
		<Dialog.Header>
			<Dialog.Title class="pr-8 wrap-anywhere">
				{row.payment.supplier} · {row.payment.reference}
			</Dialog.Title>
		</Dialog.Header>
		<div class="grid min-w-0 gap-6 md:grid-cols-2">
			<div class="min-w-0 space-y-4 md:max-h-[65vh] md:overflow-y-auto md:pr-3">
				{@render values(row.payment, information)}
				<div class="border-t pt-4">{@render values(row.payment, amounts)}</div>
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
			<div class="min-w-0 space-y-4 md:max-h-[65vh] md:overflow-y-auto md:pr-3">
				{@render values(row.payment, review)}
				<Field.Field class="border-t pt-4">
					<Field.Label for="proof">
						{evidence ? m.purchase_replace() : m.purchase_attach()}
					</Field.Label>
					<Input
						type="file"
						id="proof"
						accept=".pdf,.png,.jpeg,.jpg"
						onchange={upload}
						disabled={uploading}
					/>
					<Field.Description>{m.purchase_formats()}</Field.Description>
				</Field.Field>
				{#if uploading}<p role="status">{m.action_pending()}</p>{/if}
				{#if error}<p role="alert" class="text-destructive">{error}</p>{/if}
				{#if evidence}
					<Button variant="outline" href={fileContent(evidence)} download="">{m.download()}</Button>
					{#if row.evidence_ids.length > 1}
						<details>
							<summary class="cursor-pointer">{m.purchase_previous()}</summary>
							{#each row.evidence_ids.slice(1) as id, i (id)}
								<Button variant="link" href={fileContent(id)} download="">
									{m.purchase_version({ number: row.evidence_ids.length - i - 1 })}
								</Button>
							{/each}
						</details>
					{/if}
					{#key evidence}<Original id={evidence} title={row.payment.reference} />{/key}
				{/if}
			</div>
		</div>
		<Dialog.Footer>
			<Button disabled={uploading} onclick={onedit}>{m.purchase_correct()}</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
