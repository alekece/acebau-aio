<script lang="ts">
	import FileTextIcon from '@lucide/svelte/icons/file-text';
	import Settings2Icon from '@lucide/svelte/icons/settings-2';
	import LayersIcon from '@lucide/svelte/icons/layers';
	import DownloadIcon from '@lucide/svelte/icons/download';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import FileUpIcon from '@lucide/svelte/icons/file-up';
	import BoxIcon from '@lucide/svelte/icons/box';
	import { tick, untrack } from 'svelte';
	import { toast } from 'svelte-sonner';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { ApiError } from '#lib/api/errors.js';
	import { api } from '#lib/api/client.js';

	import FigureValue from '../FigureValue.svelte';
	import ProductFigures from '../ProductFigures.svelte';
	import MarginCells from '../MarginCells.svelte';
	import Hint from '#lib/components/Hint.svelte';
	import type { VersionFigures } from '../products.js';
	import { modelFormat } from '#lib/model-format.js';
	import { Autosave, fresh, settled } from '#lib/autosave.svelte.js';
	import ShownValue from '#lib/components/ShownValue.svelte';
	import VersionSelect from '#lib/components/VersionSelect.svelte';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import EmptyState from '#lib/components/EmptyState.svelte';
	import { AtelierStock, availableColumn, availableText } from '#lib/atelier-stock.svelte.js';
	import AtelierActions from '#lib/components/AtelierActions.svelte';
	import StockEnvironment from '#lib/components/StockEnvironment.svelte';
	import ListControls from '#lib/components/ListControls.svelte';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import DeletionDialog from '#lib/components/DeletionDialog.svelte';
	import LibraryPicker from '#lib/components/LibraryPicker.svelte';
	import IconButton from '#lib/components/IconButton.svelte';
	import ModelCard from '#lib/components/ModelCard.svelte';
	import ModelViewer from '#lib/components/ModelViewer.svelte';
	import RowEditActions from '#lib/components/RowEditActions.svelte';
	import RowLink from '#lib/components/RowLink.svelte';
	import RowMenu from '#lib/components/RowMenu.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import StateSelect from '#lib/components/StateSelect.svelte';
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
	import PageHeader from '#lib/components/PageHeader.svelte';
	import * as Table from '#lib/components/ui/table/index.js';
	import { editableRow } from '#lib/editable-row.js';
	import type { Deletion } from '#lib/deletion.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';

	import { fileContent, readFile, type StoredFile } from '../../components/pieces.js';
	import { formatFileSize, fileTypeLabel, type LibraryEntry } from '#lib/files.js';
	import type { Environment } from '../../machines/machines.js';
	import { addEntry, addReferential } from '../../settings/referentials.js';
	import ProductFields from '../ProductFields.svelte';
	import {
		addOption,
		addVariant,
		addVersionFile,
		attachModel,
		changeOption,
		changeVariant,
		copyVariant,
		deleteOption,
		deleteVariant,
		entryName,
		listAttributes,
		listEnvironments,
		listOptions,
		listVariants,
		listVersionFiles,
		listVocabularies,
		optional,
		photoOf,
		previewSuggestedPrice,
		previewVariantSku,
		productForm,
		priceKey,
		productName,
		publicPriceIncludingVat,
		readVersionFigures,
		marginTarget,
		removeVersionFile,
		relinkVersionFile,
		valueNames,
		variantForm,
		variantOptions,
		variantPage,
		variantStates,
		type Attribute,
		type ProductForm,
		type ProductRecord,
		type ProductVariant,
		type ProductVariantValue,
		type ProductVersion,
		type ProductVersionOption,
		type SkuPreview,
		type SuggestedPrice,
		type Vocabularies
	} from '../products.js';
	import VariantFields from '../VariantFields.svelte';
	import SuggestedPriceFigure from '../SuggestedPriceFigure.svelte';

	const day = new Intl.DateTimeFormat(getLocale(), { dateStyle: 'short' });

	/** The fields of the form, by the identifier of their input, with the part of the product each one changes. */
	const FIELDS = {
		'product-name': 'name',
		'product-divider': 'divider',
		'product-labour-time': 'labour_time',
		'product-description': 'description'
	} as const satisfies Record<string, keyof ProductForm>;

	// Each change is sent as soon as it is made.
	const autosave = new Autosave(() => Promise.resolve());

	/**
	 * A product as its page shows it: its versions, and the current version with its labour cost, 3D model, files,
	 * options and variants.
	 */
	type ShownProduct = {
		id: number;
		record: ProductRecord;
		versions: ProductVersion[];
		current: ProductVersion | null;
		figures: VersionFigures | null;
		model?: StoredFile;
		files: StoredFile[];
		options: ProductVersionOption[];
		variants: ProductVariant[];
	};

	/**
	 * An option as its row edits it: its name, its attribute and its values by name, with its identifier once saved.
	 */
	type OptionRow = { id?: number; name: string; source: string; values: string[] };

	const id = $derived(Number(page.params.id));
	let shown = $state<ShownProduct>();
	let environments = $state<Environment[]>([]);
	// The names the fields offer, which a name typed in them joins.
	let names = $state<{ categories: string[]; collections: string[] }>({
		categories: [],
		collections: []
	});
	let form = $state<ProductForm>({
		category: '',
		collection: '',
		name: '',
		divider: '',
		labour_time: '',
		environment_id: null,
		description: ''
	});
	// The fields as last saved, so a save sends only what changed since.
	let saved: ProductForm | undefined;
	let loadError = $state<unknown>();
	let loads = 0;
	let attributes = $state<Attribute[]>([]);
	// The options of the current version as their rows edit them.
	let options = $state<OptionRow[]>([]);

	// The options a variant takes a value of, as saved.
	const variantChoices = $derived(shown ? variantOptions(shown.options, attributes) : []);

	const figuresOf = (variant: ProductVariant) =>
		shown?.figures?.variants.find((item) => item.product_variant_id === variant.id);
	const optionsOf = (variant: ProductVariant) => valueNames(variant, attributes).join(' · ');

	const stock = new AtelierStock(
		() => 'products',
		() => environments
	);
	const variantView = new TableView(
		() => shown?.variants ?? [],
		{
			sku: (variant) => variant.sku,
			available: availableColumn<ProductVariant>((variant) => stock.items.get(variant.id)),
			options: (variant) => optionsOf(variant),
			state: (variant) => variantStates[variant.archived ? 'archived' : 'active'].label(),
			price: (variant) => priceKey(figuresOf(variant)?.price),
			ttc: { key: (variant) => priceKey(figuresOf(variant)?.price), text: () => '' },
			cost: {
				key: (variant) => priceKey(figuresOf(variant)?.manufacturing_cost?.total),
				text: () => ''
			},
			direct: {
				key: (variant) => priceKey(figuresOf(variant)?.direct_margin?.rate),
				text: () => ''
			},
			reseller: {
				key: (variant) => priceKey(figuresOf(variant)?.reseller_margin?.rate),
				text: () => ''
			}
		},
		'table',
		(variant) => Number(variant.archived)
	);

	variantView.rememberHiddenColumns('variants', ['available']);

	let variantsOpen = $state(true);
	let highlighted = $state<number[]>([]);
	const showVat = $derived(variantView.sort?.column === 'ttc');

	function sortVariants(metric: string) {
		variantsOpen = true;
		variantView.sort =
			variantView.sort?.column === metric ? null : { column: metric, descending: false };
		variantView.page = 1;
	}

	async function locateVariant(id: number) {
		const index = variantView.matching.findIndex((item) => item.id === id);
		if (index < 0) {
			toast.info(m.variant_hidden());
			return;
		}
		variantsOpen = true;
		variantView.page = Math.floor(index / variantView.perPage) + 1;
		await tick();
		document.querySelector<HTMLAnchorElement>(`#variant-${id} a`)?.focus();
	}

	// The title shows the saved name: it changes once the field is left, not at each key.
	let title = $state('');
	let newOption = $state<OptionRow | null>(null);
	let pickingModel = $state(false);
	let pickingFiles = $state(false);
	let pickingReplacement = $state(false);
	let replacing = $state<StoredFile | null>(null);
	let previewing = $state(false);
	// What the variant dialog creates: a new variant, or a copy of its source.
	let creating = $state<{ source?: ProductVariant } | null>(null);
	let draftVariant = $state(variantForm());
	let draftValues = $state<ProductVariantValue[]>([]);
	// The SKU the draft's values make, unknown until the API tells it.
	let skuPreview = $state<SkuPreview>();
	let previews = 0;
	let copyCharacteristics = $state(true);
	let copyRecipe = $state(true);
	// The variant whose recipe a new variant starts from, by identifier; empty for an empty recipe.
	let recipeSource = $state('');

	const startingRecipe = $derived(
		creating?.source ? (copyRecipe ? creating.source.id : null) : Number(recipeSource) || null
	);
	let suggestion = $state<SuggestedPrice>();
	let suggestionError = $state('');
	$effect(() => {
		const version = shown?.current?.id;
		const id = shown?.id;
		const source = startingRecipe;
		if (!creating || id === undefined || version === undefined) return;

		// A different starting recipe invalidates the displayed suggestion before its preview returns.
		suggestion = undefined;
		suggestionError = '';
		$effect(() => {
			let cancelled = false;
			const price = draftVariant.price ?? '';
			previewSuggestedPrice(id, version, {
				price: draftVariant.invalidPrice || price.startsWith('-') ? null : optional(price),
				copy_recipe_from: source
			}).then(
				(result) => {
					if (cancelled) return;
					suggestion = result;
					suggestionError = '';
				},
				(error: unknown) => {
					if (cancelled) return;
					suggestion = undefined;
					suggestionError = ApiError.message(error);
				}
			);
			return () => {
				cancelled = true;
			};
		});
	});

	const valuesTaken = $derived(skuPreview?.status === 'values_taken');
	// Adding a variant gives it the SKU its values make, so it needs values making one no other variant takes.
	const creatable = $derived(
		!draftVariant.invalidPrice &&
			(skuPreview?.status === 'free' || skuPreview?.status === 'numbered')
	);
	let addingVersion = $state(false);
	let copyDetails = $state(true);
	let copyVariants = $state(true);
	let deletion = $state<{
		title: string;
		description: string;
		alsoDeleted?: string[];
		remove: () => unknown;
	}>();
	let deleting = $state(false);
	let versionConfirmation = $state<Deletion>();
	let confirmingVersion = $state(false);

	const previewTitle = $derived(shown?.current ? `${title} · v${shown.current.number}` : '');

	// A new page starts from what the API saved.
	$effect.pre(() => {
		const shownId = id;

		untrack(() => open(shownId));
	});

	function resource(id: number) {
		return `/api/products/${id}`;
	}

	/** The product `id` with its versions, and the 3D model, files and options of its current version. */
	async function readProduct(id: number): Promise<ShownProduct> {
		const params = { params: { path: { product_id: id } } };
		const [record, versions] = await Promise.all([
			ApiError.unwrap(api.GET('/api/products/{product_id}', params)),
			ApiError.unwrap(api.GET('/api/products/{product_id}/versions', params))
		]);
		const current = versions.find((item) => item.id === record.current_version_id) ?? null;
		const [figures, model, files, options, variants] = current
			? await Promise.all([
					readVersionFigures(id, current.id),
					current.model_file_id ? readFile(current.model_file_id) : undefined,
					listVersionFiles(id, current.id),
					listOptions(id, current.id),
					listVariants(id, current.id)
				])
			: [null, undefined, [], [], []];

		return { id, record, versions, current, figures, model, files, options, variants };
	}

	function showVocabularies(read: Vocabularies) {
		names = {
			categories: read.categories.map((entry) => entry.name),
			collections: read.collections.map((entry) => entry.name)
		};
	}

	/** Shows the product `id` once no save of it is in flight, by this page or one left since. */
	function open(id: number) {
		const load = ++loads;

		shown = undefined;
		loadError = undefined;
		settled(resource(id))
			.then(() =>
				fresh(() =>
					Promise.all([readProduct(id), listVocabularies(), listAttributes(), listEnvironments()])
				)
			)
			.then(
				([product, read, attributesRead, environmentsRead]) => {
					if (load !== loads) return;

					showVocabularies(read);
					attributes = attributesRead;
					environments = environmentsRead;
					form = productForm(
						product.record,
						entryName(read.categories, product.record.category_id),
						entryName(read.collections, product.record.collection_id),
						product.current
					);
					saved = $state.snapshot(form);
					shown = product;
					title = productName(saved);
					showOptions(product.options);
				},
				(error: unknown) => {
					if (load === loads) loadError = error;
				}
			);
	}

	/**
	 * Shows the product `id` again with its current version. The fields and options keep what is being edited, unless
	 * another version became current: then its divider, description and options show.
	 */
	async function refresh(id: number) {
		const read = await readProduct(id);

		if (shown?.id !== id || !saved) return;

		const switched = shown.current?.id !== read.current?.id;

		if (switched) {
			const { divider, labour_time, environment_id, description } = productForm(
				read.record,
				'',
				'',
				read.current
			);
			const fields = { divider, labour_time, environment_id, description };

			Object.assign(form, fields);
			Object.assign(saved, fields);
		}
		shown = read;
		if (switched) {
			showOptions(read.options);
			void stock.reload();
		}
	}

	/** Shows the options of the current version in their rows. */
	function showOptions(records: ProductVersionOption[]) {
		options = records.map((record) => {
			const attribute = attributes.find((item) => item.id === record.referential_id);

			return {
				id: record.id,
				source: attribute?.name ?? '',
				name: record.name ?? attribute?.name ?? '',
				values: record.value_ids.flatMap((id) => {
					const value = attribute?.values.find((item) => item.id === id);

					return value ? [value.name] : [];
				})
			};
		});
	}

	/** Runs `change` of the product shown after its earlier saves, its status showing in the header; rejects as it does. */
	function change(run: (id: number) => Promise<unknown>) {
		if (!shown) return Promise.resolve();

		const { id } = shown;
		let outcome: Promise<unknown> = Promise.resolve();

		return autosave.save(() => (outcome = run(id)), resource(id)).then(() => outcome);
	}

	/** Sends the field as it was when left: what names the product to it, the rest to its current version. */
	async function saveField(
		id: number,
		version: number | undefined,
		current: ProductForm,
		field: keyof ProductForm
	) {
		if (!saved || current[field] === saved[field]) return;

		if (field === 'category' || field === 'collection' || field === 'name') {
			const body =
				field === 'name' ? { name: optional(current.name) } : { [field]: { name: current[field] } };
			const record = await ApiError.unwrap(
				api.PATCH('/api/products/{product_id}', { params: { path: { product_id: id } }, body })
			);

			if (shown?.id === id) shown.record = record;
			// A category or collection typed in the field has joined its vocabulary.
			if (field !== 'name') showVocabularies(await listVocabularies());
		} else if (version !== undefined) {
			const values = {
				divider: { reseller_divider: current.divider },
				labour_time: { labour_time: current.labour_time },
				environment_id: { environment_id: current.environment_id ?? undefined },
				description: { description: optional(current.description) }
			};
			const updated = await ApiError.unwrap(
				api.PATCH('/api/products/{product_id}/versions/{product_version_id}', {
					params: { path: { product_id: id, product_version_id: version } },
					body: values[field]
				})
			);

			const figures = await readVersionFigures(id, updated.id).catch((error: unknown) => {
				toast.error(ApiError.message(error));
				return null;
			});

			if (shown?.id === id) {
				shown.versions = shown.versions.map((item) => (item.id === updated.id ? updated : item));
				if (shown.current?.id === updated.id) {
					shown.current = updated;
					shown.figures = figures;
				}
			}
		}

		if (shown?.id === id) {
			saved = { ...saved, [field]: current[field] };
			title = productName(saved);
		}
	}

	/** Queues a save of the field as it is when it is left, so later edits never join it. */
	function save(field: keyof ProductForm) {
		const current = $state.snapshot(form);
		const version = shown?.current?.id;

		change((id) => saveField(id, version, current, field)).catch(() => {});
	}

	function fieldLeft(event: Event) {
		const target = event.target as Element;

		if (target.closest('[data-pending], [type=search], [type=file]')) return;

		if (target.id in FIELDS) save(FIELDS[target.id as keyof typeof FIELDS]);
	}

	/** Makes the version `number` current, then shows it. */
	function chooseVersion(number: number) {
		const chosen = shown?.versions.find((item) => item.number === number);

		if (!chosen) return;

		change(async (id) => {
			await ApiError.unwrap(
				api.PATCH('/api/products/{product_id}', {
					params: { path: { product_id: id } },
					body: { current_version_id: chosen.id }
				})
			);
			await refresh(id);
		}).catch(() => {});
	}

	/**
	 * Adds the product's next version, which becomes current, starting from the description and
	 * files of the current one when asked, and from its options and variants.
	 */
	async function addVersion() {
		const details = copyDetails;
		const variants = copyVariants;

		await change(async (id) => {
			await ApiError.unwrap(
				api.POST('/api/products/{product_id}/versions', {
					params: { path: { product_id: id } },
					body: {
						...(details ? { copy_files: true } : { description: null }),
						copy_options: variants,
						copy_variants: variants
					}
				})
			);
			await refresh(id);
		}).catch(failed);
		setTimeout(() => (addingVersion = false), 500);
	}

	/** Opens the shared confirmation for the version shown, deleting it even if another became current since. */
	function askVersionDeletion() {
		const current = shown?.current;

		if (!shown || !current) return;

		const productId = shown.id;
		const path = { product_id: productId, product_version_id: current.id };

		versionConfirmation = {
			title: m.delete_title({ name: `${title} v${current.number}` }),
			impact: () =>
				ApiError.unwrap(
					api.GET('/api/products/{product_id}/versions/{product_version_id}/deletion-impact', {
						params: { path }
					})
				),
			replacements: async () => {
				const versions = await ApiError.unwrap(
					api.GET('/api/products/{product_id}/versions', {
						params: { path: { product_id: productId } }
					})
				);

				return versions
					.filter((other) => other.id !== current.id)
					.sort((a, b) => a.number - b.number)
					.map((other) => ({ id: other.id, label: `v${other.number}` }));
			},
			successor: {
				label: m.version_replacement(),
				default: (others) => others.at(-1)
			},
			action: (replacementId) => change((id) => deleteVersion(id, current.id, replacementId))
		};
		confirmingVersion = true;
	}

	/**
	 * Deletes the version for good, the replacement becoming current; deleting the product's last one deletes the
	 * product, so the list opens instead.
	 */
	async function deleteVersion(id: number, version: number, replacement: number | undefined) {
		await ApiError.unwrap(
			api.DELETE('/api/products/{product_id}/versions/{product_version_id}', {
				params: {
					path: { product_id: id, product_version_id: version },
					query: { replacement_id: replacement }
				}
			})
		);

		if (replacement === undefined) await goto(resolve('/products'));
		else await refresh(id);
	}

	/** Shows why a request failed, then rejects so the action that made it shows as failed. */
	function failed(error: unknown): never {
		toast.error(ApiError.message(error));
		throw error;
	}

	function openVariant(variant: ProductVariant) {
		void goto(variantPage(id, variant));
	}

	/** Runs `run` on the current version after the earlier saves, its status showing in the header; rejects as it does. */
	function changeVersion(run: (id: number, version: number) => Promise<unknown>) {
		const current = shown?.current;

		if (!current) return Promise.resolve();

		return change((id) => run(id, current.id));
	}

	function attributeNamed(name: string) {
		return attributes.find((item) => item.name === name);
	}

	/** The variants of the current version taking a value of the option, or the value named `value`. */
	async function variantsUsing(option: OptionRow, value?: string) {
		const current = shown?.current;

		if (!shown || !current || option.id === undefined) return [];

		const values = attributeNamed(option.source)?.values ?? [];

		return listVariants(shown.id, current.id, {
			option: option.id,
			value: value === undefined ? undefined : values.find((item) => item.name === value)?.id
		});
	}

	/** The attribute `name` when a save runs, after the earlier saves that may have created it. */
	function savedAttribute(name: string) {
		const attribute = attributeNamed(name);

		if (!attribute) throw new ApiError('unknown_reference');

		return attribute;
	}

	/** The identifiers of the option's values, as its attribute holds them when the save runs. */
	function valueIds(option: OptionRow) {
		const values = attributeNamed(option.source)?.values ?? [];

		return option.values.flatMap((name) => values.find((value) => value.name === name)?.id ?? []);
	}

	// A new option stays apart until it is confirmed; the existing variants then have no value for it.
	function confirmOption() {
		if (!newOption) return;

		const option = newOption;

		options.push(option);
		newOption = null;
		changeVersion(async (id, current) => {
			const attribute = savedAttribute(option.source);
			const added = await addOption(id, current, {
				referential_id: attribute.id,
				name: option.name.trim() === attribute.name ? null : optional(option.name),
				value_ids: valueIds(option)
			});

			option.id = added.id;
			await refresh(id);
		}).catch(() => {});
	}

	/** Saves the option's name as it is when left; a blank one, or its attribute's, follows its attribute's name. */
	function saveName(option: OptionRow) {
		const name = option.name.trim();

		if (!name) option.name = option.source;
		changeVersion(async (id, current) => {
			await changeOption(id, current, option.id!, {
				name: name && name !== option.source ? name : null
			});
			await refresh(id);
		}).catch(() => {});
	}

	/** Takes an attribute for the new option, named after it until renamed. */
	function chooseSource(option: OptionRow, source: string) {
		if (!option.name || option.name === option.source) option.name = source;
		option.source = source;
		option.values = [];
	}

	/** Creates an attribute, whose values get a code for SKUs. */
	function createAttribute(name: string) {
		change(async () => {
			const added = await addReferential({ name, shape: 'code' });

			attributes.push({ id: added.id, name, values: [] });
		}).catch(() => {});
	}

	/** Creates a value of the attribute `source`, with a code the API suggests from its name. */
	function createValue(source: string, name: string) {
		change(async () => {
			const attribute = savedAttribute(source);

			attribute.values.push(await addEntry(attribute.id, { name }));
		}).catch(() => {});
	}

	/** Saves the option's values; the variants taking a value it stops using are deleted. */
	function saveValues(option: OptionRow) {
		return changeVersion(async (id, current) => {
			await changeOption(id, current, option.id!, { value_ids: valueIds(option) });
			await refresh(id);
		});
	}

	/** Picks a value, or unpicks it once its variants are deleted, after asking. */
	async function toggleValue(option: OptionRow, value: string, picked: boolean, pending: boolean) {
		const order = (attributeNamed(option.source)?.values ?? []).map((item) => item.name);
		// A value being created comes last until its attribute holds it.
		const rank = (name: string) => {
			const index = order.indexOf(name);

			return index < 0 ? order.length : index;
		};

		if (picked) {
			option.values = [...option.values, value].toSorted((left, right) => rank(left) - rank(right));
			if (!pending) saveValues(option).catch(() => {});

			return;
		}

		const using = pending ? [] : await variantsUsing(option, value).catch(failed);

		if (!using.length) {
			option.values = option.values.filter((item) => item !== value);
			if (!pending) saveValues(option).catch(() => {});

			return;
		}

		askDeletion({
			title: m.delete_title({ name: value }),
			description: m.option_value_delete_description(),
			alsoDeleted: using.map((variant) => variant.sku),
			remove: () => {
				option.values = option.values.filter((item) => item !== value);

				return saveValues(option).catch(failed);
			}
		});
	}

	/** Asks to delete the option, with the variants taking it. */
	async function askOptionRemoval(option: OptionRow) {
		const using = await variantsUsing(option).catch(failed);

		askDeletion({
			title: m.delete_title({ name: option.name }),
			description: m.option_delete_description(),
			alsoDeleted: using.map((variant) => variant.sku),
			remove: () =>
				changeVersion(async (id, current) => {
					await deleteOption(id, current, option.id!);
					options.splice(options.indexOf(option), 1);
					await refresh(id);
				}).catch(failed)
		});
	}

	/** Links the library file `fileId` as the 3D model of the current version. */
	function setModel(fileId: number) {
		const current = shown?.current;

		if (!current) return;

		change(async (id) => {
			await attachModel(id, current.id, fileId);
			await refresh(id);
		}).catch(() => {});
	}

	/** Links `fileId` in place of the previous attachment. */
	function replaceVersionFile(fileId: number) {
		const target = replacing;
		const current = shown?.current;

		replacing = null;
		if (!target || !current) return;

		change(async (id) => {
			await relinkVersionFile(id, current.id, target.id, fileId);
			await refresh(id);
		}).catch(() => {});
	}

	/** Opens the dialog with the first value of each option, or the values of the variant to copy. */
	function startVariant(source?: ProductVariant) {
		draftVariant = variantForm(source);
		draftValues = source
			? $state.snapshot(source.values)
			: variantChoices.map((option) => ({ option_id: option.id, value_id: option.values[0].id }));
		copyCharacteristics = true;
		copyRecipe = true;
		recipeSource = '';
		creating = { source };
		void previewSku();
	}

	/** Asks the API which SKU the draft's values make; an answer to older values is ignored. */
	async function previewSku() {
		const current = shown?.current;
		const preview = ++previews;

		skuPreview = undefined;
		if (!shown || !current) return;

		const answer = await previewVariantSku(shown.id, current.id, {
			values: $state.snapshot(draftValues)
		}).catch(failed);

		if (preview === previews) skuPreview = answer;
	}

	/** Creates the variant, or the copy of its source, then opens it to fill in the rest. */
	async function createVariant() {
		const current = shown?.current;
		const source = creating?.source;
		const values = $state.snapshot(draftValues);
		const price = draftVariant.price || null;
		const copied = { characteristics: copyCharacteristics, recipe: copyRecipe };

		if (!shown || !current || draftVariant.invalidPrice) return;

		const created = await (
			source
				? copyVariant(shown.id, current.id, source.id, values, price, copied)
				: addVariant(shown.id, current.id, values, price, startingRecipe)
		).catch(failed);

		creating = null;
		openVariant(created);
	}

	function setVariantState(variant: ProductVariant, archived: boolean) {
		void change(async (id) => {
			await changeVariant(id, variant.product_version_id, variant.id, { archived });
			await refresh(id);
		}).catch(() => {});
	}

	/** Asks to delete the variant for good. */
	function askVariantDeletion(variant: ProductVariant) {
		askDeletion({
			title: m.delete_title({ name: variant.sku }),
			description: m.variant_delete_description(),
			remove: () =>
				change(async (id) => {
					await deleteVariant(id, variant.product_version_id, variant.id);
					await refresh(id);
				}).catch(failed)
		});
	}

	/** Links the chosen library files to the current version. */
	function addFiles(picked: LibraryEntry[]) {
		const current = shown?.current;

		if (!picked.length || !current) return;

		change(async (id) => {
			try {
				for (const file of picked) await addVersionFile(id, current.id, file.id);
			} finally {
				await refresh(id);
			}
		}).catch(() => {});
	}

	/** Asks to remove the file from the current version. */
	function askFileRemoval(file: StoredFile) {
		const current = shown?.current;

		if (!current) return;

		askDeletion({
			title: m.delete_title({ name: file.name }),
			description: m.product_file_delete_description(),
			remove: () =>
				change(async (id) => {
					await removeVersionFile(id, current.id, file.id);
					await refresh(id);
				}).catch(failed)
		});
	}

	function askDeletion(target: NonNullable<typeof deletion>) {
		deletion = target;
		deleting = true;
	}

	async function remove() {
		await deletion?.remove();
	}
</script>

<svelte:head>
	<title>{title} · {m.app_name()}</title>
</svelte:head>

<PageHeader {autosave}>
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
</PageHeader>

{#if loadError}
	<div class="p-6">
		<p class="text-sm text-destructive">{ApiError.message(loadError)}</p>
	</div>
{:else if shown && shown.current}
	{const current = $derived(shown.current)}
	<div class="flex flex-col gap-6 p-4 sm:p-6">
		<div class="flex flex-col gap-1">
			<div class="flex flex-wrap items-center gap-2">
				<h1 class="text-xl font-semibold tracking-tight wrap-anywhere">{title}</h1>
				<VersionSelect
					versions={shown.versions.map((item) => item.number)}
					last={shown.record.last_version_number ?? current.number}
					current={current.number}
					onchange={chooseVersion}
					onadd={() => (addingVersion = true)}
					ondelete={askVersionDeletion}
				/>
			</div>
		</div>

		<!-- A field saves when it is left or, for a choice, when it is picked; rows of a table save the same way. -->
		{#if shown.figures}<ProductFigures
				figures={shown.figures}
				variants={shown.variants}
				bind:highlighted
				locate={locateVariant}
				sort={sortVariants}
				sorted={variantView.sort?.column}
			/>{/if}
		<form
			class="flex flex-col gap-6"
			onchange={fieldLeft}
			onsubmit={(event) => event.preventDefault()}
		>
			<Section collapsible bind:open={variantsOpen} title={m.product_variants()}>
				{#snippet actions()}
					<SearchInput bind:value={variantView.search} />
					<ListControls view={variantView} columns={{ available: m.stock_available() }} />
					<StockEnvironment {environments} label={m.atelier_stock_environment()} />
					<Button variant="outline" onclick={() => startVariant()}>
						<PlusIcon />{m.variant_add()}
					</Button>
				{/snippet}
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<SortableHead view={variantView} column="sku" label={m.variant_sku()} />
							<SortableHead view={variantView} column="options" label={m.product_options()} />
							<Table.Head>{m.state()}</Table.Head>
							<SortableHead view={variantView} column="available" label={m.stock_available()} end />
							<SortableHead
								view={variantView}
								column={showVat ? 'ttc' : 'price'}
								label={showVat ? m.product_price_including_vat() : m.product_price()}
								class="w-28"
								end
							/>
							<SortableHead view={variantView} column="cost" label={m.figure_cost()} end />
							<SortableHead
								view={variantView}
								column="direct"
								label={m.variant_margin_direct()}
								hint={marginTarget('direct')}
								end
							/>
							<SortableHead
								view={variantView}
								column="reseller"
								label={m.variant_margin_reseller()}
								hint={marginTarget('reseller')}
								end
							/>
							<Table.Head class="row-actions w-28">
								<span class="sr-only">{m.row_actions()}</span>
							</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each variantView.rows as variant (variant.id)}
							{const figures = $derived(figuresOf(variant))}
							{const balance = $derived(stock.items.get(variant.id))}
							<Table.Row
								id={`variant-${variant.id}`}
								data-state={highlighted.includes(variant.id) ? 'selected' : undefined}
								onpointerenter={() => (highlighted = [variant.id])}
								onpointerleave={() => (highlighted = [])}
								onfocusin={() => (highlighted = [variant.id])}
								onfocusout={() => (highlighted = [])}
								class={variant.archived
									? 'cursor-pointer bg-muted/40 text-muted-foreground'
									: 'cursor-pointer'}
								onclick={(event: MouseEvent) => isRowClick(event) && openVariant(variant)}
							>
								<Table.Cell class="font-mono text-xs">
									<span class="inline-flex items-center gap-2">
										<Thumbnail src={photoOf(variant)} alt={variant.sku} />
										<RowLink href={variantPage(id, variant)}>{variant.sku}</RowLink>
										{#if figures?.complete === false}<Hint
												problem
												hint={m.figure_incomplete()}
											/>{/if}
									</span>
								</Table.Cell>
								<Table.Cell>{optionsOf(variant) || '—'}</Table.Cell>
								<Table.Cell>
									<StateSelect
										state={variant.archived ? 'archived' : 'active'}
										states={variantStates}
										disabled={autosave.status === 'saving'}
										onchange={(state) => setVariantState(variant, state === 'archived')}
									/>
								</Table.Cell>
								{#if !variantView.hidden.has('available')}
									<Table.Cell class="text-right tabular-nums">{availableText(balance)}</Table.Cell>
								{/if}
								<Table.Cell class="text-right tabular-nums">
									{#if showVat}{publicPriceIncludingVat(figures?.price)}{:else}<FigureValue
											value={figures?.price}
										/>{/if}
								</Table.Cell>
								<Table.Cell class="text-right">
									<FigureValue
										value={figures?.manufacturing_cost?.total}
										incomplete={figures?.complete === false}
									/>
								</Table.Cell>
								<MarginCells {figures} />
								<AtelierActions {stock} row={balance}>
									<RowMenu
										onduplicate={() => startVariant(variant)}
										ondelete={() => askVariantDeletion(variant)}
									/>
								</AtelierActions>
							</Table.Row>
						{:else}
							<EmptyRow
								columns={9 - variantView.hidden.size}
								icon={LayersIcon}
								label={m.product_no_variant()}
							/>
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination view={variantView} list="variants" />
			</Section>

			<!-- All but the name, collection and category belongs to the chosen version, the current one. -->
			<!-- Cards share the line on a large screen and stack on a small one. -->
			<div class="grid gap-6 xl:grid-cols-3">
				<Section title={m.section_information_and_making()} padded class="min-w-0 xl:col-span-2">
					<Field.Group class="flex-1">
						<ProductFields
							bind:form
							categories={names.categories}
							collections={names.collections}
							{environments}
							onchange={save}
							fill
							labourCost={shown.figures?.labour_cost}
						/>
					</Field.Group>
				</Section>
				<Section title={m.section_model()} class="min-w-0">
					{#snippet actions()}
						<Button variant="outline" onclick={() => (pickingModel = true)}>
							{#if shown?.model}<FileUpIcon />{m.replace()}{:else}<PlusIcon
								/>{m.product_model_add()}{/if}
						</Button>
					{/snippet}
					{#if shown.model}
						<ModelCard file={shown.model} onpreview={() => (previewing = true)} />
					{:else}
						<EmptyState class="flex-1" icon={BoxIcon} label={m.file_library_no_model()} />
					{/if}
					<LibraryPicker
						bind:open={pickingModel}
						field="assembled_model"
						description={title}
						onpick={([file]: LibraryEntry[]) => setModel(file.id)}
					/>
				</Section>
				<Section title={m.product_options()} class="min-w-0 xl:col-span-2">
					{#snippet actions()}
						<Button
							variant="outline"
							onclick={() => (newOption = { name: '', source: '', values: [] })}
						>
							<PlusIcon />{m.option_add()}
						</Button>
					{/snippet}
					{#if options.length}
						<Table.Root>
							<Table.Header>
								<Table.Row>
									<Table.Head class="w-40 min-w-32">
										{m.option_source()}
									</Table.Head>
									<Table.Head class="w-40 min-w-32">
										<Field.Label for="option-0-name" hint={m.option_name_hint()}>
											{m.option_name()}
										</Field.Label>
									</Table.Head>
									<Table.Head class="min-w-44">{m.option_values()}</Table.Head>
									<Table.Head class="w-16">
										<span class="sr-only">{m.row_actions()}</span>
									</Table.Head>
								</Table.Row>
							</Table.Header>
							<Table.Body>
								{#each options as option, row (option)}
									<Table.Row class={editableRow}>
										<Table.Cell>{option.source}</Table.Cell>
										<Table.Cell>
											<Input
												id={`option-${row}-name`}
												aria-label={m.option_name()}
												bind:value={option.name}
												onchange={() => saveName(option)}
											/>
										</Table.Cell>
										<Table.Cell>
											{@render optionValues(option, `option-${row}-values`, false)}
										</Table.Cell>
										<Table.Cell>
											<RowEditActions pending={false} onremove={() => askOptionRemoval(option)} />
										</Table.Cell>
									</Table.Row>
								{/each}
							</Table.Body>
						</Table.Root>
					{:else}
						<EmptyState class="flex-1" icon={Settings2Icon} label={m.product_no_option()} />
					{/if}
				</Section>
				<Section title={m.product_files()} class="min-w-0">
					{#snippet actions()}
						<Button variant="outline" onclick={() => (pickingFiles = true)}>
							<PlusIcon />{m.product_file_add()}
						</Button>
					{/snippet}
					<LibraryPicker
						bind:open={pickingFiles}
						field="attachment"
						multiple
						exclude={shown.files.map((file) => file.id)}
						description={title}
						onpick={addFiles}
					/>
					<LibraryPicker
						bind:open={pickingReplacement}
						field="attachment"
						exclude={shown.files.map((file) => file.id)}
						description={replacing?.name}
						onpick={([file]: LibraryEntry[]) => replaceVersionFile(file.id)}
					/>
					{#if shown.files.length}
						<!-- Compact, so it fits a third of the page: the name, then its type, size and date. -->
						<Table.Root class="min-w-60 table-fixed">
							<Table.Body>
								{#each shown.files as file (file.id)}
									<Table.Row>
										<Table.Cell>
											<span class="flex min-w-0 flex-col gap-1">
												<span class="truncate font-medium">{file.name}</span>
												<span
													class="flex flex-wrap items-center gap-1 text-xs whitespace-normal text-muted-foreground"
												>
													<Badge variant="secondary">{fileTypeLabel(file.file_type)}</Badge>
													{m.piece_file_details({
														size: formatFileSize(file.size),
														date: day.format(new Date(file.added_at))
													})}
												</span>
											</span>
										</Table.Cell>
										<Table.Cell class="w-36">
											<RowEditActions pending={false} onremove={() => askFileRemoval(file)}>
												<IconButton label={m.download()} href={fileContent(file.id)} download="">
													<DownloadIcon />
												</IconButton>
												<IconButton
													label={m.replace()}
													onclick={() => {
														replacing = file;
														pickingReplacement = true;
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
		</form>
	</div>
{/if}

<!-- An option takes its values from its attribute, where their SKU codes are set once for every product. -->
{#snippet optionValues(option: OptionRow, id: string, pending: boolean)}
	<ValuePicker
		{id}
		label={m.option_values()}
		chosen={option.values}
		options={attributeNamed(option.source)?.values.map((item) => item.name) ?? []}
		placeholder={m.recipe_choose()}
		ontoggle={(value: string, picked: boolean) => toggleValue(option, value, picked, pending)}
		oncreate={(name: string) => createValue(option.source, name)}
	/>
{/snippet}

<Dialog.Root open={newOption !== null} onOpenChange={(open) => !open && (newOption = null)}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{m.option_add()}</Dialog.Title>
			<Dialog.Description>{m.option_name_hint()}</Dialog.Description>
		</Dialog.Header>
		{#if newOption}
			{const option = $derived(newOption)}
			<Dialog.Body>
				<Field.Group>
					<div class="grid gap-4 sm:grid-cols-2">
						<Field.Field>
							<Field.Label for="option-new-source" required>{m.option_source()}</Field.Label>
							<CreatableCombobox
								id="option-new-source"
								required
								bind:value={() => option.source, (value) => chooseSource(option, value)}
								options={attributes.map((item) => item.name)}
								placeholder={m.recipe_choose()}
								oncreate={createAttribute}
							/>
						</Field.Field>
						<Field.Field>
							<Field.Label for="option-new-name" required>{m.option_name()}</Field.Label>
							<Input id="option-new-name" required bind:value={option.name} />
						</Field.Field>
					</div>
					{#if option.source}
						<Field.Field>
							<Field.Label for="option-new-values" required>{m.option_values()}</Field.Label>
							{@render optionValues(option, 'option-new-values', true)}
						</Field.Field>
					{/if}
				</Field.Group>
			</Dialog.Body>
			<Dialog.Footer>
				<Dialog.Close>
					{#snippet child({ props })}
						<Button variant="outline" {...props}>{m.cancel()}</Button>
					{/snippet}
				</Dialog.Close>
				<Button
					disabled={!option.name.trim() || !option.source || !option.values.length}
					onclick={confirmOption}
				>
					{m.create()}
				</Button>
			</Dialog.Footer>
		{/if}
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root open={creating !== null} onOpenChange={(isOpen) => !isOpen && (creating = null)}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{creating?.source ? m.duplicate() : m.variant_add()}</Dialog.Title>
			<Dialog.Description>
				{creating?.source ? m.duplicate_description() : m.create_essentials()}
			</Dialog.Description>
		</Dialog.Header>
		<Dialog.Body>
			<Field.Group>
				<VariantFields
					part="main"
					bind:form={draftVariant}
					bind:values={draftValues}
					options={variantChoices}
					{suggestion}
					onchange={previewSku}
				/>
				<Field.Field>
					<Field.Label for="variant-sku" hint={m.variant_sku_hint()}>{m.variant_sku()}</Field.Label>
					<ShownValue
						id="variant-sku"
						class="font-mono"
						value={skuPreview && skuPreview.status !== 'none' ? skuPreview.sku : ''}
						invalid={valuesTaken}
					/>
					{#if valuesTaken}<Field.Error>{m.variant_sku_taken()}</Field.Error>{/if}
				</Field.Field>
				{#if creating?.source}
					<Field.Field orientation="horizontal">
						<Checkbox id="variant-copy-characteristics" bind:checked={copyCharacteristics} />
						<Field.Label for="variant-copy-characteristics">
							{m.variant_copy_characteristics()}
						</Field.Label>
					</Field.Field>
					<Field.Field orientation="horizontal">
						<Checkbox id="variant-copy-recipe" bind:checked={copyRecipe} />
						<Field.Label for="variant-copy-recipe">{m.variant_copy_recipe()}</Field.Label>
					</Field.Field>
				{:else if shown && shown.variants.length > 0}
					{const startingVariant = $derived(
						shown.variants.find((variant) => String(variant.id) === recipeSource)
					)}
					<Field.Field>
						<Field.Label for="variant-recipe-source">{m.variant_recipe_source()}</Field.Label>
						<Select.Root type="single" bind:value={recipeSource}>
							<Select.Trigger id="variant-recipe-source" class="w-full">
								{#if startingVariant}
									<span class="font-mono">{startingVariant.sku}</span>
								{:else}
									{m.variant_recipe_empty()}
								{/if}
							</Select.Trigger>
							<Select.Content>
								<Select.Item value="" label={m.variant_recipe_empty()} />
								{#each shown.variants as variant (variant.id)}
									<Select.Item value={String(variant.id)} label={variant.sku} class="font-mono" />
								{/each}
							</Select.Content>
						</Select.Root>
					</Field.Field>
				{/if}
				{#if suggestion}
					<SuggestedPriceFigure {suggestion} />
				{:else if suggestionError}
					<Field.Error>{suggestionError}</Field.Error>
				{/if}
			</Field.Group>
		</Dialog.Body>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={createVariant} disabled={!creatable}>{m.create()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={addingVersion}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{m.piece_version_add()}</Dialog.Title>
			<Dialog.Description>{m.product_version_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Dialog.Body>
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
		</Dialog.Body>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={addVersion}>
				{m.create()}
			</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={previewing}>
	<Dialog.Content class="sm:max-w-3xl">
		{const format = $derived(modelFormat(shown?.model?.extension))}
		<Dialog.Header>
			<Dialog.Title>{previewTitle}</Dialog.Title>
			<Dialog.Description>
				{format ? m.piece_preview_description() : m.model_no_preview()}
			</Dialog.Description>
		</Dialog.Header>
		{#if shown?.model && format}
			<ModelViewer
				url={fileContent(shown.model.id)}
				{format}
				label={previewTitle}
				class="aspect-video"
			/>
		{:else}
			<div
				class="grid aspect-video place-items-center rounded-lg border border-dashed bg-muted text-sm text-muted-foreground"
			>
				<BoxIcon class="size-6" />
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

{#if versionConfirmation}
	<DeletionDialog bind:open={confirmingVersion} {...versionConfirmation} />
{/if}
