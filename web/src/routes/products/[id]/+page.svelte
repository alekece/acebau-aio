<script lang="ts">
	import FileTextIcon from '@lucide/svelte/icons/file-text';
	import LayersIcon from '@lucide/svelte/icons/layers';
	import ListTreeIcon from '@lucide/svelte/icons/list-tree';
	import DownloadIcon from '@lucide/svelte/icons/download';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';
	import FileUpIcon from '@lucide/svelte/icons/file-up';
	import BoxIcon from '@lucide/svelte/icons/box';
	import { untrack } from 'svelte';
	import { toast } from 'svelte-sonner';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { ApiError } from '#lib/api/errors.js';
	import { api } from '#lib/api/client.js';
	import { fileSize } from '#lib/format.js';
	import Big from 'big.js';
	import FigureValue from '../FigureValue.svelte';
	import ProductFigures from '../ProductFigures.svelte';
	import MarginCells from '../MarginCells.svelte';
	import Hint from '#lib/components/Hint.svelte';
	import type { VersionFigures } from '../products.js';
	import { modelFormat } from '#lib/model-format.js';
	import { Autosave, fresh, settled } from '#lib/autosave.svelte.js';
	import ShownValue from '#lib/components/ShownValue.svelte';
	import VersionSelect from '#lib/components/VersionSelect.svelte';
	import FilePicker from '#lib/components/FilePicker.svelte';
	import EmptyRow from '#lib/components/EmptyRow.svelte';
	import EmptyState from '#lib/components/EmptyState.svelte';
	import AddRow from '#lib/components/AddRow.svelte';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import FileDrop from '#lib/components/FileDrop.svelte';
	import LibraryPicker from '#lib/components/LibraryPicker.svelte';
	import IconButton from '#lib/components/IconButton.svelte';
	import ModelCard from '#lib/components/ModelCard.svelte';
	import ModelViewer from '#lib/components/ModelViewer.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import RowEditActions from '#lib/components/RowEditActions.svelte';
	import RowLink from '#lib/components/RowLink.svelte';
	import RowMenu from '#lib/components/RowMenu.svelte';
	import SaveStatus from '#lib/components/SaveStatus.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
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
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { editableRow, requiredCell } from '#lib/editable-row.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';

	import { fileContent, readFile, replaceFile, type StoredFile } from '../../components/pieces.js';
	import type { Environment } from '../../machines/machines.js';
	import { addEntry, addReferential } from '../../settings/referentials.js';
	import ProductFields from '../ProductFields.svelte';
	import {
		addOption,
		addVariant,
		addVersionFile,
		attachModel,
		changeOption,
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
		previewVariantSku,
		productForm,
		productName,
		readVersionFigures,
		marginTarget,
		removeVersionFile,
		valueNames,
		variantOptions,
		variantPage,
		type Attribute,
		type ProductForm,
		type ProductRecord,
		type ProductVariant,
		type ProductVariantValue,
		type ProductVersion,
		type ProductVersionOption,
		type SkuPreview,
		type VersionFile,
		type Vocabularies
	} from '../products.js';
	import VariantFields from '../VariantFields.svelte';

	const day = new Intl.DateTimeFormat(getLocale(), { dateStyle: 'short' });

	/** The fields of the form, by the identifier of their input, with the part of the product each one changes. */
	const FIELDS = {
		'product-name': 'name',
		'product-price': 'price',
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
		files: VersionFile[];
		options: ProductVersionOption[];
		variants: ProductVariant[];
	};

	/**
	 * An option as its row edits it: its name, its attribute and its values by name, with its identifier once saved.
	 */
	type OptionRow = { id?: number; name: string; source: string; values: string[] };

	const id = $derived(Number(page.params.id));
	let shown = $state<ShownProduct>();
	let vocabularies = $state<Vocabularies>({ categories: [], collections: [], fileTypes: [] });
	let environments = $state<Environment[]>([]);
	// The names the fields offer, which a name typed in them joins.
	let names = $state<{ categories: string[]; collections: string[]; fileTypes: string[] }>({
		categories: [],
		collections: [],
		fileTypes: []
	});
	let form = $state<ProductForm>({
		category: '',
		collection: '',
		name: '',
		price: '',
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

	const variantView = new TableView(
		() => shown?.variants ?? [],
		{
			sku: (variant) => variant.sku,
			options: (variant) => optionsOf(variant),
			price: (variant) => new Big(figuresOf(variant)?.price ?? '0')
		},
		'table'
	);

	// The title shows the saved name: it changes once the field is left, not at each key.
	let title = $state('');
	let newOption = $state<OptionRow | null>(null);
	let modelInput = $state<HTMLInputElement | null>(null);
	let fileInput = $state<HTMLInputElement | null>(null);
	let pickingModel = $state(false);
	let pickingFile = $state(false);
	let replacing: VersionFile | null = null;
	let previewing = $state(false);
	// What the variant dialog creates: a new variant, or a copy of its source.
	let creating = $state<{ source?: ProductVariant } | null>(null);
	let draftValues = $state<ProductVariantValue[]>([]);
	// The SKU the draft's values make, unknown until the API tells it.
	let skuPreview = $state<SkuPreview>();
	let previews = 0;
	let copyCharacteristics = $state(true);
	let copyRecipe = $state(true);
	// The variant whose recipe a new variant starts from, by identifier; empty for an empty recipe.
	let recipeSource = $state('');

	const valuesTaken = $derived(skuPreview?.status === 'values_taken');
	// Adding a variant gives it the SKU its values make, so it needs values making one no other variant takes.
	const creatable = $derived(skuPreview?.status === 'free' || skuPreview?.status === 'numbered');
	let addingFile = $state(false);
	let newFile = $state<File | null>(null);
	let fileType = $state('');
	let addingVersion = $state(false);
	let copyDetails = $state(true);
	let copyVariants = $state(true);
	// The price of a new version that does not take the previous one's.
	let newPrice = $state('');
	let deletion = $state<{
		title: string;
		description: string;
		alsoDeleted?: string[];
		/** The other versions, one of which becomes current in place of the deleted current version. */
		replacing?: { versions: ProductVersion[]; chosen: string };
		remove: () => unknown;
	}>();
	let deleting = $state(false);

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
		vocabularies = read;
		names = {
			categories: read.categories.map((entry) => entry.name),
			collections: read.collections.map((entry) => entry.name),
			fileTypes: read.fileTypes.map((entry) => entry.name)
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
	 * another version became current: then its price, divider, description and options show.
	 */
	async function refresh(id: number) {
		const read = await readProduct(id);

		if (shown?.id !== id || !saved) return;

		const switched = shown.current?.id !== read.current?.id;

		if (switched) {
			const { price, divider, labour_time, environment_id, description } = productForm(
				read.record,
				'',
				'',
				read.current
			);
			const fields = { price, divider, labour_time, environment_id, description };

			Object.assign(form, fields);
			Object.assign(saved, fields);
		}
		shown = read;
		if (switched) showOptions(read.options);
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
				price: { price: current.price },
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

	function startVersion() {
		newPrice = shown?.current?.price ?? '';
		addingVersion = true;
	}

	/**
	 * Adds the product's next version at the price entered, which becomes current, starting from the description and
	 * files of the current one when asked, and from its options and variants.
	 */
	async function addVersion() {
		const details = copyDetails;
		const variants = copyVariants;
		const price = newPrice;

		await change(async (id) => {
			await ApiError.unwrap(
				api.POST('/api/products/{product_id}/versions', {
					params: { path: { product_id: id } },
					body: {
						price,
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

	/** Asks to delete the version shown; the confirmation deletes that version even if another became current since. */
	function askVersionDeletion() {
		const current = shown?.current;

		if (!shown || !current) return;

		const others = shown.versions.filter((item) => item.id !== current.id);
		const replacing = others.length > 0 ? { versions: others, chosen: '' } : undefined;

		askDeletion({
			title: m.delete_title({ name: `${title} v${current.number}` }),
			description: replacing
				? m.product_version_delete_description()
				: m.product_version_delete_last(),
			alsoDeleted: shown.variants.map((variant) => variant.sku),
			replacing,
			remove: () => {
				const replacement = deletion?.replacing?.chosen;

				return change((id) =>
					deleteVersion(id, current.id, replacement ? Number(replacement) : undefined)
				).catch(failed);
			}
		});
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

	/** Takes the file as the 3D model of the current version, or in place of its model. */
	function setModel(file: File) {
		const current = shown?.current;
		const model = shown?.model;

		if (!current) return;

		change(async (id) => {
			if (model) await replaceFile(model.id, file);
			else await attachModel(id, current.id, file);
			await refresh(id);
		}).catch(() => {});
	}

	/** Puts the chosen file in place of the one being replaced, keeping its type. */
	function replaceVersionFile(file: File) {
		const target = replacing;

		replacing = null;
		if (!target) return;

		change(async (id) => {
			await replaceFile(target.id, file);
			await refresh(id);
		}).catch(() => {});
	}

	/** Opens the dialog with the first value of each option, or the values of the variant to copy. */
	function startVariant(source?: ProductVariant) {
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
		const copied = { characteristics: copyCharacteristics, recipe: copyRecipe };
		const startingRecipe = recipeSource === '' ? null : Number(recipeSource);

		if (!shown || !current) return;

		const created = await (
			source
				? copyVariant(shown.id, current.id, source.id, values, copied)
				: addVariant(shown.id, current.id, values, startingRecipe)
		).catch(failed);

		creating = null;
		openVariant(created);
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

	function startFile() {
		newFile = null;
		fileType = names.fileTypes[0] ?? '';
		addingFile = true;
	}

	/** Adds the chosen file to the current version with its type. */
	async function addFile() {
		const file = newFile;
		const type = fileType;
		const current = shown?.current;

		if (!file || !current) return;

		await change(async (id) => {
			await addVersionFile(id, current.id, file, type);
			await refresh(id);
			showVocabularies(await listVocabularies());
		}).catch(failed);
		setTimeout(() => (addingFile = false), 500);
	}

	/** Asks to remove the file from the current version; removing it deletes it for good. */
	function askFileRemoval(file: VersionFile) {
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

<header class="flex h-12 items-center gap-2 border-b px-4">
	<Sidebar.Trigger class="-ml-1" aria-label={m.nav_toggle()} />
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
	<SaveStatus {autosave} />
</header>

{#if loadError}
	<main class="p-6">
		<p class="text-sm text-destructive">{ApiError.message(loadError)}</p>
	</main>
{:else if shown && shown.current}
	{@const current = shown.current}
	<main class="flex flex-col gap-8 p-6">
		<div class="flex flex-col gap-1">
			<div class="flex items-center gap-2">
				<h1 class="text-xl font-semibold tracking-tight">{title}</h1>
				<VersionSelect
					versions={shown.versions.map((item) => item.number)}
					last={shown.record.last_version_number ?? current.number}
					current={current.number}
					onchange={chooseVersion}
				/>
				<IconButton
					label={m.piece_version_delete()}
					tone="destructive"
					onclick={askVersionDeletion}
				>
					<Trash2Icon />
				</IconButton>
				<Button class="ml-auto" onclick={startVersion}>
					<PlusIcon />{m.piece_version_add()}
				</Button>
			</div>
			{#if autosave.status === 'failed'}
				<p class="text-sm text-destructive">
					{autosave.error ? ApiError.message(autosave.error) : m.autosave_failed_hint()}
				</p>
			{/if}
		</div>

		<!-- A field saves when it is left or, for a choice, when it is picked; rows of a table save the same way. -->
		{#if shown.figures}<ProductFigures figures={shown.figures} />{/if}
		<form
			class="flex flex-col gap-8"
			onchange={fieldLeft}
			onsubmit={(event) => event.preventDefault()}
		>
			<!-- All but the name, collection and category belongs to the chosen version, the current one. -->
			<!-- Cards share the line on a large screen and stack on a small one. -->
			<div class="grid gap-8 xl:grid-cols-3">
				<Section title={m.section_price_and_making()} padded class="xl:col-span-2">
					<Field.Group>
						<ProductFields
							bind:form
							categories={names.categories}
							collections={names.collections}
							{environments}
							labourCost={shown.figures?.labour_cost}
							resellerPrice={shown.figures?.version_reseller_price}
							onchange={save}
							part="price"
						/>
					</Field.Group>
				</Section>
				<Section
					title={m.section_model()}
					framed={import.meta.env.DEV || Boolean(shown.model)}
					class="xl:row-span-2"
				>
					{#snippet actions()}
						{#if import.meta.env.DEV}
							<Button variant="outline" onclick={() => (pickingModel = true)}>
								{#if shown?.model}<FileUpIcon />{m.replace()}{:else}<PlusIcon
									/>{m.product_file_add()}{/if}
							</Button>
						{/if}
					{/snippet}
					<FilePicker
						bind:input={modelInput}
						accept=".3mf,.step,.stp,.stl"
						label={m.replace()}
						onfile={setModel}
					/>
					{#if shown.model}
						<ModelCard
							thumbnail={shown.variants[0] && photoOf(shown.variants[0])}
							file={shown.model.name}
							size={fileSize(Number(shown.model.size))}
							added={day.format(new Date(shown.model.added_at))}
							download={fileContent(shown.model.id)}
							onpreview={() => (previewing = true)}
							onreplace={import.meta.env.DEV ? undefined : () => modelInput?.click()}
						/>
					{:else if import.meta.env.DEV}
						<EmptyState class="flex-1" icon={BoxIcon} label={m.file_library_no_model()} />
					{:else}
						<div class="flex flex-1">
							<FileDrop
								class="min-h-64 flex-1"
								accept=".3mf,.step,.stp,.stl"
								label={m.product_model_drop()}
								hint={m.file_formats_model()}
								onfile={setModel}
							/>
						</div>
					{/if}
					{#if import.meta.env.DEV}
						<LibraryPicker bind:open={pickingModel} field="model" />
					{/if}
				</Section>
				<Section title={m.section_information()} padded class="xl:col-span-2">
					<Field.Group class="flex-1">
						<ProductFields
							bind:form
							categories={names.categories}
							collections={names.collections}
							{environments}
							onchange={save}
							fill
							part="identity"
						/>
					</Field.Group>
				</Section>
				<Section title={m.product_options()} class="xl:col-span-2">
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<Table.Head class="w-56 min-w-56">
									{m.option_source()}
								</Table.Head>
								<Table.Head class="w-56 min-w-56">
									<Field.Label for="option-0-name" hint={m.option_name_hint()}>
										{m.option_name()}
									</Field.Label>
								</Table.Head>
								<Table.Head class="min-w-64">{m.option_values()}</Table.Head>
								<Table.Head class="w-28 min-w-28">
									<span class="sr-only">{m.row_actions()}</span>
								</Table.Head>
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each options as option, row (option)}
								{@render optionRow(option, `option-${row}`, false)}
							{:else}
								{#if !newOption}
									<EmptyRow columns={4} icon={ListTreeIcon} label={m.product_no_option()} />
								{/if}
							{/each}
							{#if newOption}
								{@render optionRow(newOption, 'option-new', true)}
							{:else}
								<AddRow
									columns={4}
									label={m.option_add()}
									onclick={() => (newOption = { name: '', source: '', values: [] })}
								/>
							{/if}
						</Table.Body>
					</Table.Root>
				</Section>
				<Section title={m.product_files()}>
					{#snippet actions()}
						<Button
							variant="outline"
							onclick={() => (import.meta.env.DEV ? (pickingFile = true) : startFile())}
						>
							<PlusIcon />{m.product_file_add()}
						</Button>
					{/snippet}
					<FilePicker bind:input={fileInput} label={m.replace()} onfile={replaceVersionFile} />
					{#if import.meta.env.DEV}
						<LibraryPicker bind:open={pickingFile} field="attachment" multiple />
					{/if}
					{#if shown.files.length}
						<!-- Compact, so it fits a third of the page: the name, then its type, size and date. -->
						<Table.Root>
							<Table.Body>
								{#each shown.files as file (file.id)}
									{@const type = entryName(vocabularies.fileTypes, file.typeId)}
									<Table.Row>
										<Table.Cell>
											<span class="flex min-w-0 flex-col gap-1">
												<span class="truncate font-medium">{file.name}</span>
												<span class="flex items-center gap-2 text-xs text-muted-foreground">
													{#if type}
														<Badge variant="secondary">{type}</Badge>
													{/if}
													{m.piece_file_details({
														size: fileSize(Number(file.size)),
														date: day.format(new Date(file.added_at))
													})}
												</span>
											</span>
										</Table.Cell>
										<Table.Cell class="w-28">
											<RowEditActions pending={false} onremove={() => askFileRemoval(file)}>
												<IconButton label={m.download()} href={fileContent(file.id)} download="">
													<DownloadIcon />
												</IconButton>
												<IconButton
													label={m.replace()}
													onclick={() => {
														replacing = file;
														fileInput?.click();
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

			<Section collapsible title={m.product_variants()}>
				{#snippet actions()}
					<SearchInput bind:value={variantView.search} />
					<Button variant="outline" onclick={() => startVariant()}>
						<PlusIcon />{m.variant_add()}
					</Button>
				{/snippet}
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head class="w-14">
								<span class="sr-only">{m.variant_photo()}</span>
							</Table.Head>
							<SortableHead view={variantView} column="sku" label={m.variant_sku()} />
							<SortableHead view={variantView} column="options" label={m.product_options()} />
							<SortableHead
								view={variantView}
								column="price"
								label={m.product_price()}
								class="w-28"
								end
							/>
							<Table.Head class="text-right">{m.figure_cost()}</Table.Head>
							<Table.Head class="text-right" hint={marginTarget('direct')}>
								{m.variant_margin_direct()}
							</Table.Head>
							<Table.Head class="text-right" hint={marginTarget('reseller')}>
								{m.variant_margin_reseller()}
							</Table.Head>
							<Table.Head class="w-28"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each variantView.rows as variant (variant.id)}
							{@const figures = figuresOf(variant)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) => isRowClick(event) && openVariant(variant)}
							>
								<Table.Cell>
									<Thumbnail src={photoOf(variant)} alt={variant.sku} />
								</Table.Cell>
								<Table.Cell class="font-mono text-xs">
									<span class="inline-flex items-center gap-1.5">
										<RowLink href={variantPage(id, variant)}>{variant.sku}</RowLink>
										{#if figures?.complete === false}<Hint
												problem
												hint={m.figure_incomplete()}
											/>{/if}
									</span>
								</Table.Cell>
								<Table.Cell>{optionsOf(variant)}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									<FigureValue value={figures?.price} />
								</Table.Cell>
								<Table.Cell class="text-right">
									<FigureValue
										value={figures?.manufacturing_cost?.total}
										incomplete={figures?.complete === false}
									/>
								</Table.Cell>
								<MarginCells {figures} />
								<Table.Cell>
									<RowMenu
										onduplicate={() => startVariant(variant)}
										ondelete={() => askVariantDeletion(variant)}
									/>
								</Table.Cell>
							</Table.Row>
						{:else}
							<EmptyRow columns={8} icon={LayersIcon} label={m.product_no_variant()} />
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination view={variantView} />
			</Section>
		</form>
	</main>
{/if}

<!-- An option takes its values from its attribute, where their SKU codes are set once for every product. -->
{#snippet optionRow(option: OptionRow, id: string, pending: boolean)}
	<Table.Row class={editableRow} data-pending={pending || undefined}>
		<Table.Cell class={requiredCell(pending)}>
			<!-- A saved option keeps its attribute. -->
			{#if pending}
				<CreatableCombobox
					id={`${id}-source`}
					label={m.option_source()}
					bind:value={() => option.source, (value) => chooseSource(option, value)}
					options={attributes.map((item) => item.name)}
					placeholder={m.recipe_choose()}
					oncreate={createAttribute}
				/>
			{:else}
				<span class="px-1">{option.source}</span>
			{/if}
		</Table.Cell>
		<Table.Cell class={requiredCell(pending)}>
			<Input
				id={`${id}-name`}
				aria-label={m.option_name()}
				bind:value={option.name}
				onchange={() => !pending && saveName(option)}
			/>
		</Table.Cell>
		<Table.Cell class={requiredCell(pending)}>
			<ValuePicker
				id={`${id}-values`}
				label={m.option_values()}
				chosen={option.values}
				options={attributeNamed(option.source)?.values.map((item) => item.name) ?? []}
				placeholder={m.recipe_choose()}
				ontoggle={(value: string, picked: boolean) => toggleValue(option, value, picked, pending)}
				oncreate={(name: string) => createValue(option.source, name)}
			/>
		</Table.Cell>
		<Table.Cell>
			<RowEditActions
				{pending}
				ready={Boolean(option.name.trim() && option.source && option.values.length)}
				onconfirm={confirmOption}
				oncancel={() => (newOption = null)}
				onremove={() => askOptionRemoval(option)}
			/>
		</Table.Cell>
	</Table.Row>
{/snippet}

<Dialog.Root open={creating !== null} onOpenChange={(isOpen) => !isOpen && (creating = null)}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{creating?.source ? m.duplicate() : m.variant_add()}</Dialog.Title>
			<Dialog.Description>
				{creating?.source ? m.duplicate_description() : m.create_essentials()}
			</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<VariantFields bind:values={draftValues} options={variantChoices} onchange={previewSku} />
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
				{@const startingVariant = shown.variants.find(
					(variant) => String(variant.id) === recipeSource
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
		</Field.Group>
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

<Dialog.Root bind:open={addingFile}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{m.product_file_add()}</Dialog.Title>
			<Dialog.Description>{m.product_file_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<Field.Field>
				<Field.Label for="file-input" required>{m.product_file()}</Field.Label>
				<FileDrop
					id="file-input"
					required
					label={m.file_drop()}
					onfile={(file: File) => (newFile = file)}
				/>
			</Field.Field>
			<Field.Field>
				<Field.Label for="file-kind" required>{m.product_file_kind()}</Field.Label>
				<CreatableCombobox
					required
					id="file-kind"
					bind:value={fileType}
					options={names.fileTypes}
					placeholder={m.product_file_kind_choose()}
					oncreate={(name: string) => names.fileTypes.push(name)}
				/>
			</Field.Field>
		</Field.Group>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={addFile} disabled={!newFile || !fileType}>{m.create()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={addingVersion}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{m.piece_version_add()}</Dialog.Title>
			<Dialog.Description>{m.product_version_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<Field.Field>
				<Field.Label for="version-price" required>{m.product_price()}</Field.Label>
				<QuantityInput
					id="version-price"
					required
					bind:value={newPrice}
					units={[{ label: m.unit_excluding_vat(), factor: 1 }]}
				/>
			</Field.Field>
			<Field.Field orientation="horizontal">
				<Checkbox id="version-copy-details" bind:checked={copyDetails} />
				<Field.Label for="version-copy-details">{m.product_version_copy_details()}</Field.Label>
			</Field.Field>
			<Field.Field orientation="horizontal">
				<Checkbox id="version-copy" bind:checked={copyVariants} />
				<Field.Label for="version-copy">{m.product_version_copy()}</Field.Label>
			</Field.Field>
		</Field.Group>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={addVersion} disabled={!newPrice}>
				{m.create()}
			</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={previewing}>
	<Dialog.Content class="sm:max-w-3xl">
		{@const format = shown?.model && modelFormat(shown.model.name)}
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
	disabled={deletion?.replacing?.chosen === ''}
	action={remove}
>
	{#if deletion?.replacing}
		{@const replacing = deletion.replacing}
		<Field.Field>
			<Field.Label for="version-replacement" required>
				{m.version_replacement()}
			</Field.Label>
			<Select.Root type="single" bind:value={replacing.chosen}>
				<Select.Trigger id="version-replacement" class="w-full">
					{@const chosen = replacing.versions.find((item) => String(item.id) === replacing.chosen)}
					{chosen ? `v${chosen.number}` : m.recipe_choose()}
				</Select.Trigger>
				<Select.Content>
					{#each replacing.versions as version (version.id)}
						<Select.Item value={String(version.id)} label={`v${version.number}`} />
					{/each}
				</Select.Content>
			</Select.Root>
		</Field.Field>
	{/if}
</DeleteDialog>
