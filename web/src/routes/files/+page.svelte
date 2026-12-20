<script lang="ts">
	import CheckIcon from '@lucide/svelte/icons/check';
	import FileIcon from '@lucide/svelte/icons/file';
	import Big from 'big.js';
	import { untrack } from 'svelte';
	import { toast } from 'svelte-sonner';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { ApiList } from '#lib/api-list.svelte.js';
	import { ApiError } from '#lib/api/errors.js';
	import { savesEnded } from '#lib/autosave.svelte.js';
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
	import { Skeleton } from '#lib/components/ui/skeleton/index.js';
	import {
		deleteFile,
		fileTypeLabel,
		formatFileSize,
		listFiles,
		listFileUses,
		matchesFile,
		type FileRecord,
		type FileType,
		type FileUse,
		type LibraryEntry
	} from '#lib/files.js';
	import { m } from '#lib/paraglide/messages.js';
	import { TableView } from '#lib/table-view.svelte.js';

	const files = new ApiList(listFiles);

	let query = $state('');
	let type = $state<FileType | ''>('');
	let unused = $state(false);
	let duplicates = $state(false);

	let target = $state<LibraryEntry>();
	let targetUses = $state<FileUse[] | null>(null);
	let deleting = $state(false);
	let useReads = 0;

	const visible = $derived(
		files.items.filter(
			(file) =>
				matchesFile(file, query, type) &&
				(!unused || file.uses === 0) &&
				(!duplicates || file.duplicate)
		)
	);

	const total = $derived(
		files.items.reduce(
			(sum, file) => (file.missing_content ? sum : sum.plus(file.size)),
			new Big(0)
		)
	);

	const view = new TableView(
		() => visible,
		{
			kind: (file) => fileTypeLabel(file.file_type),
			name: (file) => file.name,
			added: (file) => Date.parse(file.added_at),
			size: (file) => (file.missing_content ? new Big(0) : new Big(file.size)),
			uses: (file) => file.uses
		},
		'list'
	);

	function reload() {
		return files.load().catch((error: unknown) => {
			toast.error(ApiError.message(error));
		});
	}

	$effect(() => {
		void savesEnded();
		untrack(() => {
			void reload();
		});
	});

	const open = (file: LibraryEntry) => goto(resolve('/files/[id]', { id: String(file.id) }));

	function askDelete(file: LibraryEntry) {
		const read = ++useReads;

		target = file;
		targetUses = null;
		deleting = true;

		listFileUses(file.id).then(
			(uses) => {
				if (read === useReads) targetUses = uses;
			},
			(error: unknown) => {
				if (read !== useReads) return;

				toast.error(ApiError.message(error));
				if (error instanceof ApiError && error.code === 'not_found') {
					deleting = false;
					void reload();
				}
			}
		);
	}

	async function imported(file: FileRecord) {
		await reload();
		toast.success(m.file_library_imported({ name: file.name }));
	}

	async function remove() {
		if (!target) return;

		const id = target.id;

		try {
			await deleteFile(id);
			files.deleted(id);
			void reload();
		} catch (error) {
			toast.error(ApiError.message(error));
			throw error;
		}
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
			<FileTypeFilter bind:value={type} />
			<FileImportButton onimported={imported} />
		</div>
	</div>
	{#if files.loaded && visible.length !== files.items.length}
		<p class="text-sm text-muted-foreground" aria-live="polite">
			{m.file_library_results({ count: visible.length })}
		</p>
	{/if}
	{#if visible.length}
		<FileTable {view} onactivate={open}>
			{#snippet actions(file: LibraryEntry)}
				<RowMenu
					warning={file.missing_content
						? { label: m.file_library_missing(), onclick: () => open(file) }
						: undefined}
					ondelete={() => askDelete(file)}
				/>
			{/snippet}
		</FileTable>
	{:else if files.loaded}
		<EmptyState class="rounded-lg border" icon={FileIcon} label={m.file_library_empty()} />
	{/if}
	{#if files.items.length}
		<p class="text-sm text-muted-foreground">
			{m.file_library_total({ size: formatFileSize(total) })}
		</p>
	{/if}
</main>

<DeleteDialog
	bind:open={deleting}
	title={m.file_library_delete_one()}
	description={m.file_library_delete_description()}
	disabled={targetUses === null}
	action={remove}
>
	{#if target}
		<h3 class="text-sm font-semibold break-all">{target.name}</h3>
		{#if targetUses !== null}
			<FileUses uses={targetUses} />
		{:else}
			<Skeleton class="h-12 w-full" />
		{/if}
	{/if}
</DeleteDialog>
