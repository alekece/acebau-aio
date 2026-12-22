<script lang="ts">
	import BoxIcon from '@lucide/svelte/icons/box';
	import DownloadIcon from '@lucide/svelte/icons/download';
	import Maximize2Icon from '@lucide/svelte/icons/maximize-2';

	import { resolve } from '$app/paths';
	import IconButton from '#lib/components/IconButton.svelte';
	import ModelViewer from '#lib/components/ModelViewer.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { fileContent, formatDate, formatFileSize, type FileDetail } from '#lib/files.js';
	import { modelFormat } from '#lib/model-format.js';
	import { m } from '#lib/paraglide/messages.js';

	let {
		file,
		library = false,
		onpreview
	}: {
		file: FileDetail;
		/** On the file's own page the information beside the card already gives its size and date. */
		library?: boolean;
		onpreview: () => void;
	} = $props();

	const download = $derived(fileContent(file.id));
	const format = $derived(modelFormat(file.extension));
</script>

<div class="flex min-w-0 flex-1 flex-col">
	<Button
		variant="ghost"
		class="relative min-h-52 flex-1 overflow-hidden rounded-b-none bg-muted/40 p-0 focus-visible:ring-inset"
		aria-label={file.missing_content ? m.file_library_missing() : m.piece_preview()}
		disabled={file.missing_content}
		onclick={onpreview}
	>
		{#if file.missing_content}
			{m.file_library_missing()}
		{:else if format}
			{#key download}
				<ModelViewer
					thumbnail
					url={download}
					{format}
					label={file.name}
					class="pointer-events-none absolute inset-0 rounded-none bg-transparent"
				/>
			{/key}
		{:else}
			<BoxIcon class="size-12 text-muted-foreground" />
		{/if}
	</Button>
	<div class="flex items-center gap-1 border-t py-2 pr-2 pl-4">
		<div class="mr-2 min-w-0 flex-1">
			{#if !library}
				<a
					class="block truncate text-sm font-medium underline-offset-4 hover:underline"
					title={file.name}
					href={resolve('/files/[id]', { id: String(file.id) })}
				>
					{file.name}
				</a>
				<p class="truncate text-xs text-muted-foreground">
					{m.piece_file_details({
						size: formatFileSize(file.size),
						date: formatDate(file.added_at)
					})}
				</p>
			{:else}
				<span class="block truncate text-sm font-medium" title={file.name}>{file.name}</span>
			{/if}
		</div>
		{#if !file.missing_content}
			<IconButton label={m.model_expand()} onclick={onpreview}><Maximize2Icon /></IconButton>
			<IconButton label={m.download()} href={download} download="">
				<DownloadIcon />
			</IconButton>
		{/if}
	</div>
</div>
