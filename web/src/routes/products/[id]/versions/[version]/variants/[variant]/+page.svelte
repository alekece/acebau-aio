<script lang="ts">
	import ListIcon from '@lucide/svelte/icons/list';
	import RefreshCwIcon from '@lucide/svelte/icons/refresh-cw';
	import { untrack } from 'svelte';

	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { ApiError } from '#lib/api/errors.js';
	import { euros } from '#lib/format.js';
	import { Autosave, fresh, settled } from '#lib/autosave.svelte.js';
	import VersionSelect from '#lib/components/VersionSelect.svelte';
	import FilePicker from '#lib/components/FilePicker.svelte';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import AddRow from '#lib/components/AddRow.svelte';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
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
	import { TableView } from '#lib/table-view.svelte.js';
	import { display } from '#lib/display.svelte.js';
	import { api } from '#lib/api/client.js';

	import {
		filamentName,
		filaments,
		materials,
		pieces,
		units
	} from '../../../../../../components/example.svelte.js';
	import { uploadFile } from '../../../../../../components/pieces.js';
	import {
		currentVersionOf,
		estimatedCost,
		type RecipeLine
	} from '../../../../../example.svelte.js';
	import {
		changeVariant,
		entryName,
		listAttributes,
		listOptions,
		listVocabularies,
		optional,
		photoOf,
		productName,
		readMadeSku,
		readVariant,
		regenerateSku,
		variantForm,
		variantOptions,
		type MadeSku,
		type ProductVariant,
		type ProductVariantPatch,
		type VariantForm,
		type VariantOption
	} from '../../../../../products.js';
	import VariantFields from '../../../../../VariantFields.svelte';

	type Kind = RecipeLine['kind'];

	/** A variant as its page shows it, with the name of its product and the options of its version. */
	type ShownVariant = {
		productName: string;
		options: VariantOption[];
		variant: ProductVariant;
	};

	/** The fields of the form, by the identifier of their input. */
	const FIELDS = {
		'variant-price': 'price',
		'variant-length': 'length',
		'variant-width': 'width',
		'variant-height': 'height',
		'variant-weight': 'weight'
	} as const satisfies Record<string, keyof VariantForm>;

	const euro = euros();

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

	// Each change is sent as soon as it is made.
	const autosave = new Autosave(() => Promise.resolve());

	const address = $derived({
		id: Number(page.params.id),
		version: Number(page.params.version),
		variant: Number(page.params.variant)
	});
	let shown = $state<ShownVariant>();
	let loadError = $state<unknown>();
	let loads = 0;
	let form = $state<VariantForm>({ price: '', length: '', width: '', height: '', weight: '' });
	// The fields as last saved, so a save sends only what changed since.
	let saved: VariantForm | undefined;
	// The SKU the variant's values make now, which regenerating gives it when it is free.
	let madeSku = $state<MadeSku>();

	// Edited on this page only, until recipes are saved.
	let recipe = $state<RecipeLine[]>([]);
	let newLine = $state<RecipeLine | null>(null);
	let deletion = $state<{ title: string; remove: () => void }>();
	let deleting = $state(false);
	let photoInput = $state<HTMLInputElement | null>(null);

	// A new page starts from what the API saved.
	$effect.pre(() => {
		const shownAddress = address;

		untrack(() => open(shownAddress));
	});

	function resource({ id, version, variant }: typeof address) {
		return `/api/products/${id}/versions/${version}/variants/${variant}`;
	}

	/** The variant at `address`, with the name of its product and the options of its version. */
	async function readShown({ id, version, variant }: typeof address): Promise<ShownVariant> {
		const [product, vocabularies, attributes, options, record] = await Promise.all([
			ApiError.unwrap(
				api.GET('/api/products/{product_id}', { params: { path: { product_id: id } } })
			),
			listVocabularies(),
			listAttributes(),
			listOptions(id, version),
			readVariant(id, version, variant)
		]);

		return {
			productName: productName({
				category: entryName(vocabularies.categories, product.category_id),
				collection: entryName(vocabularies.collections, product.collection_id),
				name: product.name ?? ''
			}),
			options: variantOptions(options, attributes),
			variant: record
		};
	}

	/** Shows the variant at `address` once no save of it is in flight, by this page or one left since. */
	function open(shownAddress: typeof address) {
		const load = ++loads;

		shown = undefined;
		madeSku = undefined;
		loadError = undefined;
		recipe = [];
		settled(resource(shownAddress))
			.then(() => fresh(() => readShown(shownAddress)))
			.then(
				(read) => {
					if (load !== loads) return;

					form = variantForm(read.variant);
					saved = $state.snapshot(form);
					shown = read;
					void showMadeSku(shownAddress);
				},
				(error: unknown) => {
					if (load === loads) loadError = error;
				}
			);
	}

	/** Shows the SKU the variant's values make now. */
	async function showMadeSku(shownAddress: typeof address) {
		const made = await readMadeSku(shownAddress.id, shownAddress.version, shownAddress.variant);

		if (resource(shownAddress) === resource(address)) madeSku = made;
	}

	/** Sends `body` to the variant shown after its earlier saves, then shows it as saved; rejects as the save does. */
	function change(body: () => ProductVariantPatch | Promise<ProductVariantPatch>) {
		const target = address;

		return autosave.save(async () => {
			const updated = await changeVariant(target.id, target.version, target.variant, await body());

			if (shown && resource(target) === resource(address)) {
				shown.variant = updated;
				saved = variantForm(updated);
			}
		}, resource(target));
	}

	/** Saves the field as it is when it is left. */
	function saveField(field: keyof VariantForm) {
		const value = form[field];

		if (!saved || value === saved[field]) return;

		void change(() => ({ [field]: optional(value) }));
	}

	function fieldLeft(event: Event) {
		const target = event.target as Element;

		if (target.id in FIELDS) saveField(FIELDS[target.id as keyof typeof FIELDS]);
	}

	/** Saves the values picked; the variant keeps its SKU, which regenerating can make from them. */
	function saveValues() {
		const values = $state.snapshot(shown?.variant.values) ?? [];
		const target = address;

		void change(() => ({ values })).then(() => showMadeSku(target));
	}

	/** Gives the variant the SKU its values make now. */
	function regenerate() {
		const target = address;

		void autosave
			.save(async () => {
				const updated = await regenerateSku(target.id, target.version, target.variant);

				if (shown && resource(target) === resource(address)) shown.variant = updated;
			}, resource(target))
			.then(() => showMadeSku(target));
	}

	/** Stores the chosen picture as the variant's photo. */
	function choosePhoto(file: File) {
		void change(async () => ({ photo_file_id: (await uploadFile(file)).id }));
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
		sections.flatMap(({ kind }) => recipe.filter((line) => line.kind === kind))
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

		recipe.splice(recipe.indexOf(line), 1, changed);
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
		if (!newLine) return;

		recipe.push(newLine);
		newLine = null;
	}

	function askDeletion(line: RecipeLine) {
		deletion = {
			title: m.delete_title({ name: line.kind === 'piece' ? line.reference : line.name }),
			remove: () => recipe.splice(recipe.indexOf(line), 1)
		};
		deleting = true;
	}

	function remove() {
		deletion?.remove();

		return Promise.resolve();
	}
</script>

<svelte:head>
	<title>{shown?.variant.sku ?? ''} · {m.app_name()}</title>
</svelte:head>

<header class="flex h-12 items-center gap-2 border-b px-4">
	<Sidebar.Trigger class="-ml-1" aria-label={m.nav_toggle()} />
	<Breadcrumb.Root>
		<Breadcrumb.List>
			<Breadcrumb.Item>
				<Breadcrumb.Link href={resolve('/products')}>{m.products_title()}</Breadcrumb.Link>
			</Breadcrumb.Item>
			{#if shown}
				<Breadcrumb.Separator />
				<Breadcrumb.Item>
					<Breadcrumb.Link href={resolve('/products/[id]', { id: String(address.id) })}>
						{shown.productName}
					</Breadcrumb.Link>
				</Breadcrumb.Item>
				<Breadcrumb.Separator />
				<Breadcrumb.Item>
					<Breadcrumb.Page class="font-mono">{shown.variant.sku}</Breadcrumb.Page>
				</Breadcrumb.Item>
			{/if}
		</Breadcrumb.List>
	</Breadcrumb.Root>
	<SaveStatus {autosave} />
</header>

{#if loadError}
	<main class="p-6">
		<p class="text-sm text-destructive">{ApiError.message(loadError)}</p>
	</main>
{:else if shown}
	{@const variant = shown.variant}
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
					<Thumbnail src={photoOf(variant)} alt={variant.sku} class="size-12" />
				</Button>
				<FilePicker
					bind:input={photoInput}
					accept="image/*"
					label={m.variant_photo_choose()}
					onfile={choosePhoto}
				/>
				<h1 class="font-mono text-xl font-semibold tracking-tight">{variant.sku}</h1>
				<!-- Shown only when the values no longer make the SKU and the one they make is free. -->
				{#if madeSku?.status === 'free'}
					<Button variant="outline" class="ml-auto" onclick={regenerate}>
						<RefreshCwIcon />{m.variant_sku_regenerate()}
					</Button>
				{/if}
			</div>
			{#if autosave.status === 'failed'}
				<p class="text-sm text-destructive">
					{autosave.error ? ApiError.message(autosave.error) : m.autosave_failed_hint()}
				</p>
			{/if}
		</div>

		<!-- A field saves when it is left or, for a choice, when it is picked. -->
		<form
			class="flex flex-col gap-8"
			onchange={fieldLeft}
			onsubmit={(event) => event.preventDefault()}
		>
			<!-- Cards share the line on a large screen and stack on a small one. -->
			<div class="grid gap-8 xl:grid-cols-2">
				<Section title={m.section_information()} padded>
					<Field.Group>
						<VariantFields
							bind:values={shown.variant.values}
							bind:form
							options={shown.options}
							part="main"
							onchange={saveValues}
						/>
					</Field.Group>
				</Section>
				<Section title={m.section_characteristics()} padded>
					<VariantFields
						bind:values={shown.variant.values}
						bind:form
						options={shown.options}
						part="characteristics"
						onchange={saveValues}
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
						onchange={(number: number) => (line.version = number)}
					/>
				{/if}
			</div>
		</Table.Cell>
		{#if line.kind === 'piece'}
			<Table.Cell class={requiredCell(pending)}>
				<Select.Root
					type="single"
					value={line.filament}
					onValueChange={(value: string) => (line.filament = value)}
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
