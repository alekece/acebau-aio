<script lang="ts">
	import DownloadIcon from '@lucide/svelte/icons/download';
	import FileBoxIcon from '@lucide/svelte/icons/file-box';
	import FileUpIcon from '@lucide/svelte/icons/file-up';

	import { Button } from '#lib/components/ui/button/index.js';
	import { m } from '#lib/paraglide/messages.js';

	let {
		file,
		size,
		added,
		onpreview,
		onreplace
	}: {
		file: string;
		size: string;
		added: string;
		/** Shows the model in 3D; a click on the card does it. */
		onpreview: () => void;
		/** Takes another file in its place; without it, the model can only be seen and downloaded. */
		onreplace?: () => void;
	} = $props();
</script>

<div class="flex items-center gap-3 rounded-lg border p-3 transition-colors hover:bg-muted/50">
	<button
		type="button"
		class="flex min-w-0 flex-1 items-center gap-3 rounded-sm text-left outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
		aria-label={m.piece_preview()}
		onclick={onpreview}
	>
		<FileBoxIcon class="size-5 shrink-0 text-muted-foreground" />
		<span class="flex min-w-0 flex-col">
			<span class="truncate text-sm font-medium">{file}</span>
			<span class="text-xs text-muted-foreground">
				{m.piece_file_details({ size, date: added })}
			</span>
		</span>
	</button>
	<Button
		variant="ghost"
		size="icon-sm"
		class="text-muted-foreground hover:text-foreground"
		aria-label={m.download()}
	>
		<DownloadIcon />
	</Button>
	{#if onreplace}
		<Button
			variant="ghost"
			size="icon-sm"
			class="text-muted-foreground hover:text-foreground"
			aria-label={m.replace()}
			onclick={onreplace}
		>
			<FileUpIcon />
		</Button>
	{/if}
</div>
