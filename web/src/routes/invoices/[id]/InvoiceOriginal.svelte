<script lang="ts">
	import DownloadIcon from '@lucide/svelte/icons/download';
	import EyeIcon from '@lucide/svelte/icons/eye';
	import FileIcon from '@lucide/svelte/icons/file-text';
	import ReplaceIcon from '@lucide/svelte/icons/replace';
	import PaperclipIcon from '@lucide/svelte/icons/paperclip';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import IconButton from '#lib/components/IconButton.svelte';
	import Section from '#lib/components/Section.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { fileContent, fileUpload, getFile } from '#lib/files.js';
	import { m } from '#lib/paraglide/messages.js';
	import InvoicePreview from '../InvoicePreview.svelte';
	import type { Invoice } from '../invoices.js';

	let { invoice, onsaved }: { invoice: Invoice; onsaved: (id: number) => void } = $props();
	const original = $derived(invoice.original_ids[0]);
	const file = $derived(original ? getFile(original) : undefined);
	let input = $state<HTMLInputElement | null>(null);
	let preview = $state(false);
	let uploading = $state(false);
	let error = $state('');
	async function upload(event: Event & { currentTarget: HTMLInputElement }) {
		const input = event.currentTarget;
		const file = input.files?.[0];
		if (!file || uploading) return;
		uploading = true;
		error = '';
		try {
			const result = await ApiError.unwrap(
				api.POST('/api/invoices/{invoice_id}/originals', {
					params: { path: { invoice_id: invoice.id } },
					...fileUpload(file)
				})
			);
			onsaved(result.id);
		} catch (e) {
			error = ApiError.message(e);
		} finally {
			uploading = false;
		}
	}
</script>

<Section title={m.invoice_original()}>
	<div class="flex min-w-0 items-center gap-1 p-3">
		{#if !uploading}
			<Input
				type="file"
				class="hidden"
				bind:ref={input}
				accept=".pdf,.jpg,.jpeg,.png"
				aria-label={original ? m.invoice_replace() : m.invoice_attach()}
				onchange={upload}
				disabled={uploading}
			/>
		{/if}
		{#if original}
			<FileIcon class="mx-1 size-4 shrink-0 text-muted-foreground" />
			<div class="mr-auto min-w-0 truncate font-medium">
				{#await file}<span>{m.action_pending()}</span>
				{:then value}{value?.name}
				{:catch reason}<span role="alert">{ApiError.message(reason)}</span>{/await}
			</div>
			<IconButton
				label={m.invoice_view({ reference: invoice.issued.reference })}
				onclick={() => (preview = true)}
			>
				<EyeIcon />
			</IconButton>
			<IconButton label={m.download()} href={fileContent(original)} download="">
				<DownloadIcon />
			</IconButton>
			<IconButton label={m.invoice_replace()} onclick={() => input?.click()} disabled={uploading}>
				<ReplaceIcon />
			</IconButton>
		{:else}
			<Button variant="outline" onclick={() => input?.click()} disabled={uploading}>
				<PaperclipIcon />{m.invoice_attach()}
			</Button>
		{/if}
	</div>
	{#if error}<p role="alert" class="px-3 pb-3 text-destructive">{error}</p>{/if}
</Section>
{#if preview}<InvoicePreview {invoice} onclose={() => (preview = false)} />{/if}
