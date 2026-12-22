<script lang="ts">
	import DownloadIcon from '@lucide/svelte/icons/download';
	import FileIcon from '@lucide/svelte/icons/file';
	import FileWarningIcon from '@lucide/svelte/icons/file-warning';
	import LinkIcon from '@lucide/svelte/icons/link-2-off';
	import { untrack } from 'svelte';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { ApiError } from '#lib/api/errors.js';
	import { Autosave, fresh, settled } from '#lib/autosave.svelte.js';
	import EmptyState from '#lib/components/EmptyState.svelte';
	import ModelCard from '#lib/components/ModelCard.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import ModelViewer from '#lib/components/ModelViewer.svelte';
	import RowLink from '#lib/components/RowLink.svelte';
	import SaveStatus from '#lib/components/SaveStatus.svelte';
	import Section from '#lib/components/Section.svelte';
	import ShownValue from '#lib/components/ShownValue.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import {
		FILE_TYPES,
		fileContent,
		fileTypeLabel,
		fileUseHref,
		fileUseKey,
		fileUseLabel,
		formatDate,
		formatFileSize,
		getFile,
		isImageExtension,
		listFileUses,
		patchFile,
		type FileDetail,
		type FileType,
		type FileUse
	} from '#lib/files.js';
	import { modelFormat } from '#lib/model-format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';

	const autosave = new Autosave(() => Promise.resolve());

	const id = $derived(Number(page.params.id));
	let file = $state<FileDetail>();
	let previewing = $state(false);
	let uses = $state<FileUse[]>([]);
	let name = $state('');
	let fileType = $state<FileType>('file');
	let title = $state('');
	let loaded = $state(false);
	let loadError = $state<unknown>();
	let loads = 0;

	const resource = (fileId: number) => `file:${fileId}`;
	const model = $derived(file && !file.missing_content ? modelFormat(file.extension) : undefined);

	const open = (use: FileUse) => goto(fileUseHref(use));

	const view = new TableView<FileUse>(
		() => uses,
		{
			entity: (use) => use.label,
			use: (use) => fileUseLabel(use.kind)
		},
		'table'
	);

	$effect(() => {
		const currentId = id;

		untrack(() => {
			const load = ++loads;

			file = undefined;
			previewing = false;
			view.search = '';
			uses = [];
			loaded = false;
			loadError = undefined;

			if (!Number.isInteger(currentId) || currentId <= 0) {
				loaded = true;
				return;
			}

			settled(resource(currentId))
				.then(() => fresh(() => Promise.all([getFile(currentId), listFileUses(currentId)])))
				.then(
					([detail, fileUses]) => {
						if (load !== loads) return;

						file = detail;
						uses = fileUses;
						name = detail.name;
						fileType = detail.file_type;
						title = detail.name;
						loaded = true;
					},
					(error: unknown) => {
						if (load !== loads) return;

						loadError = error;
						loaded = true;
					}
				);
		});
	});

	function saveName() {
		if (!file || file.missing_content || name === file.name) return;

		const currentId = file.id;
		const nextName = name;

		void autosave.save(async () => {
			const updated = await patchFile(currentId, { name: nextName });

			if (file?.id !== currentId) return;

			file = { ...updated, missing_content: file.missing_content };
			title = updated.name;
		}, resource(currentId));
	}

	function saveType(next: string) {
		const nextType = next as FileType;

		if (!file || file.missing_content) return;

		const currentId = file.id;
		fileType = nextType;

		void autosave.save(async () => {
			if (file?.id === currentId && nextType === file.file_type) return;

			const updated = await patchFile(currentId, { file_type: nextType });

			if (file?.id !== currentId) return;

			file = { ...updated, missing_content: file.missing_content };
		}, resource(currentId));
	}
</script>

<svelte:head><title>{title || m.file_library_title()} · {m.app_name()}</title></svelte:head>

<header class="flex h-12 items-center gap-2 border-b px-4">
	<Sidebar.Trigger class="-ml-1" aria-label={m.nav_toggle()} />
	<Breadcrumb.Root>
		<Breadcrumb.List>
			<Breadcrumb.Item>
				<Breadcrumb.Link href={resolve('/files')}>{m.file_library_title()}</Breadcrumb.Link>
			</Breadcrumb.Item>
			{#if file}
				<Breadcrumb.Separator />
				<Breadcrumb.Item><Breadcrumb.Page>{title}</Breadcrumb.Page></Breadcrumb.Item>
			{/if}
		</Breadcrumb.List>
	</Breadcrumb.Root>
	<SaveStatus {autosave} />
</header>

<div class="flex flex-col gap-6 p-4 sm:p-6">
	{#if file}
		<div class="flex flex-col gap-1">
			<h1 class="text-xl font-semibold tracking-tight break-all">{title}</h1>
			{#if autosave.status === 'failed'}
				<p class="text-sm text-destructive">
					{autosave.error ? ApiError.message(autosave.error) : m.autosave_failed_hint()}
				</p>
			{/if}
		</div>
		<div class="grid gap-6 lg:grid-cols-2">
			<Section title={m.section_information()} padded>
				<div class="grid gap-4">
					<Field.Field>
						<Field.Label for="file-name" required>{m.file_library_name()}</Field.Label>
						<Input
							id="file-name"
							required
							disabled={file.missing_content}
							bind:value={name}
							onblur={saveName}
						/>
					</Field.Field>
					<Field.Field>
						<Field.Label for="file-kind">{m.product_file_kind()}</Field.Label>
						<Select.Root
							type="single"
							value={fileType}
							disabled={file.missing_content}
							onValueChange={saveType}
						>
							<Select.Trigger id="file-kind" class="w-full">
								{fileTypeLabel(fileType)}
							</Select.Trigger>
							<Select.Content>
								{#each FILE_TYPES as option (option)}
									<Select.Item value={option} label={fileTypeLabel(option)} />
								{/each}
							</Select.Content>
						</Select.Root>
					</Field.Field>
					<Field.Field>
						<Field.Label for="file-added">{m.file_library_added()}</Field.Label>
						<ShownValue id="file-added" value={formatDate(file.added_at)} />
					</Field.Field>
					<Field.Field>
						<Field.Label for="file-size">{m.file_library_size()}</Field.Label>
						<ShownValue
							id="file-size"
							value={file.missing_content ? '—' : formatFileSize(file.size)}
						/>
					</Field.Field>
				</div>
			</Section>
			<Section title={m.file_library_preview()}>
				{#snippet actions()}
					{#if !model && file && !file.missing_content}
						<Button variant="outline" href={fileContent(file.id)} download="">
							<DownloadIcon />{m.download()}
						</Button>
					{/if}
				{/snippet}
				{#if model}
					<ModelCard {file} library onpreview={() => (previewing = true)} />
				{:else if !file.missing_content && isImageExtension(file.extension)}
					<Button
						variant="ghost"
						class="relative min-h-60 flex-1 bg-muted/40 p-0 focus-visible:ring-inset"
						aria-label={m.file_image_expand()}
						onclick={() => (previewing = true)}
					>
						<img
							src={fileContent(file.id)}
							alt=""
							class="absolute inset-0 size-full object-contain"
						/>
					</Button>
				{:else}
					<div
						class="grid min-h-60 flex-1 place-items-center rounded-lg bg-muted text-muted-foreground"
					>
						{#if file.missing_content}
							<div class="grid justify-items-center gap-2 px-4 text-center text-sm">
								<FileWarningIcon class="size-10" />
								{m.file_library_missing()}
							</div>
						{:else}
							<FileIcon class="size-12" strokeWidth={1.2} />
						{/if}
					</div>
				{/if}
			</Section>
		</div>
		<Dialog.Root bind:open={previewing}>
			<Dialog.Content class="sm:max-w-3xl">
				<Dialog.Header>
					<Dialog.Title class="wrap-anywhere">{file.name}</Dialog.Title>
					<Dialog.Description class={model ? '' : 'sr-only'}>
						{model ? m.piece_preview_description() : m.file_library_preview()}
					</Dialog.Description>
				</Dialog.Header>
				{#if model}
					<ModelViewer
						url={fileContent(file.id)}
						format={model}
						label={file.name}
						class="aspect-video"
					/>
				{:else if !file.missing_content && isImageExtension(file.extension)}
					<img
						src={fileContent(file.id)}
						alt={file.name}
						class="max-h-[70dvh] w-full object-contain"
					/>
				{/if}
			</Dialog.Content>
		</Dialog.Root>
		<Section title={m.file_library_usage()}>
			{#snippet actions()}
				{#if uses.length}<SearchInput bind:value={view.search} />{/if}
			{/snippet}
			{#if view.rows.length}
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<SortableHead {view} column="entity" label={m.file_library_entity()} />
							<SortableHead {view} column="use" label={m.file_library_used_as()} />
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each view.rows as use (fileUseKey(use))}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) => isRowClick(event) && open(use)}
							>
								<Table.Cell><RowLink href={fileUseHref(use)}>{use.label}</RowLink></Table.Cell>
								<Table.Cell>{fileUseLabel(use.kind)}</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			{:else}
				<EmptyState icon={LinkIcon} label={m.file_library_no_use()} />
			{/if}
			<TablePagination {view} list="uses" />
		</Section>
	{:else if loaded}
		<EmptyState
			icon={FileIcon}
			label={loadError ? ApiError.message(loadError) : m.file_library_empty()}
		/>
	{/if}
</div>
