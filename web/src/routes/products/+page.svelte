<script lang="ts">
	import PackageIcon from '@lucide/svelte/icons/package';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import { untrack } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import { toast } from 'svelte-sonner';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { ApiList } from '#lib/api-list.svelte.js';
	import { ApiError } from '#lib/api/errors.js';
	import { savesEnded } from '#lib/autosave.svelte.js';
	import { euros } from '#lib/format.js';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import ExpandButton from '#lib/components/ExpandButton.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import RowLink from '#lib/components/RowLink.svelte';
	import RowMenu from '#lib/components/RowMenu.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import Thumbnail from '#lib/components/Thumbnail.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { floor } from '#lib/cost.js';
	import { display } from '#lib/display.svelte.js';
	import { m } from '#lib/paraglide/messages.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';

	import { timeUnits, type Environment } from '../machines/machines.js';
	import ProductFields from './ProductFields.svelte';
	import {
		createProduct,
		deleteProduct,
		entryName,
		listAttributes,
		listEnvironments,
		listProducts,
		listVocabularies,
		photoOf,
		productForm,
		productName,
		valueNames,
		variantPage,
		type Attribute,
		type ListedProduct,
		type NewProductForm,
		type ProductVariant,
		type Vocabularies
	} from './products.js';

	const euro = euros();

	const products = new ApiList(listProducts);
	let vocabularies = $state<Vocabularies>({ categories: [], collections: [], fileTypes: [] });
	// The attributes, which name the variants' values.
	let attributes = $state<Attribute[]>([]);
	// The environments a first version can be made in; the API takes the only one by itself.
	let environments = $state<Environment[]>([]);

	const categoryOf = (product: ListedProduct) =>
		entryName(vocabularies.categories, product.category_id);
	const collectionOf = (product: ListedProduct) =>
		entryName(vocabularies.collections, product.collection_id);
	const nameOf = (product: ListedProduct) =>
		productName({
			category: categoryOf(product),
			collection: collectionOf(product),
			name: product.name ?? ''
		});

	/** The variant's price, its version's when it has none of its own. */
	const priceOf = (product: ListedProduct, variant: ProductVariant) =>
		Number(variant.price ?? product.current_version?.price);
	// A product shows the prices of its variants, or its version's without variants.
	const pricesOf = (product: ListedProduct) =>
		product.variants.length
			? product.variants.map((variant) => priceOf(product, variant))
			: product.current_version
				? [Number(product.current_version.price)]
				: [];

	const view = new TableView(() => products.items, {
		name: (product) => nameOf(product),
		version: (product) => product.current_version?.number ?? 0,
		collection: (product) => collectionOf(product),
		category: (product) => categoryOf(product),
		variants: (product) => product.variants.length,
		price: (product) => Math.min(...pricesOf(product))
	});

	// Products whose variants show under them.
	const expanded = new SvelteSet<number>();

	// What the dialog creates: a new product from its essential fields, or a copy of an existing one.
	let creating = $state<{ copy: boolean } | null>(null);
	let draft = $state<NewProductForm>(blank());
	// The names the dialog offers, which a name typed in it joins.
	let names = $state<{ categories: string[]; collections: string[] }>({
		categories: [],
		collections: []
	});
	let deletion = $state<ListedProduct | null>(null);
	let deleting = $state(false);

	const environment = $derived(environments.find((item) => item.id === draft.environment_id));
	const ready = $derived(
		Boolean(
			draft.category && draft.collection && draft.price && draft.divider && draft.labour_time
		) &&
			(environments.length <= 1 || environment !== undefined)
	);

	function blank(): NewProductForm {
		return {
			category: vocabularies.categories[0]?.name ?? '',
			collection: vocabularies.collections[0]?.name ?? '',
			name: '',
			price: '',
			divider: '2.2',
			description: '',
			labour_time: '',
			environment_id: null
		};
	}

	/** Shows why a request failed, then rejects so the action that made it shows as failed. */
	function failed(error: unknown): never {
		toast.error(ApiError.message(error));
		throw error;
	}

	/** Lists the items again, showing why the list failed without failing the action that asked for it. */
	function reload(list: ApiList<{ id: number }>) {
		return list
			.load()
			.catch(failed)
			.catch(() => {});
	}

	// Lists the products again in the background once a save ends, by this page or one left since.
	$effect(() => {
		void savesEnded();
		untrack(() => {
			void reload(products);
			Promise.all([listVocabularies(), listAttributes(), listEnvironments()]).then(
				([listed, attributesListed, environmentsListed]) => {
					vocabularies = listed;
					attributes = attributesListed;
					environments = environmentsListed;
				},
				(error: unknown) => toast.error(ApiError.message(error))
			);
		});
	});

	const productPage = (product: { id: number }) =>
		resolve('/products/[id]', { id: String(product.id) });

	function openProduct(product: { id: number }) {
		void goto(productPage(product));
	}

	function startDialog(form: NewProductForm, copy: boolean) {
		names = {
			categories: vocabularies.categories.map((entry) => entry.name),
			collections: vocabularies.collections.map((entry) => entry.name)
		};
		draft = form;
		creating = { copy };
	}

	/** Prefills the dialog with the product and its current version, so the copy can be adjusted before it exists. */
	function startDuplicating(product: ListedProduct) {
		const form = {
			...productForm(product, categoryOf(product), collectionOf(product), product.current_version),
			labour_time: product.current_version?.labour_time ?? '',
			environment_id: product.current_version?.environment_id ?? null
		};

		form.name = form.name ? m.copy_of({ name: form.name }) : m.copy();
		startDialog(form, true);
	}

	/** Creates the product with its first version, then opens it to fill in the rest. */
	async function create() {
		const created = await createProduct($state.snapshot(draft)).catch(failed);

		creating = null;
		openProduct(created);
	}

	/** Deletes the product for good, with its versions and their files, then lists what remains. */
	async function remove() {
		const target = deletion;

		if (!target) return;

		await deleteProduct(target.id).catch(failed);
		products.deleted(target.id);
		await reload(products);
	}
</script>

<svelte:head>
	<title>{m.products_title()} · {m.app_name()}</title>
</svelte:head>

<header class="flex h-12 items-center gap-2 border-b px-4">
	<Sidebar.Trigger class="-ml-1" aria-label={m.nav_toggle()} />
	<h1 class="text-sm font-medium">{m.products_title()}</h1>
</header>

<main class="flex flex-col gap-4 p-6">
	<div class="flex items-center justify-end gap-2">
		<SearchInput bind:value={view.search} />
		<Button onclick={() => startDialog(blank(), false)}><PlusIcon />{m.product_add()}</Button>
	</div>

	<div class="rounded-lg border">
		<Table.Root>
			<Table.Header>
				<Table.Row>
					<Table.Head class="w-12"><span class="sr-only">{m.product_variants()}</span></Table.Head>
					<SortableHead {view} column="name" label={m.product_name()} />
					<SortableHead {view} column="version" label={m.piece_version()} class="w-28" />
					<SortableHead {view} column="collection" label={m.product_collection()} />
					<SortableHead {view} column="category" label={m.product_category()} />
					<SortableHead {view} column="variants" label={m.product_variants()} class="w-28" end />
					<SortableHead {view} column="price" label={m.product_price()} class="w-40" end />
					<Table.Head class="w-28"><span class="sr-only">{m.row_actions()}</span></Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each view.rows as product (product.id)}
					{@const variants = product.variants}
					{@const open = expanded.has(product.id)}
					<Table.Row
						class="cursor-pointer"
						onclick={(event: MouseEvent) => isRowClick(event) && openProduct(product)}
					>
						<Table.Cell>
							{#if variants.length}
								<ExpandButton
									label={m.product_show_variants({ name: nameOf(product) })}
									bind:open={
										() => expanded.has(product.id),
										(value) => (value ? expanded.add(product.id) : expanded.delete(product.id))
									}
								/>
							{/if}
						</Table.Cell>
						<Table.Cell>
							<RowLink href={productPage(product)}>{nameOf(product)}</RowLink>
						</Table.Cell>
						<Table.Cell>
							{#if product.current_version}
								<Badge variant="secondary">v{product.current_version.number}</Badge>
							{/if}
						</Table.Cell>
						<Table.Cell>{collectionOf(product)}</Table.Cell>
						<Table.Cell>{categoryOf(product)}</Table.Cell>
						<Table.Cell class="text-right tabular-nums">{variants.length}</Table.Cell>
						<Table.Cell class="text-right tabular-nums">
							{floor(pricesOf(product), euro)}
						</Table.Cell>
						<Table.Cell>
							<RowMenu
								onduplicate={() => startDuplicating(product)}
								ondelete={() => {
									deletion = product;
									deleting = true;
								}}
							/>
						</Table.Cell>
					</Table.Row>
					{#if open}
						{#each variants as variant (variant.id)}
							{@const page = variantPage(product.id, variant)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) => isRowClick(event) && goto(page)}
							>
								<Table.Cell></Table.Cell>
								<Table.Cell colspan={4}>
									<span class="flex items-center gap-3">
										<Thumbnail src={photoOf(variant)} alt={variant.sku} class="size-7" />
										<span class="font-mono text-xs">
											<RowLink href={page}>{variant.sku}</RowLink>
										</span>
										<span class="text-muted-foreground">
											{valueNames(variant, attributes).join(' · ')}
										</span>
									</span>
								</Table.Cell>
								<Table.Cell></Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{euro.format(priceOf(product, variant))}
								</Table.Cell>
								<Table.Cell></Table.Cell>
							</Table.Row>
						{/each}
					{/if}
				{:else}
					<EmptyRow columns={8} icon={PackageIcon} label={m.product_none()} />
				{/each}
			</Table.Body>
		</Table.Root>
		<TablePagination {view} />
	</div>
</main>

<Dialog.Root open={creating !== null} onOpenChange={(isOpen) => !isOpen && (creating = null)}>
	<Dialog.Content class="sm:max-w-2xl">
		<Dialog.Header>
			<Dialog.Title>{creating?.copy ? m.duplicate() : m.product_add()}</Dialog.Title>
			<Dialog.Description>
				{creating?.copy ? m.duplicate_description() : m.create_essentials()}
			</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<ProductFields
				bind:form={draft}
				categories={names.categories}
				collections={names.collections}
				onchange={() => {}}
			/>
			<!-- Where and how long the first version's variants take to make. -->
			<div class="grid items-start gap-4 sm:grid-cols-3">
				<Field.Field>
					<Field.Label for="product-labour-time" required hint={m.product_labour_time_hint()}>
						{m.product_labour_time()}
					</Field.Label>
					<QuantityInput
						id="product-labour-time"
						required
						bind:value={draft.labour_time}
						preferred={display.duration_unit}
						units={timeUnits()}
					/>
				</Field.Field>
				{#if environments.length > 1}
					<Field.Field class="sm:col-span-2">
						<Field.Label for="product-environment" required hint={m.product_environment_hint()}>
							{m.product_environment()}
						</Field.Label>
						<Select.Root
							type="single"
							value={draft.environment_id === null ? '' : String(draft.environment_id)}
							onValueChange={(picked) => (draft.environment_id = Number(picked))}
						>
							<Select.Trigger id="product-environment" aria-required="true" class="w-full">
								{environment?.name ?? m.recipe_choose()}
							</Select.Trigger>
							<Select.Content>
								{#each environments as item (item.id)}
									<Select.Item value={String(item.id)} label={item.name} />
								{/each}
							</Select.Content>
						</Select.Root>
					</Field.Field>
				{/if}
			</div>
		</Field.Group>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={create} disabled={!ready}>{m.create()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<DeleteDialog
	bind:open={deleting}
	title={m.delete_title({ name: deletion ? nameOf(deletion) : '' })}
	description={m.product_delete_description()}
	action={remove}
/>
