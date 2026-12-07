<script lang="ts">
	import PlusIcon from '@lucide/svelte/icons/plus';
	import { toast } from 'svelte-sonner';

	import { resolve } from '$app/paths';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import CostRange from '#lib/components/CostRange.svelte';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import DetailSheet from '#lib/components/DetailSheet.svelte';
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import RowActions from '#lib/components/RowActions.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { TableView } from '#lib/table-view.svelte.js';

	import { currentVersion, products, type Product } from './example.js';

	const euro = new Intl.NumberFormat(getLocale(), { style: 'currency', currency: 'EUR' });
	const percent = new Intl.NumberFormat(getLocale(), {
		style: 'percent',
		maximumFractionDigits: 1
	});

	let collections = $state(['Ondra', 'Vela']);
	let categories = $state(['Lampe', 'Suspension', 'Applique']);
	let opened = $state<Product | null>(null);
	let editing = $state<boolean | null>(null);
	let deletion = $state<Product | null>(null);
	let deleting = $state(false);
	let draft = $state({ collection: 'Ondra', category: 'Lampe' });

	const view = new TableView(() => products, {
		name: (product) => product.name,
		collection: (product) => product.collection,
		category: (product) => product.category,
		version: (product) => product.current,
		variants: (product) => currentVersion(product).variants.length,
		price: (product) => product.price
	});

	async function save() {
		await new Promise((resolve) => setTimeout(resolve, 800));
		toast.success(m.product_saved());
		setTimeout(() => (editing = null), 700);
	}

	async function remove() {
		await new Promise((resolve) => setTimeout(resolve, 800));
		toast.success(m.product_deleted());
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
		<Button onclick={() => (editing = false)}><PlusIcon />{m.product_add()}</Button>
	</div>

	<div class="rounded-lg border">
		<Table.Root>
			<Table.Header>
				<Table.Row>
					<SortableHead {view} column="name" label={m.product_name()} />
					<SortableHead {view} column="collection" label={m.product_collection()} />
					<SortableHead {view} column="category" label={m.product_category()} />
					<SortableHead {view} column="version" label={m.piece_version()} class="w-28" />
					<SortableHead {view} column="variants" label={m.product_variants()} class="w-28" end />
					<SortableHead {view} column="price" label={m.product_price()} class="w-32" end />
					<Table.Head class="w-36"><span class="sr-only">{m.row_actions()}</span></Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each view.rows as product (product.slug)}
					<Table.Row class="cursor-pointer" onclick={() => (opened = product)}>
						<Table.Cell>
							<Button
								variant="link"
								class="h-auto p-0 font-medium text-foreground hover:no-underline"
								onclick={() => (opened = product)}
							>
								{product.name}
							</Button>
						</Table.Cell>
						<Table.Cell>{product.collection}</Table.Cell>
						<Table.Cell>{product.category}</Table.Cell>
						<Table.Cell><Badge variant="secondary">v{product.current}</Badge></Table.Cell>
						<Table.Cell class="text-right tabular-nums">
							{currentVersion(product).variants.length}
						</Table.Cell>
						<Table.Cell class="text-right tabular-nums">{euro.format(product.price)}</Table.Cell>
						<Table.Cell onclick={(event: MouseEvent) => event.stopPropagation()}>
							<RowActions
								href={resolve('/products/[slug]', { slug: product.slug })}
								onedit={() => (editing = true)}
								ondelete={() => {
									deletion = product;
									deleting = true;
								}}
							/>
						</Table.Cell>
					</Table.Row>
				{/each}
			</Table.Body>
		</Table.Root>
		<TablePagination {view} />
	</div>

	<p class="text-xs text-muted-foreground">{m.example_data()}</p>
</main>

<DetailSheet
	open={opened !== null}
	title={opened?.name ?? ''}
	description={opened ? `${opened.collection} · ${opened.category}` : undefined}
	onclose={() => (opened = null)}
>
	{#if opened}
		{@const version = currentVersion(opened)}
		{#if opened.description}
			<section class="flex flex-col gap-1">
				<h2 class="text-sm font-medium">{m.description()}</h2>
				<p class="text-sm text-muted-foreground">{opened.description}</p>
			</section>
		{/if}

		<section class="grid grid-cols-3 gap-3">
			<div class="flex flex-col gap-1 rounded-lg border p-3">
				<span class="text-xs text-muted-foreground">{m.product_price()}</span>
				<span class="text-lg font-medium tabular-nums">{euro.format(opened.price)}</span>
			</div>
			<div class="flex flex-col gap-1 rounded-lg border p-3">
				<span class="text-xs text-muted-foreground">{m.product_reseller_price()}</span>
				<span class="text-lg font-medium tabular-nums">{euro.format(opened.resellerPrice)}</span>
			</div>
			<div class="flex flex-col gap-1 rounded-lg border p-3">
				<span class="text-xs text-muted-foreground">{m.piece_version()}</span>
				<span class="text-lg font-medium">v{opened.current}</span>
			</div>
		</section>

		<section class="flex flex-col gap-3">
			<div class="flex items-center justify-between gap-4">
				<h2 class="text-sm font-medium">{m.product_variants()}</h2>
				<Button
					variant="outline"
					size="sm"
					href={resolve('/products/[slug]', { slug: opened.slug })}
				>
					{m.product_open()}
				</Button>
			</div>
			{#if version.variants.length}
				<div class="rounded-lg border">
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<Table.Head>{m.variant_sku()}</Table.Head>
								<Table.Head class="text-right">{m.product_price()}</Table.Head>
								<Table.Head class="text-right">{m.variant_manufacturing()}</Table.Head>
								<Table.Head class="text-right">{m.variant_margin_direct()}</Table.Head>
								<Table.Head class="text-right">{m.variant_margin_reseller()}</Table.Head>
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each version.variants as variant (variant.sku)}
								<Table.Row>
									<Table.Cell class="font-medium">{variant.sku}</Table.Cell>
									<Table.Cell class="text-right tabular-nums">
										{euro.format(variant.price ?? opened.price)}
									</Table.Cell>
									<Table.Cell class="text-right">
										<CostRange {...variant.manufacturing} />
									</Table.Cell>
									<Table.Cell class="text-right tabular-nums">
										{percent.format(variant.margins.direct)}
									</Table.Cell>
									<Table.Cell class="text-right tabular-nums">
										{percent.format(variant.margins.reseller)}
									</Table.Cell>
								</Table.Row>
							{/each}
						</Table.Body>
					</Table.Root>
				</div>
			{:else}
				<p class="rounded-lg border border-dashed p-6 text-center text-sm text-muted-foreground">
					{m.product_no_variant()}
				</p>
			{/if}
		</section>
	{/if}
</DetailSheet>

<Dialog.Root open={editing !== null} onOpenChange={(isOpen) => !isOpen && (editing = null)}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{editing ? m.product_edit() : m.product_add()}</Dialog.Title>
			<Dialog.Description>{m.product_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<Field.Field>
				<Field.Label for="product-name" required>{m.product_name()}</Field.Label>
				<Input id="product-name" required value="Lampe Ondra" />
			</Field.Field>
			<Field.Field>
				<Field.Label for="product-collection" required>{m.product_collection()}</Field.Label>
				<CreatableCombobox
					required
					id="product-collection"
					bind:value={draft.collection}
					options={collections}
					placeholder={m.product_collection_choose()}
					oncreate={(name: string) => collections.push(name)}
				/>
			</Field.Field>
			<Field.Field>
				<Field.Label for="product-category" required>{m.product_category()}</Field.Label>
				<CreatableCombobox
					required
					id="product-category"
					bind:value={draft.category}
					options={categories}
					placeholder={m.product_category_choose()}
					oncreate={(name: string) => categories.push(name)}
				/>
			</Field.Field>
			<Field.Field>
				<Field.Label for="product-price" required>{m.product_price()}</Field.Label>
				<QuantityInput
					id="product-price"
					required
					value="157.5"
					units={[{ label: m.unit_excluding_vat(), factor: 1 }]}
				/>
			</Field.Field>
			<Field.Field>
				<HintedLabel
					for="product-divider"
					required
					label={m.product_divider()}
					hint={m.product_divider_hint()}
				/>
				<Input id="product-divider" required type="number" step="any" value="2.2" />
			</Field.Field>
			<Field.Field>
				<HintedLabel
					for="product-manual"
					label={m.product_manual()}
					hint={m.product_manual_hint()}
				/>
				<Input id="product-manual" type="file" accept=".pdf" />
			</Field.Field>
			<Field.Field>
				<Field.Label for="product-description">{m.description()}</Field.Label>
				<Textarea id="product-description" value={products[0].description} />
			</Field.Field>
		</Field.Group>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={save}>{m.save()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<DeleteDialog
	bind:open={deleting}
	title={m.delete_title({ name: deletion?.name ?? '' })}
	description={m.product_delete_description()}
	action={remove}
/>
