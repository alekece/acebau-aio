<script lang="ts">
	import PackageIcon from '@lucide/svelte/icons/package';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import { untrack } from 'svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import { toast } from 'svelte-sonner';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { ApiList } from '#lib/api-list.svelte.js';
	import { api } from '#lib/api/client.js';
	import { ApiError } from '#lib/api/errors.js';
	import { savesEnded } from '#lib/autosave.svelte.js';
	import { AtelierStock, availableColumn, availableText } from '#lib/atelier-stock.svelte.js';
	import AtelierActions from '#lib/components/AtelierActions.svelte';
	import StockEnvironment from '#lib/components/StockEnvironment.svelte';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import DeletionDialog from '#lib/components/DeletionDialog.svelte';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import ExpandButton from '#lib/components/ExpandButton.svelte';
	import RowLink from '#lib/components/RowLink.svelte';
	import Hint from '#lib/components/Hint.svelte';
	import RowMenu from '#lib/components/RowMenu.svelte';
	import ListControls from '#lib/components/ListControls.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import Thumbnail from '#lib/components/Thumbnail.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import PageHeader from '#lib/components/PageHeader.svelte';
	import * as Table from '#lib/components/ui/table/index.js';
	import type { Deletion } from '#lib/deletion.js';
	import FigureValue from './FigureValue.svelte';
	import MarginCells from './MarginCells.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';

	import type { Environment } from '../machines/machines.js';
	import ProductFields from './ProductFields.svelte';
	import {
		createProduct,
		deleteProduct,
		entryName,
		listAttributes,
		listEnvironments,
		listProducts,
		marginTarget,
		listVocabularies,
		photoOf,
		productForm,
		priceKey,
		productName,
		valueNames,
		variantPage,
		type Attribute,
		type ListedProduct,
		type ProductForm,
		type Vocabularies
	} from './products.js';

	const products = new ApiList(listProducts);
	let vocabularies = $state<Vocabularies>({ categories: [], collections: [] });
	// The attributes, which name the variants' values.
	let attributes = $state<Attribute[]>([]);
	// The environments a first version can be made in; the API takes the only one by itself.
	let environments = $state<Environment[]>([]);

	const stock = new AtelierStock(
		() => 'products',
		() => environments
	);
	const balanceOf = (product: ListedProduct) => stock.groups.get('product:' + product.id);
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

	const filters = $derived({ collection: m.product_collection(), category: m.product_category() });
	const optional = $derived({
		version: m.piece_version(),
		...filters,
		variants: m.product_variants(),
		available: m.stock_available(),
		price: m.product_price(),
		direct: m.variant_margin_direct(),
		reseller: m.variant_margin_reseller()
	});
	const view = new TableView(() => products.items, {
		name: (product) => nameOf(product),
		version: (product) => product.current_version?.number ?? 0,
		collection: (product) => collectionOf(product),
		category: (product) => categoryOf(product),
		variants: (product) => product.figures?.active_variants ?? 0,
		available: availableColumn(balanceOf),
		price: (product) => priceKey(product.figures?.price?.lowest),
		direct: (product) => priceKey(product.figures?.direct_margin?.lowest?.rate),
		reseller: (product) => priceKey(product.figures?.reseller_margin?.lowest?.rate)
	});
	view.rememberHiddenColumns(
		'products',
		untrack(() => Object.keys(optional))
	);

	// The variant name spans the descriptive columns, before the aligned figures.
	const variantNameColumns = $derived(
		1 +
			['version', 'collection', 'category', 'variants'].filter((key) => !view.hidden.has(key))
				.length
	);
	// The expansion, name and action columns are always present.
	const visibleColumns = $derived(3 + Object.keys(optional).length - view.hidden.size);

	// Products whose variants show under them.
	const expanded = new SvelteSet<number>();

	// What the dialog creates: a new product from its essential fields, or a copy of an existing one.
	let creating = $state<{ copy: boolean } | null>(null);
	let draft = $state<ProductForm>(blank());
	// The names the dialog offers, which a name typed in it joins.
	let names = $state<{ categories: string[]; collections: string[] }>({
		categories: [],
		collections: []
	});
	let confirmation = $state<Deletion>();
	let confirming = $state(false);

	const ready = $derived(
		Boolean(draft.category && draft.collection && draft.divider && draft.labour_time) &&
			(environments.length <= 1 || environments.some((item) => item.id === draft.environment_id))
	);

	function blank(): ProductForm {
		return {
			category: vocabularies.categories[0]?.name ?? '',
			collection: vocabularies.collections[0]?.name ?? '',
			name: '',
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

	function startDialog(form: ProductForm, copy: boolean) {
		names = {
			categories: vocabularies.categories.map((entry) => entry.name),
			collections: vocabularies.collections.map((entry) => entry.name)
		};
		draft = form;
		creating = { copy };
	}

	/** Prefills the dialog with the product and its current version, so the copy can be adjusted before it exists. */
	function startDuplicating(product: ListedProduct) {
		const form = productForm(
			product,
			categoryOf(product),
			collectionOf(product),
			product.current_version
		);

		form.name = form.name ? m.copy_of({ name: form.name }) : m.copy();
		startDialog(form, true);
	}

	/** Creates the product with its first version, then opens it to fill in the rest. */
	async function create() {
		const created = await createProduct($state.snapshot(draft)).catch(failed);

		creating = null;
		openProduct(created);
	}

	/** Opens the shared confirmation for the product, which lists what deleting it touches. */
	function confirmDeletion(product: ListedProduct) {
		const path = { product_id: product.id };

		confirmation = {
			title: m.delete_title({ name: nameOf(product) }),
			impact: () =>
				ApiError.unwrap(
					api.GET('/api/products/{product_id}/deletion-impact', { params: { path } })
				),
			action: async () => {
				await deleteProduct(product.id).catch(failed);
				products.deleted(product.id);
				await reload(products);
			}
		};
		confirming = true;
	}

	let searchInput = $state<{ clear: () => void }>();

	function clear() {
		view.resetFilters();
		searchInput?.clear();
	}
</script>

<svelte:head>
	<title>{m.products_title()} · {m.app_name()}</title>
</svelte:head>

<PageHeader>
	<h1 class="text-sm font-medium">{m.products_title()}</h1>
</PageHeader>

<div class="flex flex-col gap-4 p-4 md:p-6">
	<div class="flex flex-wrap items-center gap-2">
		<SearchInput bind:value={view.search} bind:this={searchInput} />
		<ListControls {view} columns={optional} {filters} />
		<StockEnvironment {environments} label={m.atelier_stock_environment()} />
		<Button class="ml-auto" onclick={() => startDialog(blank(), false)}>
			<PlusIcon />{m.product_add()}
		</Button>
	</div>

	<div class="rounded-lg border">
		<Table.Root class="[&_td]:px-2 [&_th]:px-2">
			<Table.Header>
				<Table.Row>
					<Table.Head class="w-12"><span class="sr-only">{m.product_variants()}</span></Table.Head>
					<SortableHead {view} column="name" label={m.product_name()} />
					<SortableHead {view} column="version" label={m.piece_version()} />
					<SortableHead {view} column="collection" label={m.product_collection()} />
					<SortableHead {view} column="category" label={m.product_category()} />
					<SortableHead {view} column="variants" label={m.product_variants()} end />
					<SortableHead {view} column="available" label={m.stock_available()} end />
					<SortableHead {view} column="price" label={m.product_price()} end />
					<SortableHead
						{view}
						column="direct"
						label={m.variant_margin_direct()}
						hint={marginTarget('direct')}
						end
					/>
					<SortableHead
						{view}
						column="reseller"
						label={m.variant_margin_reseller()}
						hint={marginTarget('reseller')}
						end
					/>
					<Table.Head class="row-actions text-right lg:w-24">
						<span class="max-lg:sr-only">{m.row_actions()}</span>
					</Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each view.rows as product (product.id)}
					{const variants = $derived(product.variants)}
					{const open = $derived(expanded.has(product.id))}
					<Table.Row
						class="cursor-pointer"
						data-state={open ? 'selected' : undefined}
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
							<span
								class="inline-flex max-w-72 min-w-32 items-center gap-1.5 wrap-anywhere whitespace-normal"
							>
								<RowLink href={productPage(product)}>{nameOf(product)}</RowLink>
								{#if product.figures?.complete === false}<Hint
										problem
										hint={m.figure_incomplete()}
									/>{/if}
							</span>
						</Table.Cell>
						{#if !view.hidden.has('version')}
							<Table.Cell>
								{#if product.current_version}
									<Badge variant="secondary">v{product.current_version.number}</Badge>
								{/if}
							</Table.Cell>
						{/if}
						{#if !view.hidden.has('collection')}
							<Table.Cell>
								{collectionOf(product)}
							</Table.Cell>
						{/if}
						{#if !view.hidden.has('category')}
							<Table.Cell>{categoryOf(product)}</Table.Cell>
						{/if}
						{#if !view.hidden.has('variants')}
							<Table.Cell class="text-right tabular-nums">
								{product.figures?.active_variants ?? 0}
							</Table.Cell>
						{/if}
						{#if !view.hidden.has('available')}
							<Table.Cell class="text-right tabular-nums">
								{availableText(balanceOf(product))}
							</Table.Cell>
						{/if}
						{#if !view.hidden.has('price')}
							<Table.Cell class="text-right tabular-nums">
								<FigureValue
									value={product.figures?.price}
									lowestOnly
									unpriced={product.figures?.unpriced_variants}
								/>
							</Table.Cell>
						{/if}
						<MarginCells figures={product.figures} list hidden={view.hidden} />
						<AtelierActions {stock} row={balanceOf(product)}>
							<RowMenu
								onduplicate={() => startDuplicating(product)}
								ondelete={() => confirmDeletion(product)}
							/>
						</AtelierActions>
					</Table.Row>
					{#if open}
						{#each variants as variant (variant.id)}
							{const page = $derived(variantPage(product.id, variant))}
							{const balance = $derived(stock.items.get(variant.id))}
							{const figures = $derived(
								product.figures?.variants.find((item) => item.product_variant_id === variant.id)
							)}
							<Table.Row
								class="cursor-pointer bg-muted/30"
								onclick={(event: MouseEvent) => isRowClick(event) && goto(page)}
							>
								<Table.Cell></Table.Cell>
								<Table.Cell colspan={variantNameColumns}>
									<span class="flex flex-wrap items-center gap-3 wrap-anywhere whitespace-normal">
										<Thumbnail src={photoOf(variant)} alt={variant.sku} class="size-7" />
										<span class="font-mono text-xs">
											<RowLink href={page}>{variant.sku}</RowLink>
										</span>
										<span class="text-muted-foreground">
											{valueNames(variant, attributes).join(' · ')}
										</span>
									</span>
								</Table.Cell>
								{#if !view.hidden.has('available')}
									<Table.Cell class="text-right tabular-nums">{availableText(balance)}</Table.Cell>
								{/if}
								{#if !view.hidden.has('price')}
									<Table.Cell class="text-right tabular-nums">
										<FigureValue value={figures?.price} />
									</Table.Cell>
								{/if}
								<MarginCells {figures} list hidden={view.hidden} />
								<AtelierActions {stock} row={balance} />
							</Table.Row>
						{/each}
					{/if}
				{:else}
					<EmptyRow
						columns={visibleColumns}
						filtered={Boolean(Object.keys(view.filters).length)}
						icon={PackageIcon}
						label={m.product_none()}
						onclear={products.items.length ? clear : undefined}
					/>
				{/each}
			</Table.Body>
		</Table.Root>
		<TablePagination {view} list="products" />
	</div>
</div>

<Dialog.Root open={creating !== null} onOpenChange={(isOpen) => !isOpen && (creating = null)}>
	<Dialog.Content class="sm:max-w-2xl">
		<Dialog.Header>
			<Dialog.Title>{creating?.copy ? m.duplicate() : m.product_add()}</Dialog.Title>
			<Dialog.Description>
				{creating?.copy ? m.duplicate_description() : m.create_essentials()}
			</Dialog.Description>
		</Dialog.Header>
		<Dialog.Body>
			<Field.Group>
				<ProductFields
					bind:form={draft}
					categories={names.categories}
					collections={names.collections}
					{environments}
					onchange={() => {}}
				/>
			</Field.Group>
		</Dialog.Body>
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

{#if confirmation}
	<DeletionDialog bind:open={confirming} {...confirmation} />
{/if}
