<script lang="ts">
	import UploadIcon from '@lucide/svelte/icons/upload';
	import { onDestroy } from 'svelte';
	import { toast } from 'svelte-sonner';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { encodeOriginal, PDF_PREVIEW_LIMIT } from '#lib/files.js';
	import { m } from '#lib/paraglide/messages.js';
	import InvoiceForm from './InvoiceForm.svelte';
	import { type Invoice, type InvoiceReview } from './invoices.js';

	let {
		invoices,
		onimport,
		onclose
	}: {
		invoices: Invoice[];
		onimport: (invoice: Invoice) => void;
		onclose: () => void;
	} = $props();

	let files = $state.raw<File[]>([]);
	let index = $state(0);
	let manual = $state(false);
	let saving = $state(false);
	let error = $state('');
	let feedback = $state('');
	let review = $state.raw<InvoiceReview>();
	const controller = new AbortController();
	onDestroy(() => controller.abort());

	function select(selected?: FileList | null) {
		if (!selected?.length) return;
		files = Array.from(selected);
		void read();
	}
	async function read() {
		review = undefined;
		error = '';
		const current = files[index];
		if (!current) return onclose();
		try {
			// Limit browser allocations to the API's default upload size. Only previews have a 16 MiB ceiling.
			if (current.size > 256 * 1024 * 1024) throw new ApiError('file_too_large');
			if (current.size > PDF_PREVIEW_LIMIT) {
				review = { file: current, preview: { status: 'manual_entry' } };
				return;
			}
			const file = await encodeOriginal(current);
			const preview = await ApiError.unwrap(
				api.POST('/api/invoices/preview', { body: file, signal: controller.signal })
			);
			review = { file, preview };
		} catch (reason) {
			error = reason instanceof ApiError ? ApiError.message(reason) : m.invoice_unreadable();
		}
	}

	function next() {
		index++;
		void read();
	}

	function imported(invoice: Invoice) {
		onimport(invoice);
		feedback = m.invoice_imported({ reference: invoice.issued.reference });
		if (index + 1 === files.length) toast.success(feedback);
		next();
	}
</script>

<Dialog.Root
	open
	onOpenChange={(open) => {
		if (!open && !saving) onclose();
	}}
>
	<Dialog.Content
		class={manual || review ? 'sm:max-w-2xl' : ''}
		showCloseButton={!saving}
		escapeKeydownBehavior={saving ? 'ignore' : 'close'}
		interactOutsideBehavior={saving ? 'ignore' : 'close'}
	>
		<Dialog.Header class="min-w-0 pr-6">
			<Dialog.Title>
				{manual ? m.invoice_add() : files.length ? m.invoice_review() : m.invoice_import()}
			</Dialog.Title>
			{#if files.length}
				<Dialog.Description class="line-clamp-2 wrap-anywhere">
					{index + 1} / {files.length} · {files[index]?.name}
				</Dialog.Description>
			{/if}
			{#if feedback}
				<p role="status" class="truncate text-sm text-muted-foreground">{feedback}</p>
			{/if}
		</Dialog.Header>
		{#if manual || review}
			{#key index}
				<InvoiceForm
					{invoices}
					{review}
					{onclose}
					onimport={imported}
					bind:saving
					onskip={index + 1 < files.length ? next : undefined}
				/>
			{/key}
		{:else if files.length}
			{#if error}
				<p role="alert" class="text-destructive">{error}</p>
			{:else}
				<p role="status">{m.action_pending()}</p>
			{/if}
			<Dialog.Footer>
				<Button variant="outline" onclick={onclose}>{m.cancel()}</Button>
				{#if error && index + 1 < files.length}
					<Button onclick={next}>{m.invoice_skip()}</Button>
				{/if}
			</Dialog.Footer>
		{:else}
			<div
				class="relative flex flex-col items-center gap-2 rounded-lg border border-dashed p-6 text-center focus-within:ring-2 focus-within:ring-ring hover:bg-muted/50"
			>
				<UploadIcon />
				<strong>{m.invoice_browse()}</strong>
				<span class="text-muted-foreground">PDF · JPEG · PNG</span>
				<Input
					type="file"
					class="absolute inset-0 h-full cursor-pointer opacity-0"
					multiple
					accept=".pdf,.jpg,.jpeg,.png"
					aria-label={m.invoice_browse()}
					onchange={(event: Event & { currentTarget: HTMLInputElement }) =>
						select(event.currentTarget.files)}
					ondragover={(event: DragEvent) => event.preventDefault()}
					ondrop={(event: DragEvent) => {
						event.preventDefault();
						select(event.dataTransfer?.files);
					}}
				/>
			</div>
			<Dialog.Footer>
				<Button variant="outline" onclick={() => (manual = true)}>{m.invoice_add()}</Button>
			</Dialog.Footer>
		{/if}
	</Dialog.Content>
</Dialog.Root>
