<script lang="ts">
	import BoxIcon from '@lucide/svelte/icons/box';
	import FileIcon from '@lucide/svelte/icons/file';
	import ImageIcon from '@lucide/svelte/icons/image';

	import type { FileType } from '#lib/files.js';

	let {
		src,
		alt,
		kind = 'image',
		class: className = 'size-8'
	}: {
		/** The picture; without one, an icon holds its place. */
		src: string;
		alt: string;
		kind?: FileType;
		class?: string;
	} = $props();

	const Icon = $derived(kind === 'model' ? BoxIcon : kind === 'file' ? FileIcon : ImageIcon);
</script>

{#if src}
	<img {src} {alt} class="shrink-0 rounded-md border object-cover {className}" />
{:else}
	<span
		class="grid shrink-0 place-items-center rounded-md border bg-muted text-muted-foreground {className}"
		aria-hidden="true"
	>
		<Icon class="size-1/2" />
	</span>
{/if}
