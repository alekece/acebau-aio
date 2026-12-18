<script lang="ts">
	import CheckIcon from '@lucide/svelte/icons/check';
	import FileIcon from '@lucide/svelte/icons/file';
	import { toast } from 'svelte-sonner';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import EmptyState from '#lib/components/EmptyState.svelte';
	import FileImportButton from '#lib/components/FileImportButton.svelte';
	import FileTable from '#lib/components/FileTable.svelte';
	import FileTypeFilter from '#lib/components/FileTypeFilter.svelte';
	import FileUses from '#lib/components/FileUses.svelte';
	import RowMenu from '#lib/components/RowMenu.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import { formatSize, library, matches, type LibraryFile } from '#lib/file-library.svelte.js';
	import { m } from '#lib/paraglide/messages.js';
	import { TableView } from '#lib/table-view.svelte.js';

	let query = $state('');
	let type = $state('');
	let unused = $state(false);
	let duplicates = $state(false);
	let target = $state<LibraryFile>();
	let deleting = $state(false);

	const visible = $derived(
		library.files.filter(
			(file) =>
				matches(file, query, type) &&
				(!unused || library.useCount(file) === 0) &&
				(!duplicates || library.isDuplicate(file))
		)
	);
	const view = new TableView(
		() => visible,
		{
			kind: (file) => file.kind,
			name: (file) => file.name,
			added: (file) => file.added.getTime(),
			size: (file) => file.size,
			uses: (file) => library.useCount(file)
		},
		'table'
	);

	const open = (file: LibraryFile) => goto(resolve('/files/[id]', { id: String(file.id) }));

	function askDelete(file: LibraryFile) {
		target = file;
		deleting = true;
	}

	function remove() {
		if (target) library.remove(target);

		return Promise.resolve();
	}
</script>

<svelte:head><title>{m.file_library_title()} · {m.app_name()}</title></svelte:head>

<header class="flex h-12 items-center gap-2 border-b px-4">
	<Sidebar.Trigger class="-ml-1" aria-label={m.nav_toggle()} />
	<h1 class="text-sm font-medium">{m.file_library_title()}</h1>
</header>

<main class="flex min-w-0 flex-col gap-4 p-4 md:p-6">
	<div class="flex flex-wrap items-center gap-2">
		<Button
			variant={unused ? 'default' : 'outline'}
			aria-pressed={unused}
			onclick={() => (unused = !unused)}
		>
			{#if unused}<CheckIcon />{/if}{m.file_library_unused()}
		</Button>
		<Button
			variant={duplicates ? 'default' : 'outline'}
			aria-pressed={duplicates}
			onclick={() => (duplicates = !duplicates)}
		>
			{#if duplicates}<CheckIcon />{/if}{m.file_library_duplicates()}
		</Button>
		<div class="ml-auto flex flex-wrap items-center justify-end gap-2">
			<SearchInput bind:value={query} />
			<FileTypeFilter options={library.types} bind:value={type} />
			<FileImportButton
				onimported={(file: LibraryFile) =>
					toast.success(m.file_library_imported({ name: file.name }))}
			/>
		</div>
	</div>
	{#if visible.length !== library.files.length}
		<p class="text-sm text-muted-foreground" aria-live="polite">
			{m.file_library_results({ count: visible.length })}
		</p>
	{/if}
	{#if visible.length}
		<FileTable {view} onactivate={open}>
			{#snippet actions(file: LibraryFile)}
				<RowMenu
					warning={file.content === null
						? { label: m.file_library_missing(), onclick: () => open(file) }
						: undefined}
					ondelete={() => askDelete(file)}
				/>
			{/snippet}
		</FileTable>
	{:else}
		<EmptyState icon={FileIcon} label={m.file_library_empty()} />
	{/if}
	<p class="text-sm text-muted-foreground">
		{m.file_library_total({ size: formatSize(library.total) })}
	</p>
</main>

<DeleteDialog
	bind:open={deleting}
	title={m.file_library_delete_one()}
	description={m.file_library_delete_description()}
	action={remove}
>
	{#if target}
		<h3 class="text-sm font-semibold break-all">{target.name}</h3>
		<FileUses file={target} />
	{/if}
</DeleteDialog>
