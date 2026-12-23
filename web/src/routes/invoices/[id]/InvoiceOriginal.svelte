<script lang="ts">
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { fileContent, fileUpload } from '#lib/files.js';
	import { m } from '#lib/paraglide/messages.js';
	import Original from '../../accounting/Original.svelte';
	import type { Invoice } from '../invoices.js';

	let { invoice }: { invoice: Invoice } = $props();
	let originals = $derived(invoice.original_ids);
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
			originals = [result.id, ...originals];
		} catch (e) {
			error = ApiError.message(e);
		} finally {
			input.value = '';
			uploading = false;
		}
	}
</script>

<div class="min-w-0 space-y-3 lg:sticky lg:top-16">
	{#if originals[0]}
		{#key originals[0]}<Original
				id={originals[0]}
				title={invoice.issued.reference}
				controls
			/>{/key}
	{/if}
	<div class="space-y-3 print:hidden">
		<Field.Field class="gap-1.5">
			<Field.Label for="original">
				{originals[0] ? m.invoice_replace() : m.invoice_attach()}
			</Field.Label>
			<Input
				id="original"
				type="file"
				accept=".pdf,.png,.jpeg,.jpg"
				onchange={upload}
				disabled={uploading}
			/>
			<Field.Description>{m.purchase_formats()}</Field.Description>
		</Field.Field>
		{#if uploading}<p role="status">{m.action_pending()}</p>{/if}
		{#if error}<p role="alert" class="text-destructive">{error}</p>{/if}
		{#if originals.length > 1}
			<details>
				<summary class="cursor-pointer">{m.invoice_previous()}</summary>
				{#each originals.slice(1) as id, i (id)}
					<Button variant="link" href={fileContent(id)} download="">
						{m.purchase_version({ number: originals.length - i - 1 })}
					</Button>
				{/each}
			</details>
		{/if}
	</div>
</div>
