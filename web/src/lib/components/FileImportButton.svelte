<script lang="ts">
	import UploadIcon from '@lucide/svelte/icons/upload';
	import { toast } from 'svelte-sonner';

	import { ApiError } from '#lib/api/errors.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { importFile, type FileRecord, type FileType } from '#lib/files.js';
	import { m } from '#lib/paraglide/messages.js';

	let {
		variant = 'default',
		accept,
		fileType,
		onimported
	}: {
		variant?: 'default' | 'outline';
		/** The file formats the file system picker offers, as a file input accepts them. */
		accept?: string;
		/** The classification supplied by the importing field; otherwise inferred by the server. */
		fileType?: FileType;
		onimported?: (file: FileRecord) => void | Promise<void>;
	} = $props();

	let input = $state<HTMLInputElement | null>(null);
	let importing = $state(false);

	async function take(event: Event) {
		const target = event.currentTarget as HTMLInputElement;
		const blob = target.files?.[0];

		target.value = '';
		if (!blob) return;

		const notify = onimported;
		importing = true;
		try {
			const stored = await importFile(blob, fileType);
			await notify?.(stored);
		} catch (error) {
			toast.error(ApiError.message(error));
		} finally {
			importing = false;
		}
	}
</script>

<!-- Opens the computer's file picker; the chosen file joins the library. -->
<Button {variant} disabled={importing} onclick={() => input?.click()}>
	<UploadIcon />{m.file_library_import()}
</Button>
<input
	bind:this={input}
	type="file"
	{accept}
	class="hidden"
	tabindex="-1"
	aria-hidden="true"
	onchange={take}
/>
