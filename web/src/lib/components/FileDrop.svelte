<script lang="ts">
	import FileUpIcon from '@lucide/svelte/icons/file-up';

	let {
		id,
		accept,
		label,
		hint,
		required = false,
		onfile,
		class: className = ''
	}: {
		id?: string;
		/** The kinds of file it takes, as a file input accepts them. */
		accept?: string;
		/** What to drop, shown until a file is chosen; then its name shows instead. */
		label: string;
		/** The formats it takes, in a few words. */
		hint?: string;
		required?: boolean;
		onfile?: (file: File) => void;
		class?: string;
	} = $props();

	let input = $state<HTMLInputElement | null>(null);
	let over = $state(false);
	let chosen = $state('');

	function take(file: File | undefined) {
		if (!file) return;

		chosen = file.name;
		onfile?.(file);
	}
</script>

<!-- A file is dropped on the zone or picked from the file system with a click. -->
<button
	type="button"
	class="{className} flex w-full flex-col items-center justify-center gap-1.5 rounded-lg border border-dashed p-6 text-center text-sm text-muted-foreground transition-colors outline-none hover:bg-muted/50 focus-visible:ring-3 focus-visible:ring-ring/50 {over
		? 'border-primary bg-muted/50'
		: ''}"
	onclick={() => input?.click()}
	ondragover={(event: DragEvent) => {
		event.preventDefault();
		over = true;
	}}
	ondragleave={() => (over = false)}
	ondrop={(event: DragEvent) => {
		event.preventDefault();
		over = false;
		take(event.dataTransfer?.files[0]);
	}}
>
	<FileUpIcon class="size-6" />
	<span class="font-medium text-foreground">{chosen || label}</span>
	{#if hint}<span class="text-xs">{hint}</span>{/if}
</button>
<input
	bind:this={input}
	{id}
	type="file"
	{accept}
	{required}
	class="sr-only"
	tabindex="-1"
	aria-label={label}
	onchange={(event: Event) => take((event.currentTarget as HTMLInputElement).files?.[0])}
/>
