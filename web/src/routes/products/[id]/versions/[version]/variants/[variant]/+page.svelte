<script lang="ts">
	import ListIcon from '@lucide/svelte/icons/list';
	import RefreshCwIcon from '@lucide/svelte/icons/refresh-cw';
	import Big from 'big.js';
	import { untrack } from 'svelte';

	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { ApiError } from '#lib/api/errors.js';
	import { toast } from 'svelte-sonner';
	import { Autosave, fresh, settled } from '#lib/autosave.svelte.js';
	import type { LibraryEntry } from '#lib/files.js';
	import VersionSelect from '#lib/components/VersionSelect.svelte';
	import LibraryPicker from '#lib/components/LibraryPicker.svelte';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import AddRow from '#lib/components/AddRow.svelte';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import RowEditActions from '#lib/components/RowEditActions.svelte';
	import SaveStatus from '#lib/components/SaveStatus.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import StateSelect from '#lib/components/StateSelect.svelte';
	import SwatchDot from '#lib/components/SwatchDot.svelte';
	import Thumbnail from '#lib/components/Thumbnail.svelte';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import Section from '#lib/components/Section.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import { editableRow, requiredCell } from '#lib/editable-row.js';
	import { m } from '#lib/paraglide/messages.js';
	import { TableView } from '#lib/table-view.svelte.js';
	import { display } from '#lib/display.svelte.js';
	import ProductFigures from '../../../../../ProductFigures.svelte';
	import Hint from '#lib/components/Hint.svelte';
	import FigureValue from '../../../../../FigureValue.svelte';
	import * as Tooltip from '#lib/components/ui/tooltip/index.js';
	import { api } from '#lib/api/client.js';

	import {
		filamentName,
		listFilamentKinds,
		listFilaments,
		type Filament
	} from '../../../../../../components/filaments.js';
	import {
		listMaterials,
		quantityUnits,
		type Material
	} from '../../../../../../components/materials.js';
	import {
		listPieces,
		type PrintedPiece,
		type PrintedPieceVersion
	} from '../../../../../../components/pieces.js';
	import type { Entry } from '../../../../../../settings/referentials.js';
	import {
		addRecipeLine,
		changeRecipeLine,
		changeVariant,
		deleteRecipeLine,
		entryName,
		listAttributes,
		listOptions,
		listRecipeLines,
		listVocabularies,
		newRecipeLineForm,
		optional,
		photoOf,
		productName,
		previewVariantSku,
		readVariant,
		readVersion,
		recipeLineForm,
		recipeLineReady,
		regenerateSku,
		variantForm,
		variantOptions,
		variantStates,
		type SkuPreview,
		type ProductVariant,
		type ProductVariantPatch,
		type RecipeLine,
		type RecipeLineForm,
		type RecipeLinePatch,
		previewRecipeCost,
		type VariantForm,
		type VariantOption
	} from '../../../../../products.js';
	import VariantFields from '../../../../../VariantFields.svelte';

	/** The groups of a recipe, in the order its lines show. */
	type RecipeGroup = 'piece' | 'material' | 'packaging';

	/** A saved line of the recipe as its row edits it. */
	type SavedLine = RecipeLineForm & { id: number };

	/** What a recipe line can use: the printed pieces, materials and filaments, and the kinds naming the filaments. */
	type RecipeChoices = {
		pieces: PrintedPiece[];
		materials: Material[];
		filaments: Filament[];
		filamentKinds: Entry[];
	};

	/** An element a line can use, by the name the picker lists it under the heading of its group. */
	type ElementChoice = { kind: RecipeLine['kind']; id: number; name: string; group: RecipeGroup };

	/**
	 * A variant as its page shows it, with the name of its product, the options of its version, its recipe, what the
	 * recipe can use and the versions of the printed pieces it uses, by piece.
	 */
	type ShownVariant = {
		pricing: Awaited<ReturnType<typeof readPricing>> | null;
		productName: string;
		options: VariantOption[];
		variant: ProductVariant;
		versionDefaultPrice: string;
		recipe: SavedLine[];
		choices: RecipeChoices;
		pieceVersions: Record<number, PrintedPieceVersion[]>;
	};

	/** The fields of the form, by the identifier of their input. */
	const FIELDS = {
		'variant-price': 'price',
		'variant-length': 'length',
		'variant-width': 'width',
		'variant-height': 'height',
		'variant-weight': 'weight'
	} as const satisfies Record<string, keyof VariantForm>;

	const groups: { group: RecipeGroup; title: () => string }[] = [
		{ group: 'piece', title: m.components_tab_pieces },
		{ group: 'material', title: m.components_tab_materials },
		{ group: 'packaging', title: m.recipe_packaging }
	];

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
	let editingDefaultPrice = $state(false);
	let defaultPrice = $state<string>();
	// The SKU the variant's values make now, which regenerating gives it when it is free.
	let skuPreview = $state<SkuPreview>();

	let newLine = $state<RecipeLineForm | null>(null);
	let preview = $state<Awaited<ReturnType<typeof previewRecipeCost>>>();
	let previewError = $state<string>();
	$effect(() => {
		const line = newLine;
		preview = undefined;
		previewError = undefined;
		if (!line || !recipeLineReady(line)) return;
		let current = true;
		void previewRecipeCost(address.id, address.version, line).then(
			(value) => {
				if (current) preview = value;
			},
			(error: unknown) => {
				if (current) previewError = ApiError.message(error);
			}
		);
		return () => {
			current = false;
		};
	});
	/** The new line being saved, which a second confirmation must not send again. */
	let savingLine: RecipeLineForm | null = null;
	// Why the API refused the last change of a line, shown on its row until the line is changed again.
	let newLineError = $state<string>();
	let lineErrors = $state<Record<number, string>>({});
	let replacingLines = $state<Record<number, number>>({});
	let deletion = $state<{ title: string; remove: () => Promise<unknown> }>();
	let deleting = $state(false);
	let pickingPhoto = $state(false);

	// A new page starts from what the API saved.
	$effect.pre(() => {
		const shownAddress = address;

		untrack(() => open(shownAddress));
	});

	function resource({ id, version, variant }: typeof address) {
		return `/api/products/${id}/versions/${version}/variants/${variant}`;
	}

	async function readPricing({ id, version, variant }: typeof address) {
		const params = {
			params: { path: { product_id: id, product_version_id: version, product_variant_id: variant } }
		};
		const [figures, cost] = await Promise.all([
			ApiError.unwrap(
				api.GET(
					'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/figures',
					params
				)
			),
			ApiError.unwrap(
				api.GET(
					'/api/products/{product_id}/versions/{product_version_id}/variants/{product_variant_id}/cost',
					params
				)
			)
		]);
		return { figures, cost };
	}

	async function refreshPricing(target: typeof address) {
		try {
			const pricing = await readPricing(target);
			if (shown && resource(target) === resource(address)) shown.pricing = pricing;
		} catch (error) {
			if (shown && resource(target) === resource(address)) shown.pricing = null;
			toast.error(ApiError.message(error));
		}
	}

	async function readShown({ id, version, variant }: typeof address): Promise<ShownVariant> {
		const [
			product,
			vocabularies,
			attributes,
			options,
			record,
			versionRecord,
			lines,
			choices,
			pricing
		] = await Promise.all([
			ApiError.unwrap(
				api.GET('/api/products/{product_id}', { params: { path: { product_id: id } } })
			),
			listVocabularies(),
			listAttributes(),
			listOptions(id, version),
			readVariant(id, version, variant),
			readVersion(id, version),
			listRecipeLines(id, version, variant),
			readRecipeChoices(),
			readPricing({ id, version, variant })
		]);
		const usedPieces = new Set(
			lines.flatMap((line) => (line.kind === 'printed_piece' ? [line.printed_piece_id] : []))
		);
		const pieceVersions = Object.fromEntries(
			await Promise.all(
				[...usedPieces].map(async (piece) => [piece, await listPieceVersions(piece)] as const)
			)
		);

		return {
			productName: productName({
				category: entryName(vocabularies.categories, product.category_id),
				collection: entryName(vocabularies.collections, product.collection_id),
				name: product.name ?? ''
			}),
			options: variantOptions(options, attributes),
			variant: record,
			versionDefaultPrice: versionRecord.price,
			pricing,
			recipe: lines.map((line) => ({ ...recipeLineForm(line), id: line.id })),
			choices,
			pieceVersions
		};
	}

	async function readRecipeChoices(): Promise<RecipeChoices> {
		const [pieces, materials, filaments, filamentKinds] = await Promise.all([
			listPieces(),
			listMaterials(),
			listFilaments(),
			listFilamentKinds()
		]);

		return { pieces, materials, filaments, filamentKinds };
	}

	function listPieceVersions(piece: number) {
		return ApiError.unwrap(
			api.GET('/api/printed-pieces/{printed_piece_id}/versions', {
				params: { path: { printed_piece_id: piece } }
			})
		);
	}

	/** Shows the variant at `address` once no save of it is in flight, by this page or one left since. */
	function open(shownAddress: typeof address) {
		const load = ++loads;

		shown = undefined;
		editingDefaultPrice = false;
		skuPreview = undefined;
		loadError = undefined;
		newLine = null;
		newLineError = undefined;
		lineErrors = {};
		settled(resource(shownAddress))
			.then(() => fresh(() => readShown(shownAddress)))
			.then(
				(read) => {
					if (load !== loads) return;

					form = variantForm(read.variant);
					saved = $state.snapshot(form);
					shown = read;
					void showSkuPreview(shownAddress);
				},
				(error: unknown) => {
					if (load === loads) loadError = error;
				}
			);
	}

	/** Shows the SKU the variant's values make now, leaving the variant out of the checks. */
	async function showSkuPreview(shownAddress: typeof address) {
		const variant = shown?.variant;

		if (!variant || resource(shownAddress) !== resource(address)) return;

		const preview = await previewVariantSku(shownAddress.id, shownAddress.version, {
			values: $state.snapshot(variant.values),
			excluded_variant_id: variant.id
		});

		if (resource(shownAddress) === resource(address)) skuPreview = preview;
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
			await refreshPricing(target);
		}, resource(target));
	}

	/**
	 * Runs `run` on the variant shown after its earlier saves, its status showing in the header; rejects as it does.
	 * `run` gets the variant's address and the recipe shown, which it leaves alone once another variant shows.
	 */
	function changeRecipe(run: (target: typeof address, recipe: SavedLine[]) => Promise<unknown>) {
		const target = address;
		const recipe = shown?.recipe;
		let outcome: Promise<unknown> = Promise.resolve();

		if (!recipe) return outcome;

		return autosave
			.save(async () => {
				outcome = run(target, recipe);
				await outcome;
				await refreshPricing(target);
			}, resource(target))
			.then(() => outcome);
	}

	function editDefaultPrice() {
		defaultPrice = shown?.versionDefaultPrice;
		editingDefaultPrice = true;
	}

	async function saveDefaultPrice() {
		const target = address;
		const price = defaultPrice;

		if (!price) return;

		try {
			const updated = await ApiError.unwrap(
				api.PATCH('/api/products/{product_id}/versions/{product_version_id}', {
					params: { path: { product_id: target.id, product_version_id: target.version } },
					body: { price }
				})
			);

			if (shown && resource(target) === resource(address)) {
				shown.versionDefaultPrice = updated.price;
				editingDefaultPrice = false;
			}
			await refreshPricing(target);
		} catch (error) {
			toast.error(ApiError.message(error));
			throw error;
		}
	}

	/** Saves the field as it is when it is left. */
	function saveField(field: keyof VariantForm) {
		const value = form[field] ?? '';

		if (!saved || (value === saved[field] && autosave.status !== 'saving')) return;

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

		void change(() => ({ values })).then(() => showSkuPreview(target));
	}

	/** Gives the variant the SKU its values make now. */
	function regenerate() {
		const target = address;

		void autosave
			.save(async () => {
				const updated = await regenerateSku(target.id, target.version, target.variant);

				if (shown && resource(target) === resource(address)) shown.variant = updated;
			}, resource(target))
			.then(() => showSkuPreview(target));
	}

	/** Links the chosen library image as the variant's photo. */
	function choosePhoto(fileId: number) {
		void change(() => ({ photo_file_id: fileId }));
	}

	// One heading per filament, its colours under it, so the type is seen at once and the colour picked in a click.
	const filamentGroups = $derived(
		Object.entries(
			Object.groupBy(
				shown?.choices.filaments ?? [],
				(filament) => `${filament.brand} ${kindName(filament)}`
			)
		)
	);

	function kindName(filament: Filament) {
		return shown?.choices.filamentKinds.find((kind) => kind.id === filament.kind_id)?.name ?? '';
	}

	function filamentOf(line: RecipeLineForm) {
		return shown?.choices.filaments.find((filament) => filament.id === line.filamentId);
	}

	function filamentText(line: RecipeLineForm) {
		const filament = filamentOf(line);

		return filament ? filamentName({ ...filament, kind: kindName(filament) }) : '';
	}

	// Every element a recipe can use in one list, headed by its group: printed pieces, materials, then packaging.
	const elements: ElementChoice[] = $derived.by(() => {
		const choices = shown?.choices;
		const materials = (group: RecipeGroup) =>
			(choices?.materials ?? [])
				.filter((material) => (material.kind === 'packaging') === (group === 'packaging'))
				.map((material) => ({
					kind: 'material' as const,
					id: material.id,
					name: material.name,
					group
				}));

		return [
			...(choices?.pieces ?? []).map((piece) => ({
				kind: 'printed_piece' as const,
				id: piece.id,
				name: piece.reference,
				group: 'piece' as const
			})),
			...materials('material'),
			...materials('packaging')
		];
	});

	function elementOf(line: RecipeLineForm) {
		return elements.find((element) => element.kind === line.kind && element.id === line.elementId);
	}

	function groupOf(line: RecipeLineForm): RecipeGroup {
		return elementOf(line)?.group ?? (line.kind === 'printed_piece' ? 'piece' : 'material');
	}

	function elementValue(element: ElementChoice) {
		return `${element.kind}-${element.id}`;
	}

	function elementChoice(value: string) {
		return elements.find((element) => elementValue(element) === value);
	}

	function headingOf(value: string) {
		const group = elementChoice(value)?.group;

		return groups.find((item) => item.group === group)?.title() ?? '';
	}

	function materialOf(line: RecipeLineForm) {
		return line.kind === 'material'
			? shown?.choices.materials.find((material) => material.id === line.elementId)
			: undefined;
	}

	/** The units a line's quantity can be entered in: pieces for a printed piece, its material's units otherwise. */
	function unitsOf(line: RecipeLineForm) {
		const material = materialOf(line);

		return material ? quantityUnits(material.unit) : [{ label: m.unit_piece(), factor: 1 }];
	}

	/** The preferred unit a material's quantity opens in, by the dimension it is counted in. */
	function preferredOf(line: RecipeLineForm) {
		const unit = materialOf(line)?.unit;

		return unit === 'gram' ? display.mass_unit : unit === 'metre' ? display.length_unit : undefined;
	}

	const ordered = $derived(
		groups.flatMap(({ group }) => shown?.recipe.filter((line) => groupOf(line) === group) ?? [])
	);
	const costOf = (id: number) =>
		shown?.pricing?.cost.recipe_lines.find((line) => line.recipe_line_id === id);

	// Sorted on demand, otherwise in the order of its groups.
	const recipeView = new TableView(
		() => ordered,
		{
			element: (line) => elementOf(line)?.name ?? '',
			filament: (line) => filamentText(line),
			quantity: (line) => new Big(line.quantity || 0),
			cost: (line) =>
				new Big((display.shown_cost && costOf(line.id)?.cost?.[display.shown_cost]) ?? -1)
		},
		'table'
	);

	function versionsOf(line: RecipeLineForm) {
		return line.elementId === null ? undefined : shown?.pieceVersions[line.elementId];
	}

	function lastVersionOf(line: RecipeLineForm) {
		return shown?.choices.pieces.find((piece) => piece.id === line.elementId)?.last_version_number;
	}

	/** Lists the versions of the piece once, for its lines to pick from. */
	async function showPieceVersions(piece: number, pieceVersions = shown?.pieceVersions) {
		if (!pieceVersions || pieceVersions[piece]) return;

		pieceVersions[piece] = await listPieceVersions(piece);
	}

	function chooseElement(line: RecipeLineForm, pending: boolean, value: string) {
		const element = elementChoice(value);
		const variant = shown;

		if (!element || !variant) return;

		const version = variant.choices.pieces.find(
			(piece) => piece.id === element.id
		)?.current_version;
		const filament = filamentGroups[0]?.[1]?.[0];

		if (pending) {
			if (elementOf(line) === element) return;

			newLineError = undefined;
			newLine = {
				kind: element.kind,
				elementId: element.id,
				pieceVersionId: element.kind === 'printed_piece' ? (version?.id ?? null) : null,
				filamentId: element.kind === 'printed_piece' ? (filament?.id ?? null) : null,
				quantity: line.quantity || (element.kind === 'printed_piece' ? '1' : '')
			};
			if (element.kind === 'printed_piece') void showPieceVersions(element.id).catch(() => {});

			return;
		}

		const savedLine = line as SavedLine;
		delete lineErrors[savedLine.id];
		if (element.kind === 'printed_piece' && !filament) {
			lineErrors[savedLine.id] = m.filament_none();

			return;
		}

		replacingLines[savedLine.id] = (replacingLines[savedLine.id] ?? 0) + 1;
		void changeRecipe(async (target, recipe) => {
			const index = recipe.findIndex((item) => item.id === savedLine.id);
			const current = recipe[index];
			if (!current || (current.kind === element.kind && current.elementId === element.id)) return;

			let patch: RecipeLinePatch;
			if (element.kind === 'printed_piece') {
				if (!version || !filament) return;

				await showPieceVersions(element.id, variant.pieceVersions);
				patch = {
					kind: 'replace',
					element: {
						kind: 'printed_piece',
						printed_piece_id: element.id,
						printed_piece_version_id: version.id,
						filament_id: filament.id,
						count: current.kind === 'printed_piece' ? Number(current.quantity || '1') : 1
					}
				};
			} else {
				const material = variant.choices.materials.find((item) => item.id === element.id);
				const previous = variant.choices.materials.find((item) => item.id === current.elementId);
				const sameUnit = current.kind === 'material' && previous?.unit === material?.unit;
				patch = {
					kind: 'replace',
					element: {
						kind: 'material',
						material_id: element.id,
						quantity: (sameUnit && current.quantity) || '1'
					}
				};
			}

			const updated = await changeRecipeLine(
				target.id,
				target.version,
				target.variant,
				savedLine.id,
				patch
			);
			recipe[index] = { ...recipeLineForm(updated), id: updated.id };
			delete lineErrors[savedLine.id];
		})
			.catch((error: unknown) => {
				lineErrors[savedLine.id] = ApiError.message(error);
			})
			.finally(() => {
				if (--replacingLines[savedLine.id] === 0) delete replacingLines[savedLine.id];
			});
	}

	// A new line stays apart until it is confirmed; it takes its kind from the element chosen.
	function addLine() {
		newLine = newRecipeLineForm();
		newLineError = undefined;
	}

	/** Adds the new line to the recipe, then shows it as saved. */
	function confirmLine() {
		if (!newLine || savingLine === newLine) return;

		const line = newLine;

		savingLine = line;
		newLineError = undefined;
		changeRecipe(async (target, recipe) => {
			const added = await addRecipeLine(
				target.id,
				target.version,
				target.variant,
				$state.snapshot(line)
			);

			recipe.push({ ...recipeLineForm(added), id: added.id });
			if (newLine === line) newLine = null;
		})
			.catch((error: unknown) => {
				if (newLine === line) newLineError = ApiError.message(error);
			})
			.finally(() => (savingLine = null));
	}

	/** Saves the fields of `patch` on a saved line; `restore` puts the line back when the API refuses them. */
	function saveLine(line: SavedLine, patch: RecipeLinePatch, restore?: () => void) {
		delete lineErrors[line.id];
		void changeRecipe(async (target, recipe) => {
			if (recipe.includes(line)) {
				await changeRecipeLine(target.id, target.version, target.variant, line.id, patch);
			}
		}).catch((error: unknown) => {
			restore?.();
			lineErrors[line.id] = ApiError.message(error);
		});
	}

	/** Saves the line's quantity as it is when left; a quantity left blank is not sent. */
	function saveQuantity(line: SavedLine) {
		if (!line.quantity) return;

		saveLine(
			line,
			line.kind === 'printed_piece'
				? { kind: line.kind, count: Number(line.quantity) }
				: { kind: line.kind, quantity: line.quantity }
		);
	}

	function chooseVersion(line: RecipeLineForm, pending: boolean, number: number) {
		const version = versionsOf(line)?.find((item) => item.number === number);

		if (!version) return;

		const previous = line.pieceVersionId;

		line.pieceVersionId = version.id;
		if (pending) {
			newLineError = undefined;
		} else {
			saveLine(
				line as SavedLine,
				{ kind: 'printed_piece', printed_piece_version_id: version.id },
				() => {
					line.pieceVersionId = previous;
				}
			);
		}
	}

	function chooseFilament(line: RecipeLineForm, pending: boolean, filament: number) {
		const previous = line.filamentId;

		line.filamentId = filament;
		if (pending) {
			newLineError = undefined;
		} else {
			saveLine(line as SavedLine, { kind: 'printed_piece', filament_id: filament }, () => {
				line.filamentId = previous;
			});
		}
	}

	function askDeletion(line: SavedLine) {
		deletion = {
			title: m.delete_title({ name: elementOf(line)?.name ?? '' }),
			remove: () =>
				changeRecipe(async (target, recipe) => {
					await deleteRecipeLine(target.id, target.version, target.variant, line.id);
					const index = recipe.findIndex((item) => item.id === line.id);
					if (index !== -1) recipe.splice(index, 1);
				})
		};
		deleting = true;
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
			<div class="flex flex-wrap items-center gap-3">
				<!-- The photo is changed where it shows: a click opens the file picker. -->
				<Button
					variant="ghost"
					class="h-auto p-0 hover:opacity-80"
					aria-label={m.variant_photo_choose()}
					title={m.variant_photo_choose()}
					onclick={() => (pickingPhoto = true)}
				>
					<Thumbnail src={photoOf(variant)} alt={variant.sku} class="size-12" />
				</Button>
				<LibraryPicker
					bind:open={pickingPhoto}
					field="photo"
					description={variant.sku}
					onpick={([file]: LibraryEntry[]) => choosePhoto(file.id)}
				/>
				<h1 class="font-mono text-xl font-semibold tracking-tight">{variant.sku}</h1>
				<StateSelect
					state={variant.archived ? 'archived' : 'active'}
					states={variantStates}
					disabled={autosave.status === 'saving'}
					onchange={(state) => change(() => ({ archived: state === 'archived' }))}
				/>
				{#if shown.pricing?.figures.complete === false}<Hint
						problem
						hint={m.figure_incomplete()}
					/>{/if}
				{#if skuPreview?.status === 'free' && skuPreview.sku !== variant.sku}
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
		{#if shown.pricing}
			<ProductFigures figures={shown.pricing.figures} />
		{/if}
		<form
			class="flex flex-col gap-8"
			onchange={fieldLeft}
			onsubmit={(event) => event.preventDefault()}
		>
			<!-- Cards share the line on a large screen and stack on a small one. -->
			<div class="grid gap-8 xl:grid-cols-2">
				<Section title={m.section_information()} padded>
					{#snippet actions()}
						<Button variant="outline" onclick={editDefaultPrice}>
							{m.variant_edit_version_default_price()}
						</Button>
					{/snippet}
					<Field.Group>
						<VariantFields
							bind:values={shown.variant.values}
							bind:form
							options={shown.options}
							resellerPrice={shown.pricing?.figures.reseller_price ?? null}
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
							<SortableHead view={recipeView} column="cost" label={m.recipe_cost()} end />
							<Table.Head class="w-28 min-w-28">
								<span class="sr-only">{m.row_actions()}</span>
							</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each recipeView.rows as line (line.id)}
							{@render recipeRow(line, `line-${line.id}`, false)}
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
				<TablePagination view={recipeView} />
			</Section>
		</form>
	</main>
{/if}

{#snippet recipeRow(line: RecipeLineForm, id: string, pending: boolean)}
	{@const element = elementOf(line)}
	{@const cost = pending ? preview : costOf((line as SavedLine).id)}
	{@const missing = cost && 'missing' in cost && cost.missing}
	{@const versions = versionsOf(line)}
	{@const filament = filamentOf(line)}
	{@const replacing = !pending && !!replacingLines[(line as SavedLine).id]}
	{@const error = pending ? (newLineError ?? previewError) : lineErrors[(line as SavedLine).id]}
	<Table.Row class={editableRow} data-pending={pending || undefined} aria-busy={replacing}>
		<Table.Cell class={requiredCell(pending)}>
			<!-- A printed piece is used in one of its versions, so a new product version can move to a new one. -->
			<div class="flex items-center gap-2">
				<div class="min-w-0 flex-1">
					<CreatableCombobox
						id={`${id}-element`}
						label={m.recipe_item()}
						bind:value={
							() => (element ? elementValue(element) : ''),
							(value: string) => chooseElement(line, pending, value)
						}
						options={elements.map(elementValue)}
						optionLabel={(value: string) => elementChoice(value)?.name ?? ''}
						group={headingOf}
						mono={(value: string) => elementChoice(value)?.group === 'piece'}
						placeholder={m.recipe_choose()}
					/>
				</div>
				{#if line.kind === 'printed_piece' && versions}
					<div inert={replacing}>
						<VersionSelect
							id={`${id}-version`}
							versions={versions.map((version) => version.number)}
							last={lastVersionOf(line)}
							current={versions.find((version) => version.id === line.pieceVersionId)?.number ?? 0}
							onchange={(number: number) => chooseVersion(line, pending, number)}
						/>
					</div>
				{/if}
			</div>
			{#if error}
				<p class="mt-1 text-xs text-destructive">{error}</p>
			{/if}
		</Table.Cell>
		{#if line.kind === 'printed_piece'}
			<Table.Cell class={requiredCell(pending)} inert={replacing}>
				<Select.Root
					type="single"
					value={String(line.filamentId ?? '')}
					onValueChange={(value: string) => chooseFilament(line, pending, Number(value))}
				>
					<Select.Trigger id={`${id}-filament`} class="w-full" aria-label={m.piece_filament()}>
						{#if filament}
							<span class="flex items-center gap-2">
								<SwatchDot color={filament.shade} />{filamentText(line)}
							</span>
						{:else}
							{m.recipe_choose()}
						{/if}
					</Select.Trigger>
					<Select.Content>
						{#each filamentGroups as [kind, colours] (kind)}
							<Select.Group>
								<Select.GroupHeading>{kind}</Select.GroupHeading>
								{#each colours ?? [] as item (item.id)}
									<Select.Item
										value={String(item.id)}
										label={filamentName({ ...item, kind: kindName(item) })}
									>
										<SwatchDot color={item.shade} />{item.colour}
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
		<Table.Cell
			class={requiredCell(pending)}
			inert={replacing}
			onchange={() => pending || replacing || saveQuantity(line as SavedLine)}
		>
			<!-- The element sets the units: the field starts again when it changes. -->
			{#key `${line.kind}-${line.elementId}`}
				<QuantityInput
					id={`${id}-quantity`}
					label={m.recipe_quantity()}
					bind:value={line.quantity}
					units={unitsOf(line)}
					preferred={preferredOf(line)}
				/>
			{/key}
		</Table.Cell>
		<Table.Cell class="text-right">
			{#if missing}
				<Tooltip.Provider delayDuration={300}>
					<Tooltip.Root>
						<Tooltip.Trigger type="button" aria-label={m.recipe_cost()}>
							—
						</Tooltip.Trigger><Tooltip.Content>{m[`figure_${missing}`]()}</Tooltip.Content>
					</Tooltip.Root>
				</Tooltip.Provider>
			{:else}<FigureValue
					value={display.shown_cost && cost && 'cost' in cost
						? cost.cost?.[display.shown_cost]
						: null}
				/>{/if}
		</Table.Cell>
		<Table.Cell>
			<RowEditActions
				{pending}
				ready={recipeLineReady(line)}
				onconfirm={confirmLine}
				oncancel={() => (newLine = null)}
				onremove={() => askDeletion(line as SavedLine)}
			/>
		</Table.Cell>
	</Table.Row>
{/snippet}

<DeleteDialog
	bind:open={deleting}
	title={deletion?.title ?? ''}
	description={m.recipe_remove_description()}
	action={() => deletion?.remove() ?? Promise.resolve()}
/>

<Dialog.Root bind:open={editingDefaultPrice}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{m.variant_edit_version_default_price()}</Dialog.Title>
			<Dialog.Description>{m.variant_edit_version_default_price_description()}</Dialog.Description>
		</Dialog.Header>
		<Dialog.Body>
			<Field.Field>
				<Field.Label for="version-default-price" required>{m.product_price()}</Field.Label>
				<QuantityInput
					id="version-default-price"
					required
					bind:value={defaultPrice}
					units={[{ label: m.unit_excluding_vat(), factor: 1 }]}
				/>
			</Field.Field>
		</Dialog.Body>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={saveDefaultPrice} disabled={!defaultPrice}>{m.save()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
