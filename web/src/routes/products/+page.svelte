<script lang="ts">
	import PlusIcon from '@lucide/svelte/icons/plus';
	import { SvelteSet } from 'svelte/reactivity';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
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

	import {
		collections,
		currentVersion,
		marginsOf,
		productCategories,
		productIncomplete,
		productName,
		products,
		makeSkus,
		slugOf,
		nameCode,
		type Product,
		type ProductVersion,
		type Variant
	} from './example.svelte.js';
	import ProductFields from './ProductFields.svelte';

	const euro = new Intl.NumberFormat(getLocale(), { style: 'currency', currency: 'EUR' });
	const percent = new Intl.NumberFormat(getLocale(), {
		style: 'percent',
		maximumFractionDigits: 1
	});

	// Figures the API calculates; a product shows the range of its variants'.
	const priceOf = (version: ProductVersion, variant: Variant) =>
		Number(variant.price || version.price);
	const figures = {
		price: (version: ProductVersion) =>
			version.variants.length
				? version.variants.map((variant) => priceOf(version, variant))
				: [Number(version.price)],
		direct: (version: ProductVersion) =>
			version.variants.map((variant) => marginsOf(version, variant).direct),
		reseller: (version: ProductVersion) =>
			version.variants.map((variant) => marginsOf(version, variant).reseller)
	};
	// Shown on wide screens only, where the table has room for them.
	const wide = 'hidden xl:table-cell';

	const view = new TableView(() => products, {
		name: (product) => productName(product),
		version: (product) => product.current,
		collection: (product) => product.collection,
		category: (product) => product.category,
		variants: (product) => currentVersion(product).variants.length,
		price: (product) => Math.min(...figures.price(currentVersion(product))),
		direct: (product) => Math.min(...figures.direct(currentVersion(product))),
		reseller: (product) => Math.min(...figures.reseller(currentVersion(product)))
	});

	// Products whose variants show under them.
	const expanded = new SvelteSet<Product>();

	// What the dialog creates: a new product from its essential fields, or a copy of an existing one.
	let creating = $state<{ copy: boolean } | null>(null);
	let draft = $state<Product>(blank());
	let deletion = $state<Product | null>(null);
	let deleting = $state(false);

	function blank(): Product {
		return {
			slug: '',
			category: productCategories[0].name,
			collection: collections[0].name,
			name: '',
			code: '',
			current: 1,
			versions: [
				{
					number: 1,
					added: '08/12/2026',
					price: '',
					divider: '2.2',
					description: '',
					model: null,
					files: [],
					options: [],
					variants: []
				}
			]
		};
	}

	const productPage = (product: Product) => resolve('/products/[slug]', { slug: product.slug });
	const variantPage = (product: Product, variant: Variant) =>
		resolve('/products/[slug]/[sku]', { slug: product.slug, sku: variant.sku });

	function openProduct(product: Product) {
		void goto(productPage(product));
	}

	function startCreating() {
		draft = blank();
		creating = { copy: false };
	}

	/** Prefills the dialog with the product, so the copy can be adjusted or cancelled before it exists. */
	function startDuplicating(product: Product) {
		const copy = structuredClone<Product>($state.snapshot(product));

		copy.name = copy.name ? m.copy_of({ name: copy.name }) : m.copy();
		copy.code = nameCode(copy);
		makeSkus(copy);

		draft = copy;
		creating = { copy: true };
	}

	/** Creates the product, then opens it to fill in the rest. */
	async function create() {
		const product = $state.snapshot(draft);
		const base = slugOf(product);
		let slug = base;

		for (let suffix = 2; products.some((item) => item.slug === slug); suffix += 1) {
			slug = `${base}-${suffix}`;
		}

		product.slug = slug;
		product.code = nameCode(product);
		// A copy's SKUs follow the name given in the dialog.
		makeSkus(product);

		await new Promise((resolve) => setTimeout(resolve, 600));
		setTimeout(() => {
			products.push(product);
			openProduct(product);
			creating = null;
		}, 500);
	}

	async function remove() {
		const target = deletion;

		await new Promise((resolve) => setTimeout(resolve, 600));

		if (target) products.splice(products.indexOf(target), 1);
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
		<Button onclick={startCreating}><PlusIcon />{m.product_add()}</Button>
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
				{#each view.rows as product (product)}
					{@const version = currentVersion(product)}
					{@const variants = version.variants}
					{@const open = expanded.has(product)}
					<Table.Row
						class="cursor-pointer"
						onclick={(event: MouseEvent) => isRowClick(event) && openProduct(product)}
					>
						<Table.Cell>
							{#if variants.length}
								<ExpandButton
									label={m.product_show_variants({ name: productName(product) })}
									bind:open={
										() => expanded.has(product),
										(value) => (value ? expanded.add(product) : expanded.delete(product))
									}
								/>
							{/if}
						</Table.Cell>
						<Table.Cell>
							<RowLink href={productPage(product)}>{productName(product)}</RowLink>
						</Table.Cell>
						<Table.Cell><Badge variant="secondary">v{product.current}</Badge></Table.Cell>
						<Table.Cell>{product.collection}</Table.Cell>
						<Table.Cell>{product.category}</Table.Cell>
						<Table.Cell class="text-right tabular-nums">{variants.length}</Table.Cell>
						<Table.Cell class="text-right tabular-nums">
							{floor(figures.price(version), euro)}
						</Table.Cell>
						<Table.Cell class="text-right tabular-nums {wide}">
							{floor(figures.direct(version), percent)}
						</Table.Cell>
						<Table.Cell class="text-right tabular-nums {wide}">
							{floor(figures.reseller(version), percent)}
						</Table.Cell>
						<Table.Cell>
							<RowMenu
								warning={productIncomplete(product)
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
					{#if open}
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
									{euro.format(priceOf(version, variant))}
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
			<ProductFields bind:product={draft} bind:version={draft.versions[0]} onchange={() => {}} />
		</Field.Group>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={create}>{m.create()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<DeleteDialog
	bind:open={deleting}
	title={m.delete_title({ name: deletion ? productName(deletion) : '' })}
	description={m.product_delete_description()}
	action={remove}
/>
