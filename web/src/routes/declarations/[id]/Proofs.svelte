<script lang="ts">
	import PaperclipIcon from '@lucide/svelte/icons/paperclip';
	import { refreshAll } from '$app/navigation';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import type { components } from '#lib/api/schema.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { fileUpload, fileContent, getFile } from '#lib/files.js';
	import { m } from '#lib/paraglide/messages.js';
	import Original from '../../accounting/Original.svelte';
	import type { Declaration } from '../declarations.js';

	type Proof = components['schemas']['Proof'];
	let { row }: { row: Declaration } = $props();
	const filing = $derived(row.filing_receipt_ids[0]);
	const payment = $derived(row.payment_proof_ids[0]);
	let uploading = $state<Proof>();
	let preview = $state<Proof>();
	let error = $state('');
	let open = $state(false);
	async function upload(proof: Proof, input: HTMLInputElement) {
		const file = input.files?.[0];
		if (!file || uploading) return;
		uploading = proof;
		error = '';
		try {
			await ApiError.unwrap(
				api.POST('/api/declarations/{id}/proofs/{proof}', {
					params: { path: { id: row.id, proof } },
					...fileUpload(file)
				})
			);
			await refreshAll();
		} catch (e) {
			error = ApiError.message(e);
		} finally {
			input.value = '';
			uploading = undefined;
		}
	}
</script>

{#snippet attachment(proof: Proof, label: string, id?: number)}
	<section aria-label={label} class="min-w-0 space-y-3">
		<Field.Field>
			<Field.Label for={proof}>
				{label} · {id ? m.purchase_replace() : m.purchase_attach()}
			</Field.Label>
			<Input
				id={proof}
				type="file"
				accept=".pdf,.png,.jpg,.jpeg"
				onchange={(event: Event & { currentTarget: HTMLInputElement }) =>
					upload(proof, event.currentTarget)}
				disabled={!!uploading}
			/>
		</Field.Field>
		{#if uploading === proof}<p role="status">{m.action_pending()}</p>{/if}
		{#if id}
			<div class="flex flex-wrap items-center gap-2">
				{#await getFile(id) then file}
					<span class="mr-auto wrap-anywhere">{file.name}</span>
				{:catch e}<span role="alert">{ApiError.message(e)}</span>{/await}
				<Button
					variant="outline"
					size="sm"
					aria-expanded={preview === proof}
					onclick={() => (preview = preview === proof ? undefined : proof)}
				>
					{m.file_library_preview()}
				</Button>
				<Button variant="outline" size="sm" href={fileContent(id)} download="">
					{m.download()}
				</Button>
			</div>
			{#if preview === proof}{#key id}<Original {id} title={label} />{/key}{/if}
		{/if}
	</section>
{/snippet}

<Dialog.Root
	{open}
	onOpenChange={(value: boolean) => {
		if (!uploading) {
			open = value;
			preview = undefined;
			error = '';
		}
	}}
>
	<Dialog.Trigger>
		{#snippet child({ props })}<Button {...props} variant="outline">
				<PaperclipIcon />{filing || payment ? m.declaration_documents() : m.declaration_attach()}
			</Button>{/snippet}
	</Dialog.Trigger>
	<Dialog.Content class="sm:max-w-2xl">
		<Dialog.Title>{m.declaration_documents()}</Dialog.Title>
		{@render attachment('filing_receipt', m.declaration_filing_proof(), filing)}
		{@render attachment('payment_proof', m.declaration_payment_proof(), payment)}
		{#if error}<p role="alert" class="text-destructive">{error}</p>{/if}
	</Dialog.Content>
</Dialog.Root>
