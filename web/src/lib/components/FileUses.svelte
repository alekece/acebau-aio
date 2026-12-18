<script lang="ts">
	import { library, useLabels, type LibraryFile } from '#lib/file-library.svelte.js';
	import { m } from '#lib/paraglide/messages.js';

	let { file }: { file: LibraryFile } = $props();

	const uses = $derived(library.usesOf(file));
</script>

{#if uses.length}
	<ul class="max-h-60 divide-y overflow-auto rounded-md border">
		{#each uses as use (use)}
			<li class="px-3 py-2 text-sm">
				<strong class="font-medium">{use.entity}</strong>
				<p class="text-xs text-muted-foreground">{useLabels[use.id]()}</p>
			</li>
		{/each}
	</ul>
{:else}
	<p class="text-sm text-muted-foreground">{m.file_library_no_use()}</p>
{/if}
