<script lang="ts">
	import * as Select from '#lib/components/ui/select/index.js';
	import { m } from '#lib/paraglide/messages.js';

	let {
		options,
		value = $bindable('')
	}: {
		options: string[];
		/** The chosen type, empty for all of them. */
		value?: string;
	} = $props();
</script>

<Select.Root type="single" bind:value>
	<Select.Trigger aria-label={m.file_library_type()}>
		{value || m.file_library_all_types()}
	</Select.Trigger>
	<Select.Content>
		<Select.Item value="" label={m.file_library_all_types()} />
		{#each options as option (option)}
			<Select.Item value={option} label={option} />
		{/each}
	</Select.Content>
</Select.Root>
