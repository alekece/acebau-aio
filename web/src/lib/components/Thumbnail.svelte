<script lang="ts">
	import ImageIcon from '@lucide/svelte/icons/image';

	let {
		src,
		alt,
		class: className = 'size-8'
	}: {
		/** The picture; without one, an icon holds its place. */
		src: string;
		alt: string;
		class?: string;
	} = $props();
</script>

{#if src}
	<img {src} {alt} class="shrink-0 rounded-md border object-cover {className}" />
{:else}
	<span
		class="grid shrink-0 place-items-center rounded-md border bg-muted text-muted-foreground {className}"
		aria-hidden="true"
	>
		<ImageIcon class="size-1/2" />
	</span>
{/if}
