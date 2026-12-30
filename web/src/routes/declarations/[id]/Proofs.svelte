<script lang="ts">
	import PaperclipIcon from '@lucide/svelte/icons/paperclip';
	import EyeIcon from '@lucide/svelte/icons/eye';
	import IconButton from '#lib/components/IconButton.svelte';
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
	let {
		row,
		embedded = false,
		disabled = false,
		busy = $bindable(false),
		onattach
	}: {
		row: Declaration;
		embedded?: boolean;
		disabled?: boolean;
		busy?: boolean;
		onattach?: () => void;
	} = $props();
	let attached = $state<number>();
	const filing = $derived(attached ?? row.filing_receipt_ids[0]);
	const payment = $derived(row.payment_proof_ids[0]);
	let uploading = $state<Proof>();
	let preview = $state<Proof>();
	let error = $state('');
	let open = $state(false);
	async function upload(proof: Proof, input: HTMLInputElement) {
		const file = input.files?.[0];
		if (!file || uploading) return;
		uploading = proof;
		busy = true;
		error = '';
		try {
			const result = await ApiError.unwrap(
				api.POST('/api/declarations/{id}/proofs/{proof}', {
					params: { path: { id: row.id, proof } },
					...fileUpload(file)
				})
			);
			if (embedded) {
				attached = result.id;
				onattach?.();
			} else await refreshAll();
		} catch (e) {
			error = ApiError.message(e);
		} finally {
			input.value = '';
			uploading = undefined;
			busy = false;
		}
	}
</script>

{#snippet attachment(proof: Proof, label: string, id?: number)}
	<section aria-label={label} class="min-w-0 space-y-3">
		<Field.Field>
			<Field.Label for={proof} required={embedded && !id}>
				{label}{#if id}
					· {m.purchase_replace()}{/if}
			</Field.Label>
			<Input
				id={proof}
				type="file"
				accept=".pdf,.png,.jpg,.jpeg"
				onchange={(event: Event & { currentTarget: HTMLInputElement }) =>
					upload(proof, event.currentTarget)}
				disabled={!!uploading || disabled}
			/>
		</Field.Field>
		{#if uploading === proof}<p role="status">{m.action_pending()}</p>{/if}
		{#if id}
			<div class="flex flex-wrap items-center gap-2">
				{#await getFile(id) then file}
					<span class="mr-auto wrap-anywhere">{file.name}</span>
				{:catch e}<span role="alert">{ApiError.message(e)}</span>{/await}
				<Button
					type="button"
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

{#if embedded}
	{@render attachment('filing_receipt', m.declaration_filing_proof(), filing)}
	{#if error}<p role="alert" class="text-destructive">{error}</p>{/if}
{:else}
	{#if filing || payment}
		<IconButton label={m.declaration_documents()} onclick={() => (open = true)}>
			<EyeIcon />
		</IconButton>
	{:else}
		<Button variant="outline" onclick={() => (open = true)}>
			<PaperclipIcon />{m.declaration_join()}
		</Button>
	{/if}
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
		<Dialog.Content class="sm:max-w-2xl">
			<Dialog.Header><Dialog.Title>{m.declaration_documents()}</Dialog.Title></Dialog.Header>
			<Dialog.Body class="grid gap-5">
				{@render attachment('filing_receipt', m.declaration_filing_proof(), filing)}
				{@render attachment('payment_proof', m.declaration_payment_proof(), payment)}
				{#if error}<p role="alert" class="text-destructive">{error}</p>{/if}
			</Dialog.Body>
		</Dialog.Content>
	</Dialog.Root>
{/if}
