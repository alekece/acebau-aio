<script lang="ts">
	import FileIcon from '@lucide/svelte/icons/file';
	import Big from 'big.js';
	import { untrack } from 'svelte';
	import { toast } from 'svelte-sonner';

	import { ApiList } from '#lib/api-list.svelte.js';
	import { ApiError } from '#lib/api/errors.js';
	import EmptyState from '#lib/components/EmptyState.svelte';
	import FileImportButton from '#lib/components/FileImportButton.svelte';
	import FileTable from '#lib/components/FileTable.svelte';
	import FileTypeFilter from '#lib/components/FileTypeFilter.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import {
		FILE_FIELD_ACCEPT,
		FILE_FIELD_TYPE,
		fileTypeLabel,
		listFiles,
		matchesFile,
		type FileField,
		type FileRecord,
		type FileType,
		type LibraryEntry
	} from '#lib/files.js';
	import { m } from '#lib/paraglide/messages.js';
	import { TableView } from '#lib/table-view.svelte.js';

	let {
		open = $bindable(false),
		field,
		description,
		multiple = false,
		exclude = [],
		onpick
	}: {
		open?: boolean;
		/** Limits the files to available library entries compatible with this field. */
		field: FileField;
		description?: string;
		/** Lets several files be checked and picked at once. */
		multiple?: boolean;
		/** Identifiers of files already linked to the target, left out of the picker. */
		exclude?: number[];
		onpick: (files: LibraryEntry[]) => void;
	} = $props();

	const files = new ApiList(() => listFiles(field));

	let query = $state('');
	let type = $state<FileType | ''>('');
	let chosen = $state<number[]>([]);
	let importedIds = $state<number[]>([]);

	const candidates = $derived.by(() => {
		const excluded = new Set(exclude);
		const available = files.items.filter((file) => !excluded.has(file.id));

		if (!importedIds.length) return available;

		const byId = new Map(available.map((file) => [file.id, file]));
		const pinned = importedIds.flatMap((id) => {
			const file = byId.get(id);

			return file ? [file] : [];
		});
		const pinnedIds = new Set(pinned.map((file) => file.id));

		return [...pinned, ...available.filter((file) => !pinnedIds.has(file.id))];
	});

	const shown = $derived(candidates.filter((file) => matchesFile(file, query, type)));

	const view = new TableView(
		() => shown,
		{
			kind: (file) => fileTypeLabel(file.file_type),
			name: (file) => file.name,
			added: (file) => Date.parse(file.added_at),
			size: (file) => new Big(file.size),
			uses: (file) => file.uses
		},
		'table'
	);

	const selection = $derived(candidates.filter((file) => chosen.includes(file.id)));

	function reload() {
		return files.load().catch((error: unknown) => {
			toast.error(ApiError.message(error));
		});
	}

	$effect(() => {
		if (!open) return;

		untrack(() => {
			query = '';
			type = '';
			chosen = [];
			importedIds = [];
			view.sort = null;
			view.page = 1;
			void reload();
		});
	});

	function toggle(file: LibraryEntry) {
		if (chosen.includes(file.id)) chosen = chosen.filter((id) => id !== file.id);
		else chosen = multiple ? [...chosen, file.id] : [file.id];
	}

	/** Shows the imported file first in the table, checked, when it fits the field. */
	async function imported(file: FileRecord) {
		await reload();
		if (!files.items.some((item) => item.id === file.id)) return;

		importedIds = [file.id, ...importedIds.filter((id) => id !== file.id)];
		query = '';
		type = '';
		view.sort = null;
		view.page = 1;
		chosen = multiple ? (chosen.includes(file.id) ? chosen : [...chosen, file.id]) : [file.id];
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
			<FileTypeFilter bind:value={type} />
			<FileImportButton
				accept={FILE_FIELD_ACCEPT[field]}
				fileType={FILE_FIELD_TYPE[field]}
				onimported={imported}
			/>
		</div>
		{#if shown.length}
			<FileTable {view} scroll picking selected={chosen} onactivate={toggle} />
		{:else if files.loaded}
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
