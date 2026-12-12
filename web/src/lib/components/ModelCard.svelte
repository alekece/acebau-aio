<script lang="ts">
	import BoxIcon from '@lucide/svelte/icons/box';
	import DownloadIcon from '@lucide/svelte/icons/download';
	import FileUpIcon from '@lucide/svelte/icons/file-up';

	import IconButton from '#lib/components/IconButton.svelte';
	import { m } from '#lib/paraglide/messages.js';

	let {
		file,
		size,
		added,
		thumbnail,
		download,
		onpreview,
		onreplace
	}: {
		file: string;
		size: string;
		added: string;
		/** The picture the slicer saved in the 3MF file, when it has one. */
		thumbnail?: string;
		/** Where the file downloads from. */
		download?: string;
		/** Shows the model in 3D; a click on the picture does it. */
		onpreview: () => void;
		/** Takes another file in its place; without it, the model can only be seen and downloaded. */
		onreplace?: () => void;
	} = $props();
</script>

<!-- The model's picture fills the card; its file and actions run along the bottom. -->
<div class="flex flex-1 flex-col">
	<button
		type="button"
		class="grid min-h-72 flex-1 place-items-center rounded-t-lg bg-muted/50 outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring/50 focus-visible:ring-inset"
		aria-label={m.piece_preview()}
		onclick={onpreview}
	>
		{#if thumbnail}
			<img src={thumbnail} alt="" class="max-h-64 object-contain" />
		{:else}
			<BoxIcon class="size-10 text-muted-foreground" />
		{/if}
	</button>
	<div class="flex items-center gap-3 border-t p-3">
		<span class="flex min-w-0 flex-1 flex-col">
			<span class="truncate text-sm font-medium">{file}</span>
			<span class="text-xs text-muted-foreground">
				{m.piece_file_details({ size, date: added })}
			</span>
		</span>
		<IconButton label={m.download()} href={download} download={download ? '' : undefined}>
			<DownloadIcon />
		</IconButton>
		{#if onreplace}
			<IconButton label={m.replace()} onclick={onreplace}><FileUpIcon /></IconButton>
		{/if}
	</div>
</div>
