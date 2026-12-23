<script lang="ts">
	import Big from 'big.js';
	import { untrack } from 'svelte';
	import { toast } from 'svelte-sonner';

	import { ApiList } from '#lib/api-list.svelte.js';
	import { ApiError } from '#lib/api/errors.js';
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
	let session = $state(0);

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

	/** Lists the library again; on failure, shows why and resolves to `false`. */
	function reload() {
		const current = session;
		return files.load().then(
			() => open && current === session,
			(error: unknown) => {
				if (open && current === session) toast.error(ApiError.message(error));

				return false;
			}
		);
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

		return () => {
			session++;
		};
	});

	function toggle(file: LibraryEntry) {
		if (chosen.includes(file.id)) chosen = chosen.filter((id) => id !== file.id);
		else chosen = multiple ? [...chosen, file.id] : [file.id];
	}

	/** Shows the imported file first in the table, checked, or says it joined the library without fitting the field. */
	async function imported(current: number, file: FileRecord) {
		if (!open || current !== session || !(await reload())) return;
		if (!files.items.some((item) => item.id === file.id)) {
			toast.warning(m.file_library_misfit({ name: file.name }));

			return;
		}

		importedIds = [file.id, ...importedIds.filter((id) => id !== file.id)];
		query = '';
		type = '';
		view.sort = null;
		view.page = 1;
		chosen = multiple ? (chosen.includes(file.id) ? chosen : [...chosen, file.id]) : [file.id];
	}
</script>

<Dialog.Root bind:open>
	<Dialog.Content
		class="flex max-h-[calc(100dvh-2rem)] flex-col gap-4 overflow-hidden p-4 sm:max-w-4xl sm:p-6"
	>
		<Dialog.Header>
			<Dialog.Title>{m.file_library_pick()}</Dialog.Title>
			{#if description}<Dialog.Description class="truncate">{description}</Dialog.Description>{/if}
		</Dialog.Header>
		<div class="flex flex-wrap items-center gap-2">
			<SearchInput bind:value={query} />
			<FileTypeFilter bind:value={type} />
			<div class="ml-auto">
				<FileImportButton
					variant="outline"
					accept={FILE_FIELD_ACCEPT[field]}
					fileType={FILE_FIELD_TYPE[field]}
					onimported={imported.bind(null, session)}
				/>
			</div>
		</div>
		{#if files.loaded || shown.length}
			<FileTable {view} scroll picking selected={chosen} onactivate={toggle} />
		{/if}
		<Dialog.Footer class="items-center">
			{#if selection.length}
				<p class="mr-auto max-w-full truncate text-sm text-muted-foreground sm:max-w-[48%]">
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
