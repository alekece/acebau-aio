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
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { floor } from '#lib/cost.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';

	import { marginsOf, standIns, type ProductVersion, type Variant } from './example.svelte.js';
	import ProductFields from './ProductFields.svelte';
	import {
		createProduct,
		deleteProduct,
		entryName,
		listProducts,
		listVocabularies,
		productForm,
		productName,
		type ListedProduct,
		type ProductForm,
		type Vocabularies
	} from './products.js';

	const euro = euros();
	const percent = new Intl.NumberFormat(getLocale(), {
		style: 'percent',
		maximumFractionDigits: 1
	});

	const products = new ApiList(listProducts);
	let vocabularies = $state<Vocabularies>({ categories: [], collections: [], fileTypes: [] });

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

	/** The current version as its stand-in holds it, with the variants the API does not serve yet. */
	function versionOf(product: ListedProduct): ProductVersion | undefined {
		const number = product.current_version?.number;

		return standIns[product.id]?.versions.find((version) => version.number === number);
	}

	function variantsOf(product: ListedProduct) {
		return versionOf(product)?.variants ?? [];
	}

	// Figures the API calculates; a product shows the range of its variants'.
	const priceOf = (product: ListedProduct, variant: Variant) =>
		Number(variant.price || product.current_version?.price);
	const figures = {
		price: (product: ListedProduct) =>
			variantsOf(product).length
				? variantsOf(product).map((variant) => priceOf(product, variant))
				: product.current_version
					? [Number(product.current_version.price)]
					: [],
		direct: (product: ListedProduct) => {
			const version = versionOf(product);

			return version ? version.variants.map((variant) => marginsOf(version, variant).direct) : [];
		},
		reseller: (product: ListedProduct) => {
			const version = versionOf(product);

			return version ? version.variants.map((variant) => marginsOf(version, variant).reseller) : [];
		}
	};
	// Shown on wide screens only, where the table has room for them.
	const wide = 'hidden xl:table-cell';

	const view = new TableView(() => products.items, {
		name: (product) => nameOf(product),
		version: (product) => product.current_version?.number ?? 0,
		collection: (product) => collectionOf(product),
		category: (product) => categoryOf(product),
		variants: (product) => variantsOf(product).length,
		price: (product) => Math.min(...figures.price(product)),
		direct: (product) => Math.min(...figures.direct(product)),
		reseller: (product) => Math.min(...figures.reseller(product))
	});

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
	let deletion = $state<ListedProduct | null>(null);
	let deleting = $state(false);

	const ready = $derived(
		Boolean(draft.category && draft.collection && draft.price && draft.divider)
	);

	function blank(): ProductForm {
		return {
			category: vocabularies.categories[0]?.name ?? '',
			collection: vocabularies.collections[0]?.name ?? '',
			name: '',
			price: '',
			divider: '2.2',
			description: ''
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
			listVocabularies().then(
				(listed) => (vocabularies = listed),
				(error: unknown) => toast.error(ApiError.message(error))
			);
		});
	});

	const productPage = (product: { id: number }) =>
		resolve('/products/[id]', { id: String(product.id) });
	const variantPage = (product: ListedProduct, variant: Variant) =>
		resolve('/products/[id]/[sku]', { id: String(product.id), sku: variant.sku });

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
					<SortableHead
						{view}
						column="direct"
						label={m.variant_margin_direct()}
						class="w-36 {wide}"
						end
					/>
					<SortableHead
						{view}
						column="reseller"
						label={m.variant_margin_reseller()}
						class="w-36 {wide}"
						end
					/>
					<Table.Head class="w-28"><span class="sr-only">{m.row_actions()}</span></Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each view.rows as product (product.id)}
					{@const version = versionOf(product)}
					{@const variants = version?.variants ?? []}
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
							{floor(figures.price(product), euro)}
						</Table.Cell>
						<Table.Cell class="text-right tabular-nums {wide}">
							{floor(figures.direct(product), percent)}
						</Table.Cell>
						<Table.Cell class="text-right tabular-nums {wide}">
							{floor(figures.reseller(product), percent)}
						</Table.Cell>
						<Table.Cell>
							<RowMenu
								warning={product.category_id === null || product.collection_id === null
									? { label: m.to_complete(), onclick: () => openProduct(product) }
									: undefined}
								onduplicate={() => startDuplicating(product)}
								ondelete={() => {
									deletion = product;
									deleting = true;
								}}
							/>
						</Table.Cell>
					</Table.Row>
					{#if open && version}
						{#each variants as variant (variant)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) =>
									isRowClick(event) && goto(variantPage(product, variant))}
							>
								<Table.Cell></Table.Cell>
								<Table.Cell colspan={4}>
									<span class="flex items-center gap-3">
										<Thumbnail src={variant.photo} alt={variant.sku} class="size-7" />
										<span class="font-mono text-xs">
											<RowLink href={variantPage(product, variant)}>{variant.sku}</RowLink>
										</span>
										<span class="text-muted-foreground">
											{Object.values(variant.options).join(' · ')}
										</span>
									</span>
								</Table.Cell>
								<Table.Cell></Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{euro.format(priceOf(product, variant))}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums {wide}">
									{percent.format(marginsOf(version, variant).direct)}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums {wide}">
									{percent.format(marginsOf(version, variant).reseller)}
								</Table.Cell>
								<Table.Cell></Table.Cell>
							</Table.Row>
						{/each}
					{/if}
				{:else}
					<EmptyRow columns={10} icon={PackageIcon} label={m.product_none()} />
				{/each}
			</Table.Body>
		</Table.Root>
		<TablePagination {view} />
	</div>

	<p class="text-xs text-muted-foreground">{m.example_data()}</p>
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
