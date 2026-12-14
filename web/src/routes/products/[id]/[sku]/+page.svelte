<script lang="ts">
	import ListIcon from '@lucide/svelte/icons/list';
	import RefreshCwIcon from '@lucide/svelte/icons/refresh-cw';
	import { untrack } from 'svelte';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { euros } from '#lib/format.js';
	import { Autosave } from '#lib/autosave.svelte.js';
	import VersionSelect from '#lib/components/VersionSelect.svelte';
	import FilePicker from '#lib/components/FilePicker.svelte';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import AddRow from '#lib/components/AddRow.svelte';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import Figure from '#lib/components/Figure.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import RowEditActions from '#lib/components/RowEditActions.svelte';
	import SaveStatus from '#lib/components/SaveStatus.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import SwatchDot from '#lib/components/SwatchDot.svelte';
	import Thumbnail from '#lib/components/Thumbnail.svelte';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import Section from '#lib/components/Section.svelte';
	import { SHOWN_COST } from '#lib/cost.js';
	import { editableRow, requiredCell } from '#lib/editable-row.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { TableView } from '#lib/table-view.svelte.js';
	import { display } from '#lib/display.svelte.js';

	import {
		filamentName,
		filaments,
		materials,
		pieces,
		units
	} from '../../../components/example.svelte.js';
	import {
		costBreakdown,
		currentVersion,
		distinctSku,
		currentVersionOf,
		estimatedCost,
		manufacturingOf,
		marginsOf,
		productName,
		products,
		standIns,
		resellerPrice,
		skuOf,
		type RecipeLine
	} from '../../example.svelte.js';
	import VariantFields from '../../VariantFields.svelte';

	type Kind = RecipeLine['kind'];

	const euro = euros();
	const percent = new Intl.NumberFormat(getLocale(), {
		style: 'percent',
		maximumFractionDigits: 1
	});

	const sections: { kind: Kind; title: () => string }[] = [
		{ kind: 'piece', title: m.components_tab_pieces },
		{ kind: 'material', title: m.components_tab_materials },
		{ kind: 'packaging', title: m.recipe_packaging }
	];

	// Packaging is a material too: the categories whose name says so.
	const isPackaging = (category: string) => category.startsWith('Emballage');
	const choices: Record<Exclude<Kind, 'piece'>, string[]> = $derived({
		material: materials.filter((item) => !isPackaging(item.category)).map((item) => item.name),
		packaging: materials.filter((item) => isPackaging(item.category)).map((item) => item.name)
	});

	// Each change is sent as soon as it is made; the example stands in for the API.
	const autosave = new Autosave(() => new Promise((resolve) => setTimeout(resolve, 500)));

	// A variant of a product from the API lives in its stand-in until the API serves variants; an example product is
	// found by its slug.
	const product = $derived(
		standIns[Number(page.params.id)] ?? products.find((item) => item.slug === page.params.id)
	);
	const version = $derived(product && currentVersion(product));
	// Found once per address, so the variant stays on the page while its SKU is being retyped.
	let index = $state(-1);
	const variant = $derived(version && index >= 0 ? version.variants[index] : undefined);

	// The price figures show the saved price, not the one being typed.
	let savedPrice = $state('');

	const breakdown = $derived(variant && costBreakdown(variant));
	const margins = $derived(
		version && variant && marginsOf(version, { ...variant, price: savedPrice })
	);

	// What the API calculates from the recipe; nothing here is typed.
	const figures = $derived(
		version && variant && breakdown && margins
			? [
					{
						label: m.product_price(),
						value: euro.format(Number(savedPrice || version.price)),
						detail: [
							{
								label: m.product_reseller_price(),
								value: euro.format(resellerPrice(version, { ...variant, price: savedPrice }))
							}
						]
					},
					{
						label: m.variant_manufacturing(),
						value: euro.format(manufacturingOf(variant)[SHOWN_COST]),
						detail: [
							{ label: m.cost_printing(), value: euro.format(breakdown.printing) },
							{ label: m.cost_materials(), value: euro.format(breakdown.materials) },
							{ label: m.recipe_packaging(), value: euro.format(breakdown.packaging) },
							{ label: m.cost_labour(), value: euro.format(breakdown.labour) }
						]
					},
					{ label: m.variant_margin_direct(), value: percent.format(margins.direct) },
					{ label: m.variant_margin_reseller(), value: percent.format(margins.reseller) }
				]
			: []
	);

	// The title shows the saved SKU.
	let title = $state('');
	let newLine = $state<RecipeLine | null>(null);
	let deletion = $state<{ title: string; remove: () => void }>();
	let deleting = $state(false);

	$effect.pre(() => {
		const sku = page.params.sku;

		untrack(() => {
			index = version?.variants.findIndex((item) => item.sku === sku) ?? -1;
			title = variant?.sku ?? '';
			savedPrice = variant?.price ?? '';
		});
	});

	function save() {
		if (!product || !version || !variant) return;

		title = variant.sku;
		savedPrice = variant.price;
		void autosave.save();

		// The address follows the SKU, so a regenerated one can still be reloaded and shared.
		if (variant.sku !== page.params.sku) {
			void goto(resolve('/products/[id]/[sku]', { id: product.slug, sku: variant.sku }), {
				replace: true,
				reset: false
			});
		}
	}

	// The SKU stays as created; when the options no longer match it, it can be made again on purpose.
	const expectedSku = $derived(
		product && version && variant
			? distinctSku(
					skuOf(product, version, variant.options),
					version.variants.filter((item) => item !== variant).map((item) => item.sku)
				)
			: ''
	);
	const skuTaken = $derived(
		Boolean(version?.variants.some((item) => item !== variant && item.sku === expectedSku))
	);

	function regenerateSku() {
		if (!variant || skuTaken) return;

		variant.sku = expectedSku;
		save();
	}

	let photoInput = $state<HTMLInputElement | null>(null);

	/** Shows the chosen picture at once; the API stores it and makes the small copy the lists show. */
	function choosePhoto(file: File) {
		if (!variant) return;

		const reader = new FileReader();
		const target = variant;

		reader.onload = () => {
			if (typeof reader.result === 'string') target.photo = reader.result;
			save();
		};
		reader.readAsDataURL(file);
	}

	// One heading per filament, its colours under it, so the type is seen at once and the colour picked in a click.
	const filamentGroups = $derived(
		Object.entries(Object.groupBy(filaments, (filament) => `${filament.brand} ${filament.type}`))
	);

	function swatchOf(name: string) {
		return filaments.find((item) => filamentName(item) === name)?.swatch ?? '';
	}

	function unitsOf(name: string) {
		return units[materials.find((item) => item.name === name)?.unit ?? 'piece'].entries();
	}

	/** The preferred unit a material's quantity opens in, by the dimension it is counted in. */
	function preferredOf(name: string) {
		const unit = materials.find((item) => item.name === name)?.unit;

		return unit === 'gram' ? display.mass_unit : unit === 'metre' ? display.length_unit : undefined;
	}

	// Every element of a recipe in one list, headed by its kind: printed pieces, materials, then packaging.
	const elements = $derived([
		...pieces.map((item) => item.reference),
		...choices.material,
		...choices.packaging
	]);
	const ordered = $derived(
		sections.flatMap(({ kind }) => variant?.recipe.filter((line) => line.kind === kind) ?? [])
	);

	const costOf = (line: RecipeLine) => estimatedCost(line)?.[SHOWN_COST];

	// Sorted on demand, otherwise in the order of its kinds; a recipe is short enough for a single page.
	const recipeView = new TableView(
		() => ordered,
		{
			element: (line) => elementOf(line),
			filament: (line) => (line.kind === 'piece' ? line.filament : ''),
			quantity: (line) => Number(line.quantity),
			cost: (line) => costOf(line) ?? 0
		},
		'whole'
	);

	function kindOf(element: string): Kind {
		if (pieces.some((item) => item.reference === element)) return 'piece';

		return choices.packaging.includes(element) ? 'packaging' : 'material';
	}

	function headingOf(element: string) {
		const kind = kindOf(element);

		return sections.find((section) => section.kind === kind)?.title() ?? '';
	}

	function versionsOf(reference: string) {
		return (
			pieces
				.find((item) => item.reference === reference)
				?.versions.map((version) => version.number) ?? []
		);
	}

	function elementOf(line: RecipeLine) {
		return line.kind === 'piece' ? line.reference : line.name;
	}

	/** Puts the chosen element on the line, which takes its kind: a printed piece then asks for its filament. */
	function setElement(line: RecipeLine, element: string, pending: boolean) {
		const kind = kindOf(element);
		const changed: RecipeLine =
			kind === 'piece'
				? {
						kind,
						reference: element,
						version: currentVersionOf(element),
						filament: line.kind === 'piece' ? line.filament : '',
						quantity: line.quantity || '1'
					}
				: { kind, name: element, quantity: line.quantity };

		if (pending) {
			newLine = changed;

			return;
		}

		variant?.recipe.splice(variant.recipe.indexOf(line), 1, changed);
		save();
	}

	// A new line stays apart until it is confirmed; it takes its kind from the element chosen.
	function addLine() {
		newLine = { kind: 'material', name: '', quantity: '' };
	}

	function lineReady(line: RecipeLine) {
		return Boolean(
			line.quantity && (line.kind === 'piece' ? line.reference && line.filament : line.name)
		);
	}

	function confirmLine() {
		if (!variant || !newLine) return;

		variant.recipe.push(newLine);
		newLine = null;
		save();
	}

	function askDeletion(line: RecipeLine) {
		const recipe = variant?.recipe;

		deletion = {
			title: m.delete_title({ name: line.kind === 'piece' ? line.reference : line.name }),
			remove: () => recipe?.splice(recipe.indexOf(line), 1)
		};
		deleting = true;
	}

	async function remove() {
		const target = deletion;

		await new Promise((resolve) => setTimeout(resolve, 600));
		target?.remove();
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
			{#if product}
				<Breadcrumb.Separator />
				<Breadcrumb.Item>
					<Breadcrumb.Link href={resolve('/products/[id]', { id: product.slug })}>
						{productName(product)}
					</Breadcrumb.Link>
				</Breadcrumb.Item>
			{/if}
			<Breadcrumb.Separator />
			<Breadcrumb.Item>
				<Breadcrumb.Page class="font-mono">{title}</Breadcrumb.Page>
			</Breadcrumb.Item>
		</Breadcrumb.List>
	</Breadcrumb.Root>
	<SaveStatus {autosave} />
</header>

{#if product && version && variant}
	<main class="flex flex-col gap-8 p-6">
		<div class="flex flex-col gap-1">
			<div class="flex items-center gap-3">
				<!-- The photo is changed where it shows: a click opens the file picker. -->
				<Button
					variant="ghost"
					class="h-auto p-0 hover:opacity-80"
					aria-label={m.variant_photo_choose()}
					title={m.variant_photo_choose()}
					onclick={() => photoInput?.click()}
				>
					<Thumbnail src={variant.photo} alt={variant.sku} class="size-12" />
				</Button>
				<FilePicker
					bind:input={photoInput}
					accept="image/*"
					label={m.variant_photo_choose()}
					onfile={choosePhoto}
				/>
				<h1 class="font-mono text-xl font-semibold tracking-tight">{title}</h1>
				<!-- Shown only when the options no longer match the SKU and the new one is free. -->
				{#if expectedSku !== variant.sku && !skuTaken}
					<Button variant="outline" class="ml-auto" onclick={regenerateSku}>
						<RefreshCwIcon />{m.variant_sku_regenerate()}
					</Button>
				{/if}
			</div>
			{#if autosave.status === 'failed'}
				<p class="text-sm text-destructive">{m.autosave_failed_hint()}</p>
			{/if}
		</div>

		<section class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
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
			<!-- Cards share the line on a large screen and stack on a small one. -->
			<div class="grid gap-8 xl:grid-cols-2">
				<Section title={m.section_information()} padded>
					<Field.Group>
						<VariantFields
							bind:variant={version.variants[index]}
							{version}
							full
							part="main"
							onchange={save}
						/>
					</Field.Group>
				</Section>
				<Section title={m.section_characteristics()} padded>
					<VariantFields
						bind:variant={version.variants[index]}
						{version}
						full
						part="characteristics"
						onchange={save}
					/>
				</Section>
			</div>

			<Section collapsible title={m.recipe()}>
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<SortableHead view={recipeView} column="element" label={m.recipe_item()} />
							<SortableHead
								view={recipeView}
								column="filament"
								label={m.piece_filament()}
								class="w-72 min-w-72"
							/>
							<SortableHead
								view={recipeView}
								column="quantity"
								label={m.recipe_quantity()}
								class="w-40 min-w-40"
							/>
							<SortableHead
								view={recipeView}
								column="cost"
								label={m.recipe_cost()}
								class="w-32"
								end
							/>
							<Table.Head class="w-28 min-w-28">
								<span class="sr-only">{m.row_actions()}</span>
							</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each recipeView.rows as line, row (line)}
							{@render recipeRow(line, `line-${row}`, false)}
						{:else}
							{#if !newLine}
								<EmptyRow columns={5} icon={ListIcon} label={m.recipe_none()} />
							{/if}
						{/each}
						{#if newLine}
							{@render recipeRow(newLine, 'line-new', true)}
						{:else}
							<AddRow columns={5} label={m.recipe_add()} onclick={addLine} />
						{/if}
					</Table.Body>
				</Table.Root>
			</Section>
		</form>

		<p class="text-xs text-muted-foreground">{m.example_data()}</p>
	</main>
{/if}

{#snippet recipeRow(line: RecipeLine, id: string, pending: boolean)}
	<Table.Row class={editableRow} data-pending={pending || undefined}>
		<Table.Cell class={requiredCell(pending)}>
			<!-- A printed piece is used in one of its versions, so a new product version can move to a new one. -->
			<div class="flex gap-2">
				<div class="min-w-0 flex-1">
					<CreatableCombobox
						id={`${id}-element`}
						label={m.recipe_item()}
						bind:value={() => elementOf(line), (value) => setElement(line, value, pending)}
						options={elements}
						group={headingOf}
						mono={(element: string) => kindOf(element) === 'piece'}
						placeholder={m.recipe_choose()}
					/>
				</div>
				{#if line.kind === 'piece'}
					<VersionSelect
						id={`${id}-version`}
						versions={versionsOf(line.reference)}
						current={line.version}
						onchange={(number: number) => {
							line.version = number;
							if (!pending) save();
						}}
					/>
				{/if}
			</div>
		</Table.Cell>
		{#if line.kind === 'piece'}
			<Table.Cell class={requiredCell(pending)}>
				<Select.Root
					type="single"
					value={line.filament}
					onValueChange={(value: string) => {
						line.filament = value;
						if (!pending) save();
					}}
				>
					<Select.Trigger id={`${id}-filament`} class="w-full" aria-label={m.piece_filament()}>
						{#if line.filament}
							<span class="flex items-center gap-2">
								<SwatchDot color={swatchOf(line.filament)} />{line.filament}
							</span>
						{:else}
							{m.recipe_choose()}
						{/if}
					</Select.Trigger>
					<Select.Content>
						{#each filamentGroups as [kind, colours] (kind)}
							<Select.Group>
								<Select.GroupHeading>{kind}</Select.GroupHeading>
								{#each colours as filament (filament)}
									<Select.Item value={filamentName(filament)} label={filamentName(filament)}>
										<SwatchDot color={filament.swatch} />{filament.color}
									</Select.Item>
								{/each}
							</Select.Group>
						{/each}
					</Select.Content>
				</Select.Root>
			</Table.Cell>
		{:else}
			<Table.Cell></Table.Cell>
		{/if}
		<Table.Cell class={requiredCell(pending)}>
			<QuantityInput
				id={`${id}-quantity`}
				label={m.recipe_quantity()}
				bind:value={line.quantity}
				units={line.kind === 'piece' ? [{ label: m.unit_piece(), factor: 1 }] : unitsOf(line.name)}
				preferred={line.kind === 'piece' ? undefined : preferredOf(line.name)}
			/>
		</Table.Cell>
		<Table.Cell class="text-right">
			{@const cost = costOf(line)}
			{#if cost === undefined}
				<span class="text-muted-foreground">—</span>
			{:else}
				<span class="tabular-nums">{euro.format(cost)}</span>
			{/if}
		</Table.Cell>
		<Table.Cell>
			<RowEditActions
				{pending}
				ready={lineReady(line)}
				onconfirm={confirmLine}
				oncancel={() => (newLine = null)}
				onremove={() => askDeletion(line)}
			/>
		</Table.Cell>
	</Table.Row>
{/snippet}

<DeleteDialog
	bind:open={deleting}
	title={deletion?.title ?? ''}
	description={m.recipe_remove_description()}
	action={remove}
/>
