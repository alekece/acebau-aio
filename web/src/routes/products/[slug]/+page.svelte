<script lang="ts">
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';
	import FileTextIcon from '@lucide/svelte/icons/file-text';
	import LayersIcon from '@lucide/svelte/icons/layers';
	import ListTreeIcon from '@lucide/svelte/icons/list-tree';
	import DownloadIcon from '@lucide/svelte/icons/download';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import FileUpIcon from '@lucide/svelte/icons/file-up';
	import BoxIcon from '@lucide/svelte/icons/box';
	import { untrack } from 'svelte';

	import { goto } from '$app/navigation';
	import { asset, resolve } from '$app/paths';
	import { page } from '$app/state';
	import { euros, fileSize } from '#lib/format.js';
	import { modelFormat } from '#lib/model-format.js';
	import { Autosave } from '#lib/autosave.svelte.js';
	import ShownValue from '#lib/components/ShownValue.svelte';
	import VersionSelect from '#lib/components/VersionSelect.svelte';
	import FilePicker from '#lib/components/FilePicker.svelte';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import EmptyState from '#lib/components/EmptyState.svelte';
	import AddRow from '#lib/components/AddRow.svelte';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import FileDrop from '#lib/components/FileDrop.svelte';
	import Figure from '#lib/components/Figure.svelte';
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import IconButton from '#lib/components/IconButton.svelte';
	import ModelCard from '#lib/components/ModelCard.svelte';
	import ModelViewer from '#lib/components/ModelViewer.svelte';
	import RowEditActions from '#lib/components/RowEditActions.svelte';
	import RowLink from '#lib/components/RowLink.svelte';
	import RowMenu from '#lib/components/RowMenu.svelte';
	import SaveStatus from '#lib/components/SaveStatus.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import Section from '#lib/components/Section.svelte';
	import ValuePicker from '#lib/components/ValuePicker.svelte';
	import Thumbnail from '#lib/components/Thumbnail.svelte';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { SHOWN_COST, spread } from '#lib/cost.js';
	import { editableRow, requiredCell } from '#lib/editable-row.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { isRowClick } from '#lib/row-click.js';
	import { NESTED_PAGE_SIZE, TableView } from '#lib/table-view.svelte.js';

	import {
		blankVariant,
		currentVersion,
		fileKinds,
		manufacturingOf,
		marginsOf,
		productName,
		variantIncomplete,
		optionLibrary,
		products,
		resellerPrice,
		distinctSku,
		skuOf,
		suggestedValueCode,
		uniqueCode,
		type ProductFile,
		type ProductOption,
		type ProductVersion,
		type Variant
	} from '../example.svelte.js';
	import ProductFields from '../ProductFields.svelte';
	import VariantFields from '../VariantFields.svelte';

	const euro = euros();
	const percent = new Intl.NumberFormat(getLocale(), {
		style: 'percent',
		maximumFractionDigits: 1
	});

	// Each change is sent as soon as it is made; the example stands in for the API.
	const autosave = new Autosave(() => new Promise((resolve) => setTimeout(resolve, 500)));

	const index = $derived(products.findIndex((item) => item.slug === page.params.slug));
	const product = $derived(index < 0 ? undefined : products[index]);
	const version = $derived(product && currentVersion(product));
	const versionIndex = $derived(product && version ? product.versions.indexOf(version) : -1);

	// The figures show what is saved, not what is being typed.
	let saved = $state<ProductVersion>();

	const priceOf = (variant: Variant) => Number(variant.price || saved?.price);

	// What the API calculates for the version; each figure spans its variants, from the lowest to the highest.
	const figures = $derived.by(() => {
		const version = saved;

		return (
			version && [
				{ label: m.product_variants(), value: String(version.variants.length) },
				{
					label: m.product_price(),
					value: version.variants.length
						? spread(version.variants.map(priceOf), euro)
						: euro.format(Number(version.price)),
					detail: [
						{
							label: m.product_reseller_price(),
							value: version.variants.length
								? spread(
										version.variants.map((variant) => resellerPrice(version, variant)),
										euro
									)
								: euro.format(resellerPrice(version))
						}
					]
				},
				{
					label: m.variant_manufacturing(),
					value: spread(
						version.variants.map((variant) => manufacturingOf(variant)[SHOWN_COST]),
						euro
					)
				},
				{
					label: m.variant_margin_direct(),
					value: spread(
						version.variants.map((variant) => marginsOf(version, variant).direct),
						percent
					)
				},
				{
					label: m.variant_margin_reseller(),
					value: spread(
						version.variants.map((variant) => marginsOf(version, variant).reseller),
						percent
					)
				}
			]
		);
	});

	const variantView = new TableView(
		() => version?.variants ?? [],
		{
			sku: (variant) => variant.sku,
			options: (variant) => Object.values(variant.options).join(' '),
			price: (variant) => priceOf(variant),
			manufacturing: (variant) => manufacturingOf(variant)[SHOWN_COST],
			direct: (variant) => (version ? marginsOf(version, variant).direct : 0),
			reseller: (variant) => (version ? marginsOf(version, variant).reseller : 0)
		},
		NESTED_PAGE_SIZE
	);

	// The title shows the saved name: it changes once the field is left, not at each key.
	let title = $state('');
	let newOption = $state<ProductOption | null>(null);
	let modelInput = $state<HTMLInputElement | null>(null);
	let fileInput = $state<HTMLInputElement | null>(null);
	let replacing: ProductFile | null = null;
	let previewing = $state(false);
	// What the variant dialog creates: a new variant, possibly with another one's recipe, or a copy of one.
	let creating = $state<{ copy: boolean } | null>(null);
	let draft = $state<Variant | null>(null);
	let duplicated: Variant | null = null;
	let recipeFrom = $state('');
	let copyAll = $state(true);
	let addingFile = $state(false);
	let newFile = $state<File | null>(null);
	let fileKind = $state(fileKinds[0]);
	let addingVersion = $state(false);
	let copyDetails = $state(true);
	let copyVariants = $state(true);
	let deletion = $state<{
		title: string;
		description: string;
		alsoDeleted?: string[];
		remove: () => void;
	}>();
	let deleting = $state(false);

	// A variant's SKU is made of its options, so no two variants can share them.
	const taken = $derived(
		Boolean(draft && version?.variants.some((variant) => variant.sku === draft?.sku))
	);

	// A new page starts from its saved name.
	$effect.pre(() => {
		void index;
		untrack(() => {
			title = product ? productName(product) : '';
			saved = version && $state.snapshot(version);
		});
	});

	function save() {
		title = product ? productName(product) : '';
		saved = version && $state.snapshot(version);
		void autosave.save();
	}

	function variantPage(variant: Variant) {
		return resolve('/products/[slug]/[sku]', { slug: page.params.slug ?? '', sku: variant.sku });
	}

	function openVariant(variant: Variant) {
		void goto(variantPage(variant));
	}

	// A new option stays apart until it is confirmed; the existing variants then get it empty, to fill in.
	function confirmOption() {
		if (!version || !newOption) return;

		const option = newOption;

		version.options.push(option);
		for (const variant of version.variants) variant.options[option.name] = '';
		newOption = null;
		save();
	}

	/** Renames the option in every variant too, keeping the options' order. */
	function renameOption(option: ProductOption, name: string) {
		const previous = option.name;

		option.name = name;
		for (const variant of version?.variants ?? []) {
			variant.options = Object.fromEntries(
				Object.entries(variant.options).map(([key, value]) => [
					key === previous ? name : key,
					value
				])
			);
		}
	}

	function libraryValues(option: ProductOption) {
		return optionLibrary.find((item) => item.name === option.source)?.values ?? [];
	}

	/** Takes a library option for the new one, named after it until renamed. */
	function chooseSource(option: ProductOption, source: string) {
		if (option !== newOption) {
			option.source = source;
			save();

			return;
		}

		if (!option.name || option.name === option.source) option.name = source;
		option.source = source;
		option.values = [];
	}

	/** Picks a value, or unpicks it once its variants are deleted, after asking. */
	function toggleValue(option: ProductOption, value: string, picked: boolean, pending: boolean) {
		const order = libraryValues(option).map((item) => item.name);

		if (picked) {
			option.values = [...option.values, value].toSorted(
				(left, right) => order.indexOf(left) - order.indexOf(right)
			);
			if (!pending) save();

			return;
		}

		const using = version?.variants.filter((variant) => variant.options[option.name] === value);

		if (pending || !using?.length) {
			option.values = option.values.filter((item) => item !== value);
			if (!pending) save();

			return;
		}

		askDeletion({
			title: m.delete_title({ name: value }),
			description: m.option_value_delete_description(),
			alsoDeleted: using.map((variant) => variant.sku),
			remove: () => {
				option.values = option.values.filter((item) => item !== value);
				if (version) version.variants = version.variants.filter((item) => !using.includes(item));
			}
		});
	}

	/** Puts the chosen file in place of the one being replaced, keeping its type. */
	function replaceFile(file: File) {
		if (!replacing) return;

		Object.assign(replacing, {
			name: file.name,
			size: fileSize(file.size),
			added: '08/12/2026'
		});
		replacing = null;
		save();
	}

	/** Takes the file as the version's model; the API stores it and renders its preview. */
	function setModel(file: File | undefined) {
		if (!file || !version) return;

		version.model = {
			file: file.name,
			size: fileSize(file.size),
			added: '08/12/2026'
		};
		save();
	}

	function startVariant() {
		if (!product || !version) return;

		draft = blankVariant(product, version);
		recipeFrom = '';
		creating = { copy: false };
	}

	/** Prefills the dialog with the variant's options, to change before the copy exists. */
	function startDuplicating(variant: Variant) {
		duplicated = variant;
		draft = structuredClone<Variant>($state.snapshot(variant));
		copyAll = true;
		creating = { copy: true };
	}

	function updateSku() {
		if (product && version && draft) {
			draft.sku = distinctSku(
				skuOf(product, version, draft.options),
				version.variants.map((variant) => variant.sku)
			);
		}
	}

	/** Creates the variant, then opens it to fill in the rest and its recipe. */
	async function createVariant() {
		const copying = Boolean(creating?.copy);
		const source = copying ? duplicated : version?.variants.find((item) => item.sku === recipeFrom);
		const chosen = $state.snapshot(draft);

		await new Promise((resolve) => setTimeout(resolve, 600));

		if (!product || !version || !chosen) return;

		const variant = {
			...blankVariant(product, version),
			options: chosen.options,
			sku: chosen.sku
		};

		// A copy takes everything of its source when asked, a new variant only the recipe; the API then
		// calculates the costs, which the example takes from the source.
		if (source && (!copying || copyAll)) {
			const { recipe, price, weight, size, labourMinutes } = $state.snapshot(source);

			Object.assign(variant, { recipe });
			if (copying) Object.assign(variant, { price, weight, size, labourMinutes });
		}

		setTimeout(() => {
			version.variants.push(variant);
			openVariant(variant);
			creating = null;
		}, 500);
	}

	function startFile() {
		newFile = null;
		addingFile = true;
	}

	async function addFile() {
		const file = newFile;

		await new Promise((resolve) => setTimeout(resolve, 600));

		if (!version || !file) return;

		version.files.push({
			name: file.name,
			kind: fileKind,
			size: fileSize(file.size),
			added: '08/12/2026'
		});
		setTimeout(() => (addingFile = false), 500);
		save();
	}

	async function addVersion() {
		await new Promise((resolve) => setTimeout(resolve, 600));

		if (!product || !version) return;

		const number = product.versions.length + 1;
		const previous = $state.snapshot(version);

		product.versions.push({
			number,
			added: '08/12/2026',
			price: copyDetails ? previous.price : '',
			divider: previous.divider,
			description: copyDetails ? previous.description : '',
			model: copyDetails ? previous.model : null,
			files: copyDetails ? previous.files : [],
			options: copyVariants ? previous.options : [],
			variants: copyVariants ? previous.variants : []
		});
		product.current = number;
		setTimeout(() => (addingVersion = false), 500);
		save();
	}

	function askDeletion(target: NonNullable<typeof deletion>) {
		deletion = target;
		deleting = true;
	}

	async function remove() {
		const target = deletion;

		await new Promise((resolve) => setTimeout(resolve, 600));
		target?.remove();
		save();
	}

	function removeFrom<Entry>(entries: Entry[], entry: Entry) {
		return () => entries.splice(entries.indexOf(entry), 1);
	}
</script>

<svelte:head>
	<title>{title} · {m.app_name()}</title>
</svelte:head>

<header class="flex h-12 items-center gap-2 border-b px-4">
	<Sidebar.Trigger class="-ml-1" aria-label={m.nav_toggle()} />
	<Breadcrumb.Root>
		<Breadcrumb.List>
			<Breadcrumb.Item>
				<Breadcrumb.Link href={resolve('/products')}>{m.products_title()}</Breadcrumb.Link>
			</Breadcrumb.Item>
			<Breadcrumb.Separator />
			<Breadcrumb.Item>
				<Breadcrumb.Page>{title}</Breadcrumb.Page>
			</Breadcrumb.Item>
		</Breadcrumb.List>
	</Breadcrumb.Root>
	<SaveStatus {autosave} />
</header>

{#if product && version && figures}
	<main class="flex flex-col gap-8 p-6">
		<div class="flex flex-col gap-1">
			<div class="flex items-center gap-2">
				<h1 class="text-xl font-semibold tracking-tight">{title}</h1>
				<VersionSelect
					versions={product.versions.map((item) => item.number)}
					current={product.current}
					onchange={(number: number) => {
						product.current = number;
						save();
					}}
				/>
				<Button class="ml-auto" onclick={() => (addingVersion = true)}>
					<PlusIcon />{m.piece_version_add()}
				</Button>
			</div>
			{#if autosave.status === 'failed'}
				<p class="text-sm text-destructive">{m.autosave_failed_hint()}</p>
			{/if}
		</div>

		<section class="grid gap-3 sm:grid-cols-3 lg:grid-cols-5">
			{#each figures as figure (figure.label)}
				<Figure {...figure} />
			{/each}
		</section>

		<!-- A field saves when it is left or, for a choice, when it is picked; rows of a table save the same way. -->
		<form
			class="flex flex-col gap-8"
			onchange={(event) =>
				(event.target as Element).closest('[data-pending], [type=search]') ? undefined : save()}
			onsubmit={(event) => event.preventDefault()}
		>
			<!-- All but the name, collection and category belongs to the chosen version, the one on sale. -->
			<!-- Cards share the line on a large screen and stack on a small one. -->
			<div class="grid gap-8 xl:grid-cols-3">
				<Section title={m.section_price()} padded class="xl:col-span-2">
					<ProductFields
						bind:product={products[index]}
						bind:version={product.versions[versionIndex]}
						onchange={save}
						part="price"
					/>
				</Section>
				<Section title={m.section_model()} framed={Boolean(version.model)} class="xl:row-span-2">
					<FilePicker
						bind:input={modelInput}
						accept=".3mf,.step,.stp,.stl"
						label={m.replace()}
						onfile={setModel}
					/>
					{#if version.model}
						<ModelCard
							thumbnail={version.variants[0]?.photo}
							{...version.model}
							onpreview={() => (previewing = true)}
							onreplace={() => modelInput?.click()}
						/>
					{:else}
						<div class="flex flex-1">
							<FileDrop
								class="min-h-64 flex-1"
								accept=".3mf,.step,.stp,.stl"
								label={m.product_model_drop()}
								hint={m.file_formats_model()}
								onfile={setModel}
							/>
						</div>
					{/if}
				</Section>
				<Section title={m.section_information()} padded class="xl:col-span-2">
					<Field.Group class="flex-1">
						<ProductFields
							bind:product={products[index]}
							bind:version={product.versions[versionIndex]}
							onchange={save}
							fill
							part="identity"
						/>
					</Field.Group>
				</Section>
				<Section title={m.product_options()} class="xl:col-span-2">
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<Table.Head class="w-56 min-w-56">
									{m.option_source()}
								</Table.Head>
								<Table.Head class="w-56 min-w-56">
									<HintedLabel
										for="option-0-name"
										label={m.option_name()}
										hint={m.option_name_hint()}
									/>
								</Table.Head>
								<Table.Head class="min-w-64">{m.option_values()}</Table.Head>
								<Table.Head class="w-28 min-w-28">
									<span class="sr-only">{m.row_actions()}</span>
								</Table.Head>
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each version.options as option, row (option)}
								{@render optionRow(option, `option-${row}`, false)}
							{:else}
								{#if !newOption}
									<EmptyRow columns={4} icon={ListTreeIcon} label={m.product_no_option()} />
								{/if}
							{/each}
							{#if newOption}
								{@render optionRow(newOption, 'option-new', true)}
							{:else}
								<AddRow
									columns={4}
									label={m.option_add()}
									onclick={() => (newOption = { name: '', source: '', values: [] })}
								/>
							{/if}
						</Table.Body>
					</Table.Root>
				</Section>
				<Section title={m.product_files()}>
					{#snippet actions()}
						<Button variant="outline" onclick={startFile}>
							<PlusIcon />{m.product_file_add()}
						</Button>
					{/snippet}
					<FilePicker bind:input={fileInput} label={m.replace()} onfile={replaceFile} />
					{#if version.files.length}
						<!-- Compact, so it fits a third of the page: the name, then its type, size and date. -->
						<Table.Root>
							<Table.Body>
								{#each version.files as file (file)}
									<Table.Row>
										<Table.Cell>
											<span class="flex min-w-0 flex-col gap-1">
												<span class="truncate font-medium">{file.name}</span>
												<span class="flex items-center gap-2 text-xs text-muted-foreground">
													{#if file.kind}
														<Badge variant="secondary">{file.kind}</Badge>
													{:else}
														{@render toComplete()}
													{/if}
													{m.piece_file_details({ size: file.size, date: file.added })}
												</span>
											</span>
										</Table.Cell>
										<Table.Cell class="w-28">
											<RowEditActions
												pending={false}
												onremove={() =>
													askDeletion({
														title: m.delete_title({ name: file.name }),
														description: m.product_file_delete_description(),
														remove: removeFrom(version.files, file)
													})}
											>
												<IconButton label={m.download()}><DownloadIcon /></IconButton>
												<IconButton
													label={m.replace()}
													onclick={() => {
														replacing = file;
														fileInput?.click();
													}}
												>
													<FileUpIcon />
												</IconButton>
											</RowEditActions>
										</Table.Cell>
									</Table.Row>
								{/each}
							</Table.Body>
						</Table.Root>
					{:else}
						<EmptyState class="flex-1" icon={FileTextIcon} label={m.product_no_file()} />
					{/if}
				</Section>
			</div>

			<Section collapsible title={m.product_variants()}>
				{#snippet actions()}
					<SearchInput bind:value={variantView.search} />
					<Button variant="outline" onclick={startVariant}><PlusIcon />{m.variant_add()}</Button>
				{/snippet}
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head class="w-14">
								<span class="sr-only">{m.variant_photo()}</span>
							</Table.Head>
							<SortableHead view={variantView} column="sku" label={m.variant_sku()} />
							<SortableHead view={variantView} column="options" label={m.product_options()} />
							<SortableHead
								view={variantView}
								column="price"
								label={m.product_price()}
								class="w-28"
								end
							/>
							<SortableHead
								view={variantView}
								column="manufacturing"
								label={m.variant_manufacturing()}
								class="w-32"
								end
							/>
							<SortableHead
								view={variantView}
								column="direct"
								label={m.variant_margin_direct()}
								class="w-32"
								end
							/>
							<SortableHead
								view={variantView}
								column="reseller"
								label={m.variant_margin_reseller()}
								class="w-36"
								end
							/>
							<Table.Head class="w-28"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each variantView.rows as variant (variant)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) => isRowClick(event) && openVariant(variant)}
							>
								<Table.Cell>
									<Thumbnail src={variant.photo} alt={variant.sku} />
								</Table.Cell>
								<Table.Cell class="font-mono text-xs">
									<RowLink href={variantPage(variant)}>{variant.sku}</RowLink>
								</Table.Cell>
								<Table.Cell>{Object.values(variant.options).join(' · ')}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{euro.format(priceOf(variant))}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{euro.format(manufacturingOf(variant)[SHOWN_COST])}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{percent.format(marginsOf(version, variant).direct)}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{percent.format(marginsOf(version, variant).reseller)}
								</Table.Cell>
								<Table.Cell>
									<RowMenu
										warning={variantIncomplete(version, variant)
											? { label: m.to_complete(), onclick: () => openVariant(variant) }
											: undefined}
										onduplicate={() => startDuplicating(variant)}
										ondelete={() =>
											askDeletion({
												title: m.delete_title({ name: variant.sku }),
												description: m.variant_delete_description(),
												remove: removeFrom(version.variants, variant)
											})}
									/>
								</Table.Cell>
							</Table.Row>
						{:else}
							<EmptyRow columns={8} icon={LayersIcon} label={m.product_no_variant()} />
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination view={variantView} />
			</Section>
		</form>

		<p class="text-xs text-muted-foreground">{m.example_data()}</p>
	</main>
{/if}

<!-- The icon carries the warning colour; the text stays dark enough to read. -->
{#snippet toComplete()}
	<span class="inline-flex items-center gap-1 text-foreground">
		<TriangleAlertIcon class="size-3.5 text-warning" />{m.to_complete()}
	</span>
{/snippet}

<!-- An option takes its values from the library, where their SKU codes are set once for every product. -->
{#snippet optionRow(option: ProductOption, id: string, pending: boolean)}
	<Table.Row class={editableRow} data-pending={pending || undefined}>
		<Table.Cell class={requiredCell(pending)}>
			<!-- A saved option keeps its library option, unless that one was deleted and another must be chosen. -->
			{#if pending || !option.source}
				<CreatableCombobox
					id={`${id}-source`}
					label={m.option_source()}
					bind:value={() => option.source, (value) => chooseSource(option, value)}
					options={optionLibrary.map((item) => item.name)}
					placeholder={m.recipe_choose()}
					oncreate={(name: string) => optionLibrary.push({ name, kind: 'text', values: [] })}
				/>
			{:else}
				<span class="px-1">{option.source}</span>
			{/if}
		</Table.Cell>
		<Table.Cell class={requiredCell(pending)}>
			<Input
				id={`${id}-name`}
				aria-label={m.option_name()}
				bind:value={() => option.name, (name) => renameOption(option, name)}
			/>
		</Table.Cell>
		<Table.Cell class={requiredCell(pending)}>
			<ValuePicker
				id={`${id}-values`}
				label={m.option_values()}
				chosen={option.values}
				options={libraryValues(option).map((item) => item.name)}
				placeholder={m.recipe_choose()}
				ontoggle={(value: string, picked: boolean) => toggleValue(option, value, picked, pending)}
				oncreate={(name: string) =>
					libraryValues(option).push({
						name,
						code: uniqueCode(libraryValues(option), suggestedValueCode(name))
					})}
			/>
		</Table.Cell>
		<Table.Cell>
			<RowEditActions
				{pending}
				ready={Boolean(option.name.trim() && option.source && option.values.length)}
				onconfirm={confirmOption}
				oncancel={() => (newOption = null)}
				onremove={() =>
					version &&
					askDeletion({
						title: m.delete_title({ name: option.name }),
						description: m.option_delete_description(),
						alsoDeleted: version.variants.map((variant) => variant.sku),
						remove: () => {
							version.options.splice(version.options.indexOf(option), 1);
							version.variants.length = 0;
						}
					})}
			/>
		</Table.Cell>
	</Table.Row>
{/snippet}

<Dialog.Root open={creating !== null} onOpenChange={(isOpen) => !isOpen && (creating = null)}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{creating?.copy ? m.duplicate() : m.variant_add()}</Dialog.Title>
			<Dialog.Description>
				{creating?.copy ? m.duplicate_description() : m.create_essentials()}
			</Dialog.Description>
		</Dialog.Header>
		{#if draft && version}
			<Field.Group>
				<VariantFields bind:variant={draft} {version} full={false} onchange={updateSku} />
				<Field.Field>
					<HintedLabel for="variant-sku" label={m.variant_sku()} hint={m.variant_sku_hint()} />
					<ShownValue id="variant-sku" class="font-mono" value={draft.sku} invalid={taken} />
					{#if taken}<Field.Error>{m.variant_sku_taken()}</Field.Error>{/if}
				</Field.Field>
				{#if creating?.copy}
					<Field.Field orientation="horizontal">
						<Checkbox id="variant-copy-all" bind:checked={copyAll} />
						<Field.Label for="variant-copy-all">{m.variant_copy_all()}</Field.Label>
					</Field.Field>
				{:else if version.variants.length}
					<Field.Field>
						<HintedLabel for="variant-copy" label={m.variant_copy()} hint={m.variant_copy_hint()} />
						<Select.Root type="single" bind:value={recipeFrom}>
							<Select.Trigger id="variant-copy" class="w-full">
								<span class={recipeFrom ? 'font-mono' : ''}>
									{recipeFrom || m.variant_copy_none()}
								</span>
							</Select.Trigger>
							<Select.Content>
								<Select.Item value="" label={m.variant_copy_none()} />
								{#each version.variants as variant (variant)}
									<Select.Item value={variant.sku} label={variant.sku} class="font-mono" />
								{/each}
							</Select.Content>
						</Select.Root>
					</Field.Field>
				{/if}
			</Field.Group>
		{/if}
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={createVariant} disabled={taken}>{m.create()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={addingFile}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{m.product_file_add()}</Dialog.Title>
			<Dialog.Description>{m.product_file_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<Field.Field>
				<Field.Label for="file-input" required>{m.product_file()}</Field.Label>
				<FileDrop
					id="file-input"
					required
					label={m.file_drop()}
					onfile={(file: File) => (newFile = file)}
				/>
			</Field.Field>
			<Field.Field>
				<Field.Label for="file-kind" required>{m.product_file_kind()}</Field.Label>
				<CreatableCombobox
					required
					id="file-kind"
					bind:value={fileKind}
					options={fileKinds}
					placeholder={m.product_file_kind_choose()}
					oncreate={(name: string) => fileKinds.push(name)}
				/>
			</Field.Field>
		</Field.Group>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={addFile} disabled={!newFile}>{m.create()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={addingVersion}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{m.piece_version_add()}</Dialog.Title>
			<Dialog.Description>{m.product_version_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<Field.Field orientation="horizontal">
				<Checkbox id="version-copy-details" bind:checked={copyDetails} />
				<Field.Label for="version-copy-details">{m.product_version_copy_details()}</Field.Label>
			</Field.Field>
			<Field.Field orientation="horizontal">
				<Checkbox id="version-copy" bind:checked={copyVariants} />
				<Field.Label for="version-copy">{m.product_version_copy()}</Field.Label>
			</Field.Field>
		</Field.Group>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={addVersion}>{m.create()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={previewing}>
	<Dialog.Content class="sm:max-w-3xl">
		<!-- The prototype has no stored file yet: every model shows the sample of its format. -->
		{@const format = version?.model && modelFormat(version.model.file)}
		<Dialog.Header>
			<Dialog.Title>
				{product && version ? `${productName(product)} · v${version.number}` : ''}
			</Dialog.Title>
			<Dialog.Description>
				{format ? m.piece_preview_description() : m.model_no_preview()}
			</Dialog.Description>
		</Dialog.Header>
		{#if format}
			<ModelViewer
				url={asset(`samples/sample.${format}`)}
				{format}
				label={product && version ? `${productName(product)} · v${version.number}` : ''}
				class="aspect-video"
			/>
		{:else}
			<div
				class="grid aspect-video place-items-center rounded-lg border border-dashed bg-muted text-sm text-muted-foreground"
			>
				<div class="flex flex-col items-center gap-2">
					<BoxIcon class="size-6" />
					{m.model_no_preview()}
				</div>
			</div>
		{/if}
	</Dialog.Content>
</Dialog.Root>

<DeleteDialog
	bind:open={deleting}
	title={deletion?.title ?? ''}
	description={deletion?.description ?? ''}
	alsoDeleted={deletion?.alsoDeleted}
	action={remove}
/>
