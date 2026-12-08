<script lang="ts">
	import * as Select from '#lib/components/ui/select/index.js';
	import { m } from '#lib/paraglide/messages.js';

	let {
		versions,
		current,
		onchange,
		id,
		class: className = 'w-20'
	}: {
		/** The numbers of the item's versions, in any order; the newest shows first. */
		versions: readonly number[];
		current: number;
		onchange: (version: number) => void;
		id?: string;
		class?: string;
	} = $props();

	const newestFirst = $derived(versions.toSorted((left, right) => right - left));
</script>

<Select.Root
	type="single"
	value={String(current)}
	onValueChange={(value: string) => onchange(Number(value))}
>
	<Select.Trigger {id} class={className} aria-label={m.piece_version()}>v{current}</Select.Trigger>
	<Select.Content>
		{#each newestFirst as number (number)}
			<Select.Item value={String(number)} label={`v${number}`} />
		{/each}
	</Select.Content>
</Select.Root>
