<script lang="ts">
	import { fileUseKey, fileUseLabel, type FileUse } from '#lib/files.js';
	import { m } from '#lib/paraglide/messages.js';

	let { uses }: { uses: readonly FileUse[] } = $props();
</script>

{#if uses.length}
	<ul class="max-h-60 divide-y overflow-auto rounded-md border">
		{#each uses as use (fileUseKey(use))}
			<li class="px-3 py-2 text-sm">
				<strong class="font-medium">{use.label}</strong>
				<p class="text-xs text-muted-foreground">{fileUseLabel(use.kind)}</p>
			</li>
		{/each}
	</ul>
{:else}
	<p class="text-sm text-muted-foreground">{m.file_library_no_use()}</p>
{/if}
