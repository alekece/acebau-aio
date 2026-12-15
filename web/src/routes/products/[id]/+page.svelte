<script lang="ts">
	import TriangleAlertIcon from '@lucide/svelte/icons/triangle-alert';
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
	import { euros, fileSize } from '#lib/format.js';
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
	import Figure from '#lib/components/Figure.svelte';
	import HintedLabel from '#lib/components/HintedLabel.svelte';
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
	import { SHOWN_COST, spread } from '#lib/cost.js';
	import { editableRow, requiredCell } from '#lib/editable-row.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { isRowClick } from '#lib/row-click.js';
	import { TableView } from '#lib/table-view.svelte.js';

	import { fileContent, readFile, replaceFile, type StoredFile } from '../../components/pieces.js';
	import { addEntry, addReferential } from '../../settings/referentials.js';
	import {
		blankVariant,
		currentVersion,
		manufacturingOf,
		marginsOf,
		variantIncomplete,
		resellerPrice,
		distinctSku,
		skuOf,
		standIns,
		syncStandIn,
		type ProductOption,
		type Variant
	} from '../example.svelte.js';
	import ProductFields from '../ProductFields.svelte';
	import {
		addOption,
		addVersionFile,
		attachModel,
		changeOption,
		deleteOption,
		entryName,
		listAttributes,
		listOptions,
		listVersionFiles,
		listVocabularies,
		optional,
		productForm,
		productName,
		removeVersionFile,
		type Attribute,
		type ProductForm,
		type ProductRecord,
		type ProductVersion,
		type ProductVersionOption,
		type VersionFile,
		type Vocabularies
	} from '../products.js';
	import VariantFields from '../VariantFields.svelte';

	const euro = euros();
	const percent = new Intl.NumberFormat(getLocale(), {
		style: 'percent',
		maximumFractionDigits: 1
	});
	const day = new Intl.DateTimeFormat(getLocale(), { dateStyle: 'short' });

	/** The fields of the form, by the identifier of their input, with the part of the product each one changes. */
	const FIELDS = {
		'product-name': 'name',
		'product-price': 'price',
		'product-divider': 'divider',
		'product-description': 'description'
	} as const satisfies Record<string, keyof ProductForm>;

	// Each change is sent as soon as it is made; the variants stay on this page until the API serves them.
	const autosave = new Autosave(() => Promise.resolve());

	/** A product as its page shows it: its versions, and the current version with its 3D model, files and options. */
	type ShownProduct = {
		id: number;
		record: ProductRecord;
		versions: ProductVersion[];
		current: ProductVersion | null;
		model?: StoredFile;
		files: VersionFile[];
		options: ProductVersionOption[];
	};

	/** An option as its row edits it, its attribute and values by name, with its identifier once saved. */
	type OptionRow = ProductOption & { id?: number };

	const id = $derived(Number(page.params.id));
	let shown = $state<ShownProduct>();
	let vocabularies = $state<Vocabularies>({ categories: [], collections: [], fileTypes: [] });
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
		description: ''
	});
	// The fields as last saved, so a save sends only what changed since.
	let saved: ProductForm | undefined;
	let loadError = $state<unknown>();
	let loads = 0;
	let attributes = $state<Attribute[]>([]);
	// The options of the current version, which its variants follow by name.
	let options = $state<OptionRow[]>([]);

	// The stand-in holds the variants of the current version until the API serves them.
	const standIn = $derived(shown && standIns[shown.id]);
	const version = $derived(standIn && currentVersion(standIn));

	const priceOf = (variant: Variant) => Number(variant.price || version?.price);

	// What the API calculates for the version; each figure spans its variants, from the lowest to the highest.
	const figures = $derived.by(() => {
		return (
			version && [
				{ label: m.product_variants(), value: String(version.variants.length) },
				{
					label: m.product_price(),
					value: version.variants.length
						? spread(version.variants.map(priceOf), euro)
						: euro.format(Number(version.price)),
					detail: [
						{
							label: m.product_reseller_price(),
							value: version.variants.length
								? spread(
										version.variants.map((variant) => resellerPrice(version, variant)),
										euro
									)
								: euro.format(resellerPrice(version))
						}
					]
				},
				{
					label: m.variant_manufacturing(),
					value: spread(
						version.variants.map((variant) => manufacturingOf(variant)[SHOWN_COST]),
						euro
					)
				},
				{
					label: m.variant_margin_direct(),
					value: spread(
						version.variants.map((variant) => marginsOf(version, variant).direct),
						percent
					)
				},
				{
					label: m.variant_margin_reseller(),
					value: spread(
						version.variants.map((variant) => marginsOf(version, variant).reseller),
						percent
					)
				}
			]
		);
	});

	const variantView = new TableView(
		() => version?.variants ?? [],
		{
			sku: (variant) => variant.sku,
			options: (variant) => Object.values(variant.options).join(' '),
			price: (variant) => priceOf(variant),
			manufacturing: (variant) => manufacturingOf(variant)[SHOWN_COST],
			direct: (variant) => (version ? marginsOf(version, variant).direct : 0),
			reseller: (variant) => (version ? marginsOf(version, variant).reseller : 0)
		},
		'table'
	);

	// The title shows the saved name: it changes once the field is left, not at each key.
	let title = $state('');
	let newOption = $state<OptionRow | null>(null);
	let modelInput = $state<HTMLInputElement | null>(null);
	let fileInput = $state<HTMLInputElement | null>(null);
	let replacing: VersionFile | null = null;
	let previewing = $state(false);
	// What the variant dialog creates: a new variant, possibly with another one's recipe, or a copy of one.
	let creating = $state<{ copy: boolean } | null>(null);
	let draft = $state<Variant | null>(null);
	let duplicated: Variant | null = null;
	let recipeFrom = $state('');
	let copyAll = $state(true);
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
		remove: () => unknown;
	}>();
	let deleting = $state(false);

	const previewTitle = $derived(shown?.current ? `${title} · v${shown.current.number}` : '');
	// A version's SKU is made of its options, so no two variants can share them.
	const taken = $derived(
		Boolean(draft && version?.variants.some((variant) => variant.sku === draft?.sku))
	);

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
		const [model, files, options] = current
			? await Promise.all([
					current.model_file_id ? readFile(current.model_file_id) : undefined,
					listVersionFiles(id, current.id),
					listOptions(id, current.id)
				])
			: [undefined, [], []];

		return { id, record, versions, current, model, files, options };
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
			.then(() => fresh(() => Promise.all([readProduct(id), listVocabularies(), listAttributes()])))
			.then(
				([product, read, attributesRead]) => {
					if (load !== loads) return;

					showVocabularies(read);
					attributes = attributesRead;
					form = productForm(
						product.record,
						entryName(read.categories, product.record.category_id),
						entryName(read.collections, product.record.collection_id),
						product.current
					);
					saved = $state.snapshot(form);
					shown = product;
					sync();
					showOptions(product.options);
				},
				(error: unknown) => {
					if (load === loads) loadError = error;
				}
			);
	}

	/** Puts what the API saved in the title and the stand-in holding the options and variants. */
	function sync() {
		if (!shown || !saved) return;

		title = productName(saved);
		syncStandIn(
			shown.id,
			{
				category: saved.category,
				collection: saved.collection,
				name: saved.name.trim(),
				code: shown.record.code ?? '',
				current: shown.current?.number ?? 0
			},
			shown.versions.map((item) => ({
				number: item.number,
				price: item.price,
				divider: item.reseller_divider,
				description: item.description ?? ''
			}))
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
			const { price, divider, description } = productForm(read.record, '', '', read.current);

			Object.assign(form, { price, divider, description });
			Object.assign(saved, { price, divider, description });
		}
		shown = read;
		sync();
		if (switched) showOptions(read.options);
	}

	/** Shows the options of the current version, which its variants follow. */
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
		if (version) version.options = options;
	}

	/** Runs `change` of the product shown after its earlier saves, its status showing in the header; rejects as it does. */
	function change(run: (id: number) => Promise<unknown>) {
		if (!shown) return Promise.resolve();

		const { id } = shown;
		let outcome: Promise<unknown> = Promise.resolve();

		return autosave.save(() => (outcome = run(id)), resource(id)).then(() => outcome);
	}

	/** Saves an edit of what only this page holds, the options and variants, its status showing in the header. */
	function touch() {
		void autosave.save();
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
				description: { description: optional(current.description) }
			};
			const updated = await ApiError.unwrap(
				api.PATCH('/api/products/{product_id}/versions/{product_version_id}', {
					params: { path: { product_id: id, product_version_id: version } },
					body: values[field]
				})
			);

			if (shown?.id === id) {
				shown.versions = shown.versions.map((item) => (item.id === updated.id ? updated : item));
				if (shown.current?.id === updated.id) shown.current = updated;
			}
		}

		if (shown?.id === id) {
			saved = { ...saved, [field]: current[field] };
			sync();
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
	 * Adds the product's next version, which becomes current, starting from the price, description and files of the
	 * current one when asked, and from its options and variants.
	 */
	async function addVersion() {
		const previous = version && $state.snapshot(version);
		const details = copyDetails;
		const variants = copyVariants;
		const price = newPrice;

		await change(async (id) => {
			const added = await ApiError.unwrap(
				api.POST('/api/products/{product_id}/versions', {
					params: { path: { product_id: id } },
					body: {
						...(details ? { copy_files: true } : { price, description: null }),
						copy_options: variants
					}
				})
			);

			await refresh(id);

			const copy = standIns[id]?.versions.find((item) => item.number === added.number);

			if (variants && previous && copy) copy.variants = previous.variants;
		}).catch(failed);
		setTimeout(() => (addingVersion = false), 500);
	}

	/** Asks to delete the version shown; the confirmation deletes that version even if another became current since. */
	function askVersionDeletion() {
		const current = shown?.current;

		if (!shown || !current) return;

		const last = shown.versions.length === 1;

		askDeletion({
			title: m.delete_title({ name: `${title} v${current.number}` }),
			description: last ? m.product_version_delete_last() : m.product_version_delete_description(),
			alsoDeleted: version?.variants.map((variant) => variant.sku),
			remove: () => change((id) => deleteVersion(id, current.id, last)).catch(failed)
		});
	}

	/** Deletes the version for good; deleting the product's last one deletes the product, so the list opens instead. */
	async function deleteVersion(id: number, version: number, last: boolean) {
		await ApiError.unwrap(
			api.DELETE('/api/products/{product_id}/versions/{product_version_id}', {
				params: { path: { product_id: id, product_version_id: version } }
			})
		);

		if (last) await goto(resolve('/products'));
		else await refresh(id);
	}

	/** Shows why a request failed, then rejects so the action that made it shows as failed. */
	function failed(error: unknown): never {
		toast.error(ApiError.message(error));
		throw error;
	}

	function variantPage(variant: Variant) {
		return resolve('/products/[id]/[sku]', { id: String(id), sku: variant.sku });
	}

	function openVariant(variant: Variant) {
		void goto(variantPage(variant));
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

	/** The attribute `name` when a save runs, after the earlier saves that may have created it. */
	function savedAttribute(name: string) {
		const attribute = attributeNamed(name);

		if (!attribute) throw new ApiError('unknown_reference');

		return attribute;
	}

	/** The identifiers of the option's values, as its attribute holds them when the save runs. */
	function valueIds(option: ProductOption) {
		const values = attributeNamed(option.source)?.values ?? [];

		return option.values.flatMap((name) => values.find((value) => value.name === name)?.id ?? []);
	}

	// A new option stays apart until it is confirmed; the existing variants then get it empty, to fill in.
	function confirmOption() {
		if (!version || !newOption) return;

		const option = newOption;

		options.push(option);
		for (const variant of version.variants) variant.options[option.name] = '';
		newOption = null;
		changeVersion(async (id, current) => {
			const attribute = savedAttribute(option.source);
			const added = await addOption(id, current, {
				referential_id: attribute.id,
				name: option.name.trim() === attribute.name ? null : optional(option.name),
				value_ids: valueIds(option)
			});

			option.id = added.id;
		}).catch(() => {});
	}

	/** Renames the option in every variant too, keeping the options' order. */
	function renameOption(option: ProductOption, name: string) {
		const previous = option.name;

		option.name = name;
		for (const variant of version?.variants ?? []) {
			variant.options = Object.fromEntries(
				Object.entries(variant.options).map(([key, value]) => [
					key === previous ? name : key,
					value
				])
			);
		}
	}

	/** Saves the option's name as it is when left; a blank one, or its attribute's, follows its attribute's name. */
	function saveName(option: OptionRow) {
		const name = option.name.trim();

		if (!name && option.source) renameOption(option, option.source);
		changeVersion((id, current) =>
			changeOption(id, current, option.id!, { name: name && name !== option.source ? name : null })
		).catch(() => {});
	}

	/** Takes an attribute for the new option, named after it until renamed, or for an option whose one was deleted. */
	function chooseSource(option: OptionRow, source: string) {
		if (option === newOption && (!option.name || option.name === option.source)) {
			option.name = source;
		}
		option.source = source;
		option.values = [];
		if (option === newOption) return;

		changeVersion((id, current) =>
			changeOption(id, current, option.id!, { referential_id: savedAttribute(option.source).id })
		).catch(() => {});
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

	function saveValues(option: OptionRow) {
		return changeVersion((id, current) =>
			changeOption(id, current, option.id!, { value_ids: valueIds(option) })
		);
	}

	/** Picks a value, or unpicks it once its variants are deleted, after asking. */
	function toggleValue(option: OptionRow, value: string, picked: boolean, pending: boolean) {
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

		const using = version?.variants.filter((variant) => variant.options[option.name] === value);

		if (pending || !using?.length) {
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
				if (version) version.variants = version.variants.filter((item) => !using.includes(item));

				return saveValues(option).catch(failed);
			}
		});
	}

	/** Asks to delete the option, with the variants taking it. */
	function askOptionRemoval(option: OptionRow) {
		if (!version) return;

		const shownVersion = version;

		askDeletion({
			title: m.delete_title({ name: option.name }),
			description: m.option_delete_description(),
			alsoDeleted: shownVersion.variants.map((variant) => variant.sku),
			remove: () =>
				changeVersion(async (id, current) => {
					await deleteOption(id, current, option.id!);
					options.splice(options.indexOf(option), 1);
					shownVersion.variants.length = 0;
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

	function startVariant() {
		if (!standIn || !version) return;

		draft = blankVariant(standIn, version);
		recipeFrom = '';
		creating = { copy: false };
	}

	/** Prefills the dialog with the variant's options, to change before the copy exists. */
	function startDuplicating(variant: Variant) {
		duplicated = variant;
		draft = structuredClone<Variant>($state.snapshot(variant));
		copyAll = true;
		creating = { copy: true };
	}

	function updateSku() {
		if (standIn && version && draft) {
			draft.sku = distinctSku(
				skuOf(standIn, version, draft.options),
				version.variants.map((variant) => variant.sku)
			);
		}
	}

	/** Creates the variant, then opens it to fill in the rest and its recipe. */
	async function createVariant() {
		const copying = Boolean(creating?.copy);
		const source = copying ? duplicated : version?.variants.find((item) => item.sku === recipeFrom);
		const chosen = $state.snapshot(draft);

		await new Promise((resolve) => setTimeout(resolve, 600));

		if (!standIn || !version || !chosen) return;

		const variant = {
			...blankVariant(standIn, version),
			options: chosen.options,
			sku: chosen.sku
		};

		// A copy takes everything of its source when asked, a new variant only the recipe; the API then
		// calculates the costs, which the example takes from the source.
		if (source && (!copying || copyAll)) {
			const { recipe, price, weight, size, labourMinutes } = $state.snapshot(source);

			Object.assign(variant, { recipe });
			if (copying) Object.assign(variant, { price, weight, size, labourMinutes });
		}

		setTimeout(() => {
			version.variants.push(variant);
			openVariant(variant);
			creating = null;
		}, 500);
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

	function removeFrom<Entry>(entries: Entry[], entry: Entry) {
		return () => {
			entries.splice(entries.indexOf(entry), 1);
			touch();
		};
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
{:else if shown && shown.current && version && figures}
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

		<section class="grid gap-3 sm:grid-cols-3 lg:grid-cols-5">
			{#each figures as figure (figure.label)}
				<Figure {...figure} />
			{/each}
		</section>

		<!-- A field saves when it is left or, for a choice, when it is picked; rows of a table save the same way. -->
		<form
			class="flex flex-col gap-8"
			onchange={fieldLeft}
			onsubmit={(event) => event.preventDefault()}
		>
			<!-- All but the name, collection and category belongs to the chosen version, the current one. -->
			<!-- Cards share the line on a large screen and stack on a small one. -->
			<div class="grid gap-8 xl:grid-cols-3">
				<Section title={m.section_price()} padded class="xl:col-span-2">
					<ProductFields
						bind:form
						categories={names.categories}
						collections={names.collections}
						onchange={save}
						part="price"
					/>
				</Section>
				<Section title={m.section_model()} framed={Boolean(shown.model)} class="xl:row-span-2">
					<FilePicker
						bind:input={modelInput}
						accept=".3mf,.step,.stp,.stl"
						label={m.replace()}
						onfile={setModel}
					/>
					{#if shown.model}
						<ModelCard
							thumbnail={version.variants[0]?.photo}
							file={shown.model.name}
							size={fileSize(Number(shown.model.size))}
							added={day.format(new Date(shown.model.added_at))}
							download={fileContent(shown.model.id)}
							onpreview={() => (previewing = true)}
							onreplace={() => modelInput?.click()}
						/>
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
				</Section>
				<Section title={m.section_information()} padded class="xl:col-span-2">
					<Field.Group class="flex-1">
						<ProductFields
							bind:form
							categories={names.categories}
							collections={names.collections}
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
									<HintedLabel
										for="option-0-name"
										label={m.option_name()}
										hint={m.option_name_hint()}
									/>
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
						<Button variant="outline" onclick={startFile}>
							<PlusIcon />{m.product_file_add()}
						</Button>
					{/snippet}
					<FilePicker bind:input={fileInput} label={m.replace()} onfile={replaceVersionFile} />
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
													{:else}
														{@render toComplete()}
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
					<Button variant="outline" onclick={startVariant}><PlusIcon />{m.variant_add()}</Button>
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
							<SortableHead
								view={variantView}
								column="manufacturing"
								label={m.variant_manufacturing()}
								class="w-32"
								end
							/>
							<SortableHead
								view={variantView}
								column="direct"
								label={m.variant_margin_direct()}
								class="w-32"
								end
							/>
							<SortableHead
								view={variantView}
								column="reseller"
								label={m.variant_margin_reseller()}
								class="w-36"
								end
							/>
							<Table.Head class="w-28"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each variantView.rows as variant (variant)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) => isRowClick(event) && openVariant(variant)}
							>
								<Table.Cell>
									<Thumbnail src={variant.photo} alt={variant.sku} />
								</Table.Cell>
								<Table.Cell class="font-mono text-xs">
									<RowLink href={variantPage(variant)}>{variant.sku}</RowLink>
								</Table.Cell>
								<Table.Cell>{Object.values(variant.options).join(' · ')}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{euro.format(priceOf(variant))}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{euro.format(manufacturingOf(variant)[SHOWN_COST])}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{percent.format(marginsOf(version, variant).direct)}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{percent.format(marginsOf(version, variant).reseller)}
								</Table.Cell>
								<Table.Cell>
									<RowMenu
										warning={variantIncomplete(version, variant)
											? { label: m.to_complete(), onclick: () => openVariant(variant) }
											: undefined}
										onduplicate={() => startDuplicating(variant)}
										ondelete={() =>
											askDeletion({
												title: m.delete_title({ name: variant.sku }),
												description: m.variant_delete_description(),
												remove: removeFrom(version.variants, variant)
											})}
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

		<p class="text-xs text-muted-foreground">{m.example_data()}</p>
	</main>
{/if}

<!-- The icon carries the warning colour; the text stays dark enough to read. -->
{#snippet toComplete()}
	<span class="inline-flex items-center gap-1 text-foreground">
		<TriangleAlertIcon class="size-3.5 text-warning" />{m.to_complete()}
	</span>
{/snippet}

<!-- An option takes its values from its attribute, where their SKU codes are set once for every product. -->
{#snippet optionRow(option: OptionRow, id: string, pending: boolean)}
	<Table.Row class={editableRow} data-pending={pending || undefined}>
		<Table.Cell class={requiredCell(pending)}>
			<!-- A saved option keeps its attribute, unless that one was deleted and another must be chosen. -->
			{#if pending || !option.source}
				<div class="flex flex-col gap-1">
					<CreatableCombobox
						id={`${id}-source`}
						label={m.option_source()}
						bind:value={() => option.source, (value) => chooseSource(option, value)}
						options={attributes.map((item) => item.name)}
						placeholder={m.recipe_choose()}
						oncreate={createAttribute}
					/>
					{#if !pending}{@render toComplete()}{/if}
				</div>
			{:else}
				<span class="px-1">{option.source}</span>
			{/if}
		</Table.Cell>
		<Table.Cell class={requiredCell(pending)}>
			<Input
				id={`${id}-name`}
				aria-label={m.option_name()}
				bind:value={() => option.name, (name) => renameOption(option, name)}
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
			<Dialog.Title>{creating?.copy ? m.duplicate() : m.variant_add()}</Dialog.Title>
			<Dialog.Description>
				{creating?.copy ? m.duplicate_description() : m.create_essentials()}
			</Dialog.Description>
		</Dialog.Header>
		{#if draft && version}
			<Field.Group>
				<VariantFields bind:variant={draft} {version} full={false} onchange={updateSku} />
				<Field.Field>
					<HintedLabel for="variant-sku" label={m.variant_sku()} hint={m.variant_sku_hint()} />
					<ShownValue id="variant-sku" class="font-mono" value={draft.sku} invalid={taken} />
					{#if taken}<Field.Error>{m.variant_sku_taken()}</Field.Error>{/if}
				</Field.Field>
				{#if creating?.copy}
					<Field.Field orientation="horizontal">
						<Checkbox id="variant-copy-all" bind:checked={copyAll} />
						<Field.Label for="variant-copy-all">{m.variant_copy_all()}</Field.Label>
					</Field.Field>
				{:else if version.variants.length}
					<Field.Field>
						<HintedLabel for="variant-copy" label={m.variant_copy()} hint={m.variant_copy_hint()} />
						<Select.Root type="single" bind:value={recipeFrom}>
							<Select.Trigger id="variant-copy" class="w-full">
								<span class={recipeFrom ? 'font-mono' : ''}>
									{recipeFrom || m.variant_copy_none()}
								</span>
							</Select.Trigger>
							<Select.Content>
								<Select.Item value="" label={m.variant_copy_none()} />
								{#each version.variants as variant (variant)}
									<Select.Item value={variant.sku} label={variant.sku} class="font-mono" />
								{/each}
							</Select.Content>
						</Select.Root>
					</Field.Field>
				{/if}
			</Field.Group>
		{/if}
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={createVariant} disabled={taken}>{m.create()}</ActionButton>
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
			<Field.Field orientation="horizontal">
				<Checkbox id="version-copy-details" bind:checked={copyDetails} />
				<Field.Label for="version-copy-details">{m.product_version_copy_details()}</Field.Label>
			</Field.Field>
			{#if !copyDetails}
				<Field.Field>
					<Field.Label for="version-price" required>{m.product_price()}</Field.Label>
					<QuantityInput
						id="version-price"
						required
						bind:value={newPrice}
						units={[{ label: m.unit_excluding_vat(), factor: 1 }]}
					/>
				</Field.Field>
			{/if}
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
			<ActionButton action={addVersion} disabled={!copyDetails && !newPrice}>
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
	action={remove}
/>
