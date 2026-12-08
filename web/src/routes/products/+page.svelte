<script lang="ts">
	import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import { SvelteSet } from 'svelte/reactivity';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import CostRange from '#lib/components/CostRange.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import RowMenu from '#lib/components/RowMenu.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';

	import {
		collections,
		currentVersion,
		productCategories,
		products,
		slugOf,
		type Product,
		type Variant
	} from './example.svelte.js';
	import ProductFields from './ProductFields.svelte';

	const euro = new Intl.NumberFormat(getLocale(), { style: 'currency', currency: 'EUR' });

	const view = new TableView(() => products, {
		name: (product) => product.name,
		collection: (product) => product.collection,
		category: (product) => product.category,
		variants: (product) => currentVersion(product).variants.length,
		price: (product) => Number(product.price)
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
			name: '',
			collection: collections[0],
			category: productCategories[0],
			description: '',
			files: [],
			price: '',
			divider: '2.2',
			resellerPrice: 0,
			current: 1,
			versions: [{ number: 1, added: '08/12/2026', options: [], variants: [] }]
		};
	}

	function openProduct(product: Product) {
		void goto(resolve('/products/[slug]', { slug: product.slug }));
	}

	function openVariant(product: Product, variant: Variant) {
		void goto(resolve('/products/[slug]/[sku]', { slug: product.slug, sku: variant.sku }));
	}

	function startCreating() {
		draft = blank();
		creating = { copy: false };
	}

	/** Prefills the dialog with the product, so the copy can be adjusted or cancelled before it exists. */
	function startDuplicating(product: Product) {
		const copy = structuredClone<Product>($state.snapshot(product));

		copy.name = m.copy_of({ name: copy.name });
		for (const version of copy.versions) {
			for (const variant of version.variants) variant.sku = `${variant.sku}-COPIE`;
		}

		draft = copy;
		creating = { copy: true };
	}

	/** Creates the product, then opens it to fill in the rest. */
	async function create() {
		const product = $state.snapshot(draft);
		const base = slugOf(product.name);
		let slug = base;

		for (let suffix = 2; products.some((item) => item.slug === slug); suffix += 1) {
			slug = `${base}-${suffix}`;
		}

		product.slug = slug;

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
					<SortableHead {view} column="collection" label={m.product_collection()} />
					<SortableHead {view} column="category" label={m.product_category()} />
					<SortableHead {view} column="variants" label={m.product_variants()} class="w-28" end />
					<SortableHead {view} column="price" label={m.product_price()} class="w-32" end />
					<Table.Head class="w-32 text-right">{m.variant_manufacturing()}</Table.Head>
					<Table.Head class="w-28"><span class="sr-only">{m.row_actions()}</span></Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each view.rows as product (product)}
					{@const variants = currentVersion(product).variants}
					{@const open = expanded.has(product)}
					<Table.Row
						class="cursor-pointer"
						onclick={(event: MouseEvent) => isRowClick(event) && openProduct(product)}
					>
						<Table.Cell>
							<Button
								variant="ghost"
								size="icon-sm"
								class="text-muted-foreground"
								disabled={!variants.length}
								aria-expanded={open}
								aria-label={m.product_show_variants({ name: product.name })}
								onclick={() => (open ? expanded.delete(product) : expanded.add(product))}
							>
								<ChevronRightIcon class="transition-transform {open ? 'rotate-90' : ''}" />
							</Button>
						</Table.Cell>
						<Table.Cell class="font-medium">{product.name}</Table.Cell>
						<Table.Cell>{product.collection}</Table.Cell>
						<Table.Cell>{product.category}</Table.Cell>
						<Table.Cell class="text-right tabular-nums">{variants.length}</Table.Cell>
						<Table.Cell class="text-right tabular-nums">
							{euro.format(Number(product.price))}
						</Table.Cell>
						<Table.Cell></Table.Cell>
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
						{#each variants as variant (variant)}
							<Table.Row
								class="cursor-pointer bg-muted/30"
								onclick={(event: MouseEvent) => isRowClick(event) && openVariant(product, variant)}
							>
								<Table.Cell></Table.Cell>
								<Table.Cell colspan={3}>
									<span class="font-mono text-sm">{variant.sku}</span>
									<span class="ml-2 text-muted-foreground">
										{Object.values(variant.options).join(' · ')}
									</span>
								</Table.Cell>
								<Table.Cell></Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{euro.format(Number(variant.price || product.price))}
								</Table.Cell>
								<Table.Cell class="text-right"><CostRange {...variant.manufacturing} /></Table.Cell>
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
	<Dialog.Content class="max-h-[90vh] overflow-y-auto sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{creating?.copy ? m.duplicate() : m.product_add()}</Dialog.Title>
			<Dialog.Description>
				{creating?.copy ? m.duplicate_description() : m.create_essentials()}
			</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<ProductFields bind:product={draft} full={false} onchange={() => {}} />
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
	title={m.delete_title({ name: deletion?.name ?? '' })}
	description={m.product_delete_description()}
	action={remove}
/>
