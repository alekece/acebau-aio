<script lang="ts">
	import { Input } from '#lib/components/ui/input/index.js';
	import { cn } from '#lib/utils.js';

	let {
		value = $bindable(),
		label,
		class: className,
		onsave
	}: {
		value: string;
		/** Names the field for assistive technology, since the title has no visible label. */
		label: string;
		class?: string;
		/** Called once the title is left with a new, non-empty value. */
		onsave: () => void;
	} = $props();

	let saved = value;

	// An emptied title would leave the item nameless, so it goes back to its saved value.
	function commit() {
		if (value.trim() === '') value = saved;
		if (value === saved) return;

		saved = value;
		onsave();
	}
</script>

<!-- Reads as a heading, and shows it is editable on hover and focus, as in Linear and Notion. -->
<Input
	bind:value
	aria-label={label}
	required
	class={cn(
		'-mx-2 h-auto border-transparent bg-transparent px-2 py-1 text-xl font-semibold tracking-tight shadow-none hover:border-input focus-visible:border-ring md:text-xl dark:bg-transparent',
		className
	)}
	onblur={commit}
	onkeydown={(event: KeyboardEvent) =>
		event.key === 'Enter' &&
		event.currentTarget instanceof HTMLElement &&
		event.currentTarget.blur()}
/>
