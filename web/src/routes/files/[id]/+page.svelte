<script lang="ts">
	import FileIcon from '@lucide/svelte/icons/file';
	import LinkIcon from '@lucide/svelte/icons/link-2-off';
	import FileWarningIcon from '@lucide/svelte/icons/file-warning';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import EmptyState from '#lib/components/EmptyState.svelte';
	import RowLink from '#lib/components/RowLink.svelte';
	import Section from '#lib/components/Section.svelte';
	import ShownValue from '#lib/components/ShownValue.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { day, formatSize, library, useLabels, type FileUse } from '#lib/file-library.svelte.js';
	import { m } from '#lib/paraglide/messages.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';

	// The href of a use is made with resolve().
	// eslint-disable-next-line svelte/no-navigation-without-resolve
	const open = (use: FileUse) => goto(use.href);
	const file = $derived(library.find(Number(page.params.id)));
	const view = new TableView<FileUse>(
		() => (file ? library.usesOf(file) : []),
		{
			entity: (use) => use.entity,
			use: (use) => useLabels[use.id]()
		},
		'table'
	);
</script>

<svelte:head><title>{file?.name ?? m.file_library_title()} · {m.app_name()}</title></svelte:head>

<header class="flex h-12 items-center gap-2 border-b px-4">
	<Sidebar.Trigger class="-ml-1" aria-label={m.nav_toggle()} />
	<Breadcrumb.Root>
		<Breadcrumb.List>
			<Breadcrumb.Item>
				<Breadcrumb.Link href={resolve('/files')}>{m.file_library_title()}</Breadcrumb.Link>
			</Breadcrumb.Item>
			{#if file}
				<Breadcrumb.Separator />
				<Breadcrumb.Item><Breadcrumb.Page>{file.name}</Breadcrumb.Page></Breadcrumb.Item>
			{/if}
		</Breadcrumb.List>
	</Breadcrumb.Root>
</header>

<main class="flex flex-col gap-8 p-6">
	{#if file}
		<h1 class="text-xl font-semibold tracking-tight break-all">{file.name}</h1>
		<div class="grid gap-8 xl:grid-cols-3">
			<Section title={m.section_information()} padded class="xl:col-span-2">
				<div class="grid gap-4 sm:grid-cols-2">
					<Field.Field>
						<Field.Label for="file-name" required>{m.file_library_name()}</Field.Label>
						<Input id="file-name" required bind:value={file.name} />
					</Field.Field>
					<Field.Field>
						<Field.Label for="file-kind">{m.product_file_kind()}</Field.Label>
						<CreatableCombobox
							id="file-kind"
							bind:value={file.kind}
							options={library.types}
							placeholder={m.product_file_kind_choose()}
							oncreate={(name: string) => library.types.push(name)}
						/>
					</Field.Field>
					<Field.Field>
						<Field.Label for="file-added">{m.file_library_added()}</Field.Label>
						<ShownValue id="file-added" value={day.format(file.added)} />
					</Field.Field>
					<Field.Field>
						<Field.Label for="file-size">{m.file_library_size()}</Field.Label>
						<ShownValue
							id="file-size"
							value={file.content === null ? '—' : formatSize(file.size)}
						/>
					</Field.Field>
				</div>
			</Section>
			<Section title={m.file_library_preview()}>
				<div class="grid aspect-video place-items-center bg-muted text-muted-foreground">
					{#if file.content === null}
						<div class="grid justify-items-center gap-2 px-4 text-center text-sm">
							<FileWarningIcon class="size-10" />
							{m.file_library_missing()}
						</div>
					{:else if file.preview}
						<img src={file.preview} alt="" class="h-full w-full object-contain" />
					{:else}
						<FileIcon class="size-12" strokeWidth={1.2} />
					{/if}
				</div>
			</Section>
		</div>
		<Section title={m.file_library_usage()}>
			{#if view.rows.length}
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<SortableHead {view} column="entity" label={m.file_library_entity()} />
							<SortableHead {view} column="use" label={m.file_library_used_as()} />
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each view.rows as use (use)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) => isRowClick(event) && open(use)}
							>
								<Table.Cell><RowLink href={use.href}>{use.entity}</RowLink></Table.Cell>
								<Table.Cell>{useLabels[use.id]()}</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination {view} />
			{:else}
				<EmptyState icon={LinkIcon} label={m.file_library_no_use()} />
			{/if}
		</Section>
	{:else}
		<EmptyState icon={FileIcon} label={m.file_library_empty()} />
	{/if}
</main>
