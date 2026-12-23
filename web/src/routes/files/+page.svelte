<script lang="ts">
	import Big from 'big.js';
	import { untrack } from 'svelte';
	import { toast } from 'svelte-sonner';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { ApiList } from '#lib/api-list.svelte.js';
	import { ApiError } from '#lib/api/errors.js';
	import { savesEnded } from '#lib/autosave.svelte.js';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import ListControls from '#lib/components/ListControls.svelte';
	import FileImportButton from '#lib/components/FileImportButton.svelte';
	import FileTable from '#lib/components/FileTable.svelte';
	import FileTypeFilter from '#lib/components/FileTypeFilter.svelte';
	import FileUses from '#lib/components/FileUses.svelte';
	import RowMenu from '#lib/components/RowMenu.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import { Skeleton } from '#lib/components/ui/skeleton/index.js';
	import {
		deleteFile,
		fileContent,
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
	const usageFilters = [
		{ key: '', label: m.file_usage_all, matches: () => true },
		{ key: 'used', label: m.file_usage_used, matches: (file: LibraryEntry) => file.uses > 0 },
		{
			key: 'unused',
			label: m.file_library_unused,
			matches: (file: LibraryEntry) => file.uses === 0
		},
		{
			key: 'duplicates',
			label: m.file_library_duplicates,
			matches: (file: LibraryEntry) => file.duplicate
		},
		{
			key: 'unused-duplicates',
			label: m.file_usage_unused_duplicates,
			matches: (file: LibraryEntry) => file.duplicate && file.uses === 0
		}
	];
	let usage = $state('');
	let hideProtected = $state(false);
	const usageFilter = $derived(
		usageFilters.find((filter) => filter.key === usage) ?? usageFilters[0]
	);

	let target = $state<LibraryEntry>();
	let targetUses = $state<FileUse[] | null>(null);
	let deleting = $state(false);
	let useReads = 0;

	const visible = $derived(
		files.items.filter(
			(file) =>
				(!hideProtected || !file.protected) &&
				matchesFile(file, query, type) &&
				usageFilter.matches(file)
		)
	);

	const total = $derived(
		files.items.reduce(
			(sum, file) => (file.missing_content ? sum : sum.plus(file.size)),
			new Big(0)
		)
	);

	const optional = $derived({
		preview: m.file_library_preview(),
		kind: m.product_file_kind(),
		added: m.file_library_added(),
		size: m.file_library_size(),
		uses: m.file_library_usage()
	});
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
	view.rememberHiddenColumns(
		'files',
		untrack(() => Object.keys(optional))
	);

	function reset() {
		type = '';
		usage = '';
		hideProtected = false;
	}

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
				deleting = false;
				if (error instanceof ApiError && error.code === 'not_found') {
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

<PageHeader>
	<h1 class="text-sm font-medium">{m.file_library_title()}</h1>
</PageHeader>

<div class="flex min-w-0 flex-col gap-4 p-4 md:p-6">
	<div class="flex flex-wrap items-center gap-2">
		<SearchInput
			bind:value={
				() => query,
				(value) => {
					query = value;
					view.page = 1;
				}
			}
		/>
		<ListControls
			{view}
			columns={optional}
			active={[type, usage, hideProtected].filter(Boolean).length}
			onreset={reset}
		>
			<div class="grid gap-1.5 [&>button]:w-full">
				<span class="text-xs font-medium">{m.file_library_type()}</span>
				<FileTypeFilter
					bind:value={
						() => type,
						(value) => {
							type = value;
							view.page = 1;
						}
					}
				/>
			</div>
			<div class="grid gap-1.5">
				<span class="text-xs font-medium">{m.file_usage_filter()}</span>
				<Select.Root type="single" bind:value={usage} onValueChange={() => (view.page = 1)}>
					<Select.Trigger class="w-full" aria-label={m.file_usage_filter()}>
						{usageFilter.label()}
					</Select.Trigger>
					<Select.Content>
						{#each usageFilters as filter (filter.key)}
							<Select.Item value={filter.key} label={filter.label()} />
						{/each}
					</Select.Content>
				</Select.Root>
			</div>
			<Field.Field orientation="horizontal">
				<Checkbox
					id="show-protected-files"
					bind:checked={
						() => !hideProtected,
						(checked) => {
							hideProtected = !checked;
							view.page = 1;
						}
					}
				/>
				<Field.Label for="show-protected-files">{m.file_library_show_protected()}</Field.Label>
			</Field.Field>
		</ListControls>
		<div class="ml-auto">
			<FileImportButton onimported={imported} />
		</div>
	</div>
	{#if files.loaded || visible.length}
		<FileTable
			{view}
			onactivate={open}
			totalSize={files.items.length ? formatFileSize(total) : undefined}
		>
			{#snippet actions(file: LibraryEntry)}
				<RowMenu
					download={file.missing_content ? undefined : fileContent(file.id)}
					warning={file.missing_content
						? { label: m.file_library_missing(), onclick: () => open(file) }
						: undefined}
					deleteBlocked={file.protected ? m.file_library_protected() : undefined}
					ondelete={() => askDelete(file)}
				/>
			{/snippet}
		</FileTable>
	{/if}
</div>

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
