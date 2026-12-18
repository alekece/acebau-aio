<script lang="ts">
	import FileIcon from '@lucide/svelte/icons/file';
	import { toast } from 'svelte-sonner';

	import EmptyState from '#lib/components/EmptyState.svelte';
	import FileImportButton from '#lib/components/FileImportButton.svelte';
	import FileTable from '#lib/components/FileTable.svelte';
	import FileTypeFilter from '#lib/components/FileTypeFilter.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import {
		compatible,
		library,
		matches,
		type FileUse,
		type LibraryFile
	} from '#lib/file-library.svelte.js';
	import { m } from '#lib/paraglide/messages.js';
	import { TableView } from '#lib/table-view.svelte.js';

	let {
		open = $bindable(false),
		field,
		description,
		multiple = false,
		onpick = (files: LibraryFile[]) =>
			toast.success(m.file_library_picked({ name: files.map((file) => file.name).join(', ') }))
	}: {
		open?: boolean;
		/** Limits the files to those the field takes. */
		field?: FileUse['id'];
		description?: string;
		/** Lets several files be checked and picked at once. */
		multiple?: boolean;
		/** Without it, picking only says which files were picked. */
		onpick?: (files: LibraryFile[]) => void;
	} = $props();

	let query = $state('');
	let type = $state('');
	let chosen = $state<number[]>([]);

	const candidates = $derived(
		library.files.filter((file) => file.content !== null && compatible(file, field))
	);
	const shown = $derived(candidates.filter((file) => matches(file, query, type)));
	const view = new TableView(
		() => shown,
		{
			kind: (file) => file.kind,
			name: (file) => file.name,
			added: (file) => file.added.getTime(),
			size: (file) => file.size,
			uses: (file) => library.useCount(file)
		},
		'table'
	);
	const selection = $derived(candidates.filter((file) => chosen.includes(file.id)));

	$effect(() => {
		if (open) {
			query = '';
			type = '';
			chosen = [];
			view.page = 1;
		}
	});

	function toggle(file: LibraryFile) {
		if (chosen.includes(file.id)) chosen = chosen.filter((id) => id !== file.id);
		else chosen = multiple ? [...chosen, file.id] : [file.id];
	}

	/** Shows the imported file first in the table, checked. */
	function imported(file: LibraryFile) {
		query = '';
		type = '';
		view.sort = null;
		view.page = 1;
		chosen = multiple ? [...chosen, file.id] : [file.id];
	}
</script>

<Dialog.Root bind:open>
	<Dialog.Content class="flex max-h-[calc(100dvh-2rem)] flex-col overflow-hidden sm:max-w-4xl">
		<Dialog.Header>
			<Dialog.Title>{m.file_library_pick()}</Dialog.Title>
			{#if description}<Dialog.Description>{description}</Dialog.Description>{/if}
		</Dialog.Header>
		<div class="flex flex-wrap items-center justify-end gap-2">
			<SearchInput bind:value={query} />
			<FileTypeFilter
				options={[...new Set(candidates.map((file) => file.kind))]}
				bind:value={type}
			/>
			<FileImportButton {field} onimported={imported} />
		</div>
		{#if shown.length}
			<FileTable {view} scroll picking selected={chosen} onactivate={toggle} />
		{:else}
			<EmptyState icon={FileIcon} label={m.file_library_empty()} />
		{/if}
		<Dialog.Footer class="items-center">
			{#if selection.length}
				<p class="mr-auto max-w-[48%] truncate text-sm text-muted-foreground">
					{selection.map((file) => file.name).join(', ')}
				</p>
			{/if}
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<Button
				disabled={!selection.length}
				onclick={() => {
					onpick(selection);
					open = false;
				}}
			>
				{m.file_library_attach()}
			</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
