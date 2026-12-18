<script lang="ts">
	import UploadIcon from '@lucide/svelte/icons/upload';

	import { Button } from '#lib/components/ui/button/index.js';
	import { accepts, library, type FileUse, type LibraryFile } from '#lib/file-library.svelte.js';
	import { m } from '#lib/paraglide/messages.js';

	let {
		field,
		onimported
	}: {
		/** The field the file is imported for, which sets the formats offered and the file's type. */
		field?: FileUse['id'];
		onimported?: (file: LibraryFile) => void;
	} = $props();

	let input = $state<HTMLInputElement | null>(null);

	async function take(event: Event) {
		const target = event.currentTarget as HTMLInputElement;
		const blob = target.files?.[0];

		target.value = '';
		if (!blob) return;

		onimported?.(await library.add(blob, field));
	}
</script>

<!-- Opens the computer's file picker; the chosen file joins the library. -->
<Button onclick={() => input?.click()}><UploadIcon />{m.file_library_import()}</Button>
<input
	bind:this={input}
	type="file"
	accept={field && accepts[field]}
	class="sr-only"
	tabindex="-1"
	aria-label={m.file_library_import()}
	onchange={take}
/>
