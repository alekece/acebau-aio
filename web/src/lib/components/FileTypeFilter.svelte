<script lang="ts">
	import * as Select from '#lib/components/ui/select/index.js';
	import { FILE_TYPES, fileTypeLabel, type FileType } from '#lib/files.js';
	import { m } from '#lib/paraglide/messages.js';

	let {
		value = $bindable<FileType | ''>('')
	}: {
		/** The chosen type, empty for all of them. */
		value?: FileType | '';
	} = $props();
</script>

<Select.Root type="single" bind:value>
	<Select.Trigger aria-label={m.file_library_type()}>
		{value ? fileTypeLabel(value) : m.file_library_all_types()}
	</Select.Trigger>
	<Select.Content>
		<Select.Item value="" label={m.file_library_all_types()} />
		{#each FILE_TYPES as option (option)}
			<Select.Item value={option} label={fileTypeLabel(option)} />
		{/each}
	</Select.Content>
</Select.Root>
