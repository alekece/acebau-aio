<script lang="ts">
	import ArrowLeftIcon from '@lucide/svelte/icons/arrow-left';
	import PencilIcon from '@lucide/svelte/icons/pencil';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import RotateCcwIcon from '@lucide/svelte/icons/rotate-ccw';
	import { resetMode, setMode, userPrefersMode } from 'mode-watcher';
	import TagsIcon from '@lucide/svelte/icons/tags';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';
	import XIcon from '@lucide/svelte/icons/x';
	import { tick, untrack } from 'svelte';
	import { toast } from 'svelte-sonner';

	import { afterNavigate } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { ApiError } from '#lib/api/errors.js';
	import { ApiList } from '#lib/api-list.svelte.js';
	import { Autosave, savesEnded } from '#lib/autosave.svelte.js';
	import ShownValue from '#lib/components/ShownValue.svelte';
	import AddRow from '#lib/components/AddRow.svelte';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import ColorInput from '#lib/components/ColorInput.svelte';
	import DeletionDialog from '#lib/components/DeletionDialog.svelte';
	import EmptyState from '#lib/components/EmptyState.svelte';
	import IconButton from '#lib/components/IconButton.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import RowEditActions from '#lib/components/RowEditActions.svelte';
	import Section from '#lib/components/Section.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import { TableView } from '#lib/table-view.svelte.js';
	import TabbedHeader from '#lib/components/TabbedHeader.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as InputGroup from '#lib/components/ui/input-group/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import type { Deletion } from '#lib/deletion.js';
	import { editableRow, requiredCell } from '#lib/editable-row.js';
	import { accountingPeriod, setAccountingPeriod } from '#lib/finance.js';
	import { m } from '#lib/paraglide/messages.js';
	import { changeSettings, display } from '#lib/display.svelte.js';
	import { changeLanguage, language } from '#lib/language.svelte.js';
	import { locales } from '#lib/paraglide/runtime.js';
	import { UrlTab } from '#lib/url-tab.svelte.js';

	import { severities, severityOrder, type Severity } from '../stock/defects.js';
	import BusinessSettings from './BusinessSettings.svelte';
	import {
		DEFAULT_SHADE,
		addEntry,
		addReferential,
		changeEntry,
		deleteEntry,
		deleteReferential,
		entryDeletionImpact,
		listEntries,
		listReferentials,
		referentialDeletionImpact,
		renameReferential,
		type Builtin,
		type BuiltinReferential,
		type Entry,
		type EntryPatch,
		type NewReferential,
		type UserReferential,
		type UserShape
	} from './referentials.js';
	import {
		DEFAULT_SKU_PATTERN,
		findSampleVariant,
		previewSku,
		readSettings,
		skuParts,
		type SampleVariant,
		type Settings,
		type SettingsPatch,
		type ShownCost,
		type SkuPart
	} from './settings.js';

	// Each change is sent as soon as it is made, by the field that makes it.
	const autosave = new Autosave(() => Promise.resolve());
	const businessAutosave = new Autosave(() => Promise.resolve());

	const partLabels: Record<SkuPart, () => string> = {
		collection: m.product_collection,
		category: m.product_category,
		name: m.product_name,
		options: m.product_options
	};
	const shownCosts: Record<ShownCost, () => string> = {
		best_price: m.settings_cost_best_price,
		best_quality: m.settings_cost_best_quality
	};
	const preferred: Record<
		'length_unit' | 'mass_unit' | 'power_unit' | 'duration_unit',
		{ label: () => string; units: string[] }
	> = {
		length_unit: { label: m.settings_unit_length, units: ['mm', 'cm', 'm'] },
		mass_unit: { label: m.settings_unit_mass, units: ['g', 'kg'] },
		power_unit: { label: m.settings_unit_power, units: ['W', 'kW'] },
		duration_unit: { label: m.settings_unit_duration, units: ['min', 'h'] }
	};
	const themes = {
		light: m.theme_light,
		dark: m.theme_dark,
		system: m.theme_system
	};
	let period = $state(accountingPeriod());
	const languageNames: Record<string, string> = { fr: 'Français', en: 'English' };
	const attributeKinds: Record<UserShape, () => string> = {
		code: m.option_kind_text,
		colour: m.option_kind_color
	};

	type VocabularyKind = Exclude<BuiltinReferential, 'file_type'>;

	const vocabularyLabels: Record<VocabularyKind, () => string> = {
		collection: m.settings_type_collection,
		product_category: m.settings_type_product_category,
		material_category: m.settings_type_material_category,
		filament_kind: m.settings_type_filament_kind,
		sales_channel: m.settings_type_sales_channel,
		payment_method: m.settings_type_payment_method
	};

	const tab = new UrlTab({
		referentials: m.settings_tab_referentials,
		products: m.settings_tab_products,
		machines: m.settings_tab_machines,
		stock: m.stock,
		display: m.settings_tab_display,
		business: m.settings_tab_business
	});

	let fromVariant = $state(false);
	afterNavigate(({ from, type }) => {
		if (type !== 'popstate' && type !== 'enter')
			fromVariant = from?.route.id === '/stock/[tab]/[id]' && from.params?.tab === 'products';
	});

	// A new entry stays apart until confirmed, so nothing half-filled is ever saved.
	let newEntry = $state<{ name: string; code: string } | null>(null);
	/** Why the API refused the new entry, until it is closed. */
	let newEntryError = $state<string>();
	let newAttribute = $state<(NewReferential & { shape: UserShape }) | null>(null);
	/** Why the API refused the new attribute, until the dialog closes. */
	let newAttributeError = $state<string>();
	// The built-in referentials make the vocabularies, those the user created the attributes.
	const referentials = new ApiList(listReferentials);
	const vocabularies = $derived(
		referentials.items.filter(
			(referential): referential is Builtin & { builtin: VocabularyKind } =>
				'builtin' in referential && referential.builtin !== 'file_type'
		)
	);
	const attributes = $derived(
		referentials.items.filter(
			(referential): referential is UserReferential => 'name' in referential
		)
	);
	// The vocabulary and the attribute shown on the right of their section, the first ones until others are chosen.
	let shownKind = $state<BuiltinReferential>('collection');
	const shownVocabulary = $derived(
		vocabularies.find((vocabulary) => vocabulary.builtin === shownKind)
	);
	const values = new ApiList(() =>
		shownVocabulary ? listEntries(shownVocabulary.id) : Promise.resolve([])
	);
	/** Why the API refused a change to a value's field, by value, until the value is saved again. */
	let valueErrors = $state<Record<number, { field: keyof EntryPatch; message: string }>>({});
	/** The text typed in a value's fields, by value, until it is saved: listing the values again never replaces it. */
	let valueEdits = $state<Record<number, { name?: string; code?: string }>>({});
	let selectedAttribute = $state<number>();
	const shownAttribute = $derived(
		attributes.find((attribute) => attribute.id === selectedAttribute) ?? attributes[0]
	);
	const attributeValues = new ApiList(() =>
		shownAttribute ? listEntries(shownAttribute.id) : Promise.resolve([])
	);
	const vocabularyTable = new TableView(() => values.items, {}, 'table');
	const attributeTable = new TableView(() => attributeValues.items, {}, 'table');
	let renaming = $state<number>();
	let nameField = $state<HTMLInputElement | null>(null);

	/** The name typed for an attribute, by attribute, until it is saved; a refusal shows its reason beside it. */
	let attributeEdits = $state<Record<number, string>>({});
	let attributeErrors = $state<Record<number, string>>({});
	/** The fields changed in an attribute's values, by value, until they are saved, the shade or `null` once
	 * cleared. */
	let attributeValueEdits = $state<
		Record<number, { name?: string; code?: string; shade?: string | null }>
	>({});
	let attributeValueErrors = $state<
		Record<number, { field: 'name' | 'code' | 'shade'; message: string }>
	>({});
	/** A value being added; its colour stays `null` until one is picked. */
	let newValue = $state<{ name: string; code: string; colour: string | null } | null>(null);
	/** Why the API refused the new value, until it is closed. */
	let newValueError = $state<string>();
	let deletion = $state<Deletion>();
	let deleting = $state(false);
	let patternField = $state<HTMLInputElement | null>(null);

	/** The shared settings, once read. */
	let settings = $state<Settings>();
	/** A catalogue variant to show what the pattern makes, none while the catalogue has no variant. */
	let sampleVariant = $state<SampleVariant>();
	/** The SKU the pattern makes for the sample variant; empty when the pattern is refused. */
	let sample = $state('');

	/** The count with its word, in the singular for one. */
	function count(
		number: number,
		one: (inputs: { count: number }) => string,
		other: (inputs: { count: number }) => string
	) {
		return (number === 1 ? one : other)({ count: number });
	}

	void readSettings()
		.then((read) => (settings = read))
		.catch(failed);
	void findSampleVariant()
		.then((variant) => (sampleVariant = variant))
		.catch(failed);

	// Shows what the pattern makes as it is typed; an answer to an older pattern is ignored.
	$effect(() => {
		const variant = sampleVariant;
		const pattern = settings?.sku_pattern;

		if (!variant || pattern === undefined) return;

		let current = true;

		previewSku(variant, pattern)
			.then((sku) => current && (sample = sku))
			.catch(() => current && (sample = ''));

		return () => (current = false);
	});

	/** Saves a change unless a field was left empty. */
	function saveSettings(patch: SettingsPatch) {
		if (Object.values(patch).some((value) => value === undefined)) return;

		void autosave.save(() => changeSettings(patch), '/api/settings');
	}

	function saveDiscount(severity: Severity, input: HTMLInputElement) {
		if (!settings) return;
		const key = `${severity}_defect_discount` as const;
		if (!input.validity.valid) {
			input.value = String(settings[key]);
			toast.error(m.stock_discount_invalid());
			return;
		}
		settings[key] = input.valueAsNumber;
		saveSettings({ [key]: settings[key] });
	}

	/** The page sizes as typed, saved when their field is left. */
	const pageSizes = $state({
		list_rows_per_page: String(display.list_rows_per_page),
		table_rows_per_page: String(display.table_rows_per_page)
	});

	function savePageSize(key: keyof typeof pageSizes) {
		saveSettings({ [key]: Number(pageSizes[key]) });
	}

	/** Shows why a request failed, then rejects so the action that made it shows as failed. */
	function failed(error: unknown): never {
		toast.error(ApiError.message(error));
		throw error;
	}

	/** Lists `list` again, showing why it failed without failing what asked for it. */
	function reload(list: { load: () => Promise<void> }) {
		void list
			.load()
			.catch(failed)
			.catch(() => {});
	}

	/** Lists the referentials, then the shown vocabulary's values and the shown attribute's values, again. */
	function reloadReferentials() {
		void referentials
			.load()
			.then(() => Promise.all([values.load(), attributeValues.load()]))
			.catch(failed)
			.catch(() => {});
	}

	// Lists them again once a save ends, by this page or one left since.
	$effect(() => {
		void savesEnded();
		untrack(reloadReferentials);
	});

	function chooseVocabulary(kind: BuiltinReferential) {
		vocabularyTable.page = 1;
		shownKind = kind;
		values.items = [];
		closeEntry();
		reload(values);
	}

	function chooseAttribute(id: number) {
		attributeTable.page = 1;
		selectedAttribute = id;
		attributeValues.items = [];
		closeValue();
		reload(attributeValues);
	}

	/** A value's field as shown: the text typed in it until saved, otherwise as listed. */
	function shownField(value: Entry, field: 'name' | 'code') {
		return valueEdits[value.id]?.[field] ?? value[field] ?? '';
	}

	function editField(value: Entry, field: 'name' | 'code', text: string) {
		valueEdits[value.id] = { ...valueEdits[value.id], [field]: text };
	}

	/**
	 * Saves a field of a value as typed when left. Once saved, the field shows the value as listed again; a refusal
	 * keeps the typed text and shows its reason beside the field.
	 */
	function saveValue(vocabulary: Builtin, value: Entry, field: 'name' | 'code') {
		const id = value.id;
		const text = valueEdits[id]?.[field];

		if (text === undefined) return;

		delete valueErrors[id];
		void autosave.save(
			() =>
				changeEntry(vocabulary.id, id, { [field]: text }).then(
					(saved) => {
						if (valueEdits[id]?.[field] === text) delete valueEdits[id][field];
						values.saved(saved);
					},
					(error: unknown) => {
						valueErrors[id] = { field, message: ApiError.message(error) };
						throw error;
					}
				),
			`/api/referentials/${vocabulary.id}/entries/${id}`
		);
	}

	async function confirmEntry(vocabulary: Builtin) {
		if (!newEntry) return;

		const code = newEntry.code.trim();

		try {
			await addEntry(vocabulary.id, { name: newEntry.name, code: code === '' ? null : code });
		} catch (error) {
			newEntryError = ApiError.message(error);
			return;
		}

		vocabularyTable.page = Math.ceil((values.items.length + 1) / vocabularyTable.perPage);
		closeEntry();
		reloadReferentials();
	}

	function closeEntry() {
		newEntry = null;
		newEntryError = undefined;
	}

	/**
	 * Deletes the entry once confirmed; the items referring to it take the entry of the same referential chosen to
	 * replace it, or lose it.
	 */
	function askEntryDeletion(
		referential: Builtin | UserReferential,
		value: Entry,
		list: ApiList<Entry>
	) {
		askDeletion({
			title: m.delete_title({ name: value.name }),
			impact: () => entryDeletionImpact(referential.id, value.id),
			replacements: async () =>
				(await listEntries(referential.id))
					.filter((entry) => entry.id !== value.id)
					.map((entry) => ({ id: entry.id, label: entry.name })),
			create: async (name) => {
				const entry = await addEntry(referential.id, { name });

				return { id: entry.id, label: entry.name };
			},
			action: async (replacementId) => {
				await deleteEntry(referential.id, value.id, replacementId);
				list.deleted(value.id);
				reloadReferentials();
			}
		});
	}

	/** Puts a part where the cursor stands in the pattern, or at its end. */
	function insertPart(part: SkuPart) {
		if (!settings) return;

		const at = patternField?.selectionStart ?? settings.sku_pattern.length;

		settings.sku_pattern = `${settings.sku_pattern.slice(0, at)}{${part}}${settings.sku_pattern.slice(at)}`;
		saveSettings({ sku_pattern: settings.sku_pattern });
		patternField?.focus();
	}

	async function editAttribute(attribute: UserReferential) {
		if (shownAttribute !== attribute) chooseAttribute(attribute.id);
		renaming = attribute.id;
		await tick();
		nameField?.select();
	}

	/** Saves an attribute's name as typed when left; a refusal keeps the typed name and shows its reason. */
	function saveAttributeName(attribute: UserReferential) {
		const id = attribute.id;
		const name = attributeEdits[id];

		if (name === undefined) return;

		// A new name can reorder the attributes; the renamed one stays shown.
		selectedAttribute = id;
		delete attributeErrors[id];
		void autosave.save(
			() =>
				renameReferential(id, name).then(
					(saved) => {
						if (attributeEdits[id] === name) {
							delete attributeEdits[id];
							if (renaming === id) renaming = undefined;
						}
						referentials.saved(saved);
					},
					(error: unknown) => {
						attributeErrors[id] = ApiError.message(error);
						throw error;
					}
				),
			`/api/referentials/${id}`
		);
	}

	/** Saves a field of a value as changed; a refusal keeps the change and shows its reason beside the field. */
	function saveAttributeValue(
		attribute: UserReferential,
		value: Entry,
		field: 'name' | 'code' | 'shade'
	) {
		const id = value.id;
		const text = attributeValueEdits[id]?.[field];

		if (text === undefined) return;

		delete attributeValueErrors[id];
		void autosave.save(
			() =>
				changeEntry(attribute.id, id, { [field]: text }).then(
					(saved) => {
						if (attributeValueEdits[id]?.[field] === text) delete attributeValueEdits[id][field];
						attributeValues.saved(saved);
					},
					(error: unknown) => {
						attributeValueErrors[id] = { field, message: ApiError.message(error) };
						throw error;
					}
				),
			`/api/referentials/${attribute.id}/entries/${id}`
		);
	}

	/** Deletes the attribute once confirmed, listing its values, the options using it and their variants. */
	function askAttributeDeletion(attribute: UserReferential) {
		askDeletion({
			title: m.delete_title({ name: attribute.name }),
			impact: () => referentialDeletionImpact(attribute.id),
			action: async () => {
				await deleteReferential(attribute.id);
				referentials.deleted(attribute.id);
				attributeValues.items = [];
				reloadReferentials();
			}
		});
	}

	async function createAttribute() {
		if (!newAttribute) return;

		newAttributeError = undefined;

		const created = await addReferential({
			...newAttribute,
			name: newAttribute.name.trim()
		}).catch((error: unknown) => {
			newAttributeError = ApiError.message(error);
			throw error;
		});

		await referentials.load().catch(() => {});
		chooseAttribute(created.id);
		setTimeout(() => (newAttribute = null), 500);
	}

	async function confirmValue(attribute: UserReferential) {
		if (!newValue) return;

		const code = newValue.code.trim();

		try {
			await addEntry(attribute.id, {
				name: newValue.name,
				code: code === '' ? null : code,
				shade: attribute.shape === 'colour' ? newValue.colour : null
			});
		} catch (error) {
			newValueError = ApiError.message(error);
			return;
		}

		attributeTable.page = Math.ceil((attributeValues.items.length + 1) / attributeTable.perPage);
		closeValue();
		reloadReferentials();
	}

	function closeValue() {
		newValue = null;
		newValueError = undefined;
	}

	function askDeletion(target: Deletion) {
		deletion = target;
		deleting = true;
	}
</script>

<svelte:head>
	<title>{m.settings_title()} · {m.app_name()}</title>
</svelte:head>

<TabbedHeader
	title={m.settings_title()}
	href={resolve('/settings')}
	{tab}
	autosave={tab.current === 'business' ? businessAutosave : autosave}
	saveError={tab.current === 'business'
		? undefined
		: tab.current === 'products' && autosave.error instanceof ApiError && autosave.error.code
			? ApiError.message(autosave.error)
			: m.autosave_failed_hint()}
/>

<div class="flex min-w-0 flex-col gap-4 p-4 sm:p-6">
	<Tabs.Root value={tab.current} onValueChange={(value: string) => tab.open(value)}>
		<Tabs.List
			class="max-sm:flex-wrap max-sm:gap-x-4 max-sm:gap-y-0 max-sm:group-data-horizontal/tabs:h-auto max-sm:[&>[role=tab]]:h-10"
		>
			<Tabs.Trigger value="referentials">{m.settings_tab_referentials()}</Tabs.Trigger>
			<Tabs.Trigger value="products">{m.settings_tab_products()}</Tabs.Trigger>
			<Tabs.Trigger value="machines">{m.settings_tab_machines()}</Tabs.Trigger>
			<Tabs.Trigger value="stock">{m.stock()}</Tabs.Trigger>
			<Tabs.Trigger value="display">{m.settings_tab_display()}</Tabs.Trigger>
			<Tabs.Trigger value="business">{m.settings_tab_business()}</Tabs.Trigger>
		</Tabs.List>

		<!-- A field saves when it is left or, for a choice, when it is picked; rows of a table save the same way. A row
		being added saves once confirmed, and the vocabularies' terms save each field themselves. -->
		<form class="mt-4" onsubmit={(event) => event.preventDefault()}>
			<Tabs.Content value="referentials" class="flex flex-col gap-8">
				<Section title={m.settings_vocabularies()}>
					<div class="grid md:grid-cols-[minmax(16rem,25%)_minmax(0,1fr)]">
						<div
							role="group"
							class="flex flex-col gap-1 border-b p-2 md:border-r md:border-b-0"
							aria-label={m.settings_vocabularies()}
						>
							{#each vocabularies as vocabulary (vocabulary.id)}
								{@render navItem(
									vocabularyLabels[vocabulary.builtin](),
									count(vocabulary.size, m.settings_value_one, m.settings_value_other),
									vocabulary === shownVocabulary,
									() => chooseVocabulary(vocabulary.builtin)
								)}
							{/each}
						</div>
						{#if shownVocabulary}
							{@render vocabularyTerms(shownVocabulary)}
						{/if}
					</div>
				</Section>

				<Section title={m.settings_attributes()}>
					{#snippet actions()}
						<Button
							variant="outline"
							onclick={() => {
								newAttribute = { name: '', shape: 'code' };
								newAttributeError = undefined;
							}}
						>
							<PlusIcon />{m.settings_attribute_add()}
						</Button>
					{/snippet}
					{#if attributes.length === 0}
						<EmptyState icon={TagsIcon} label={m.settings_attribute_none()} />
					{:else}
						<div class="grid md:grid-cols-[minmax(16rem,25%)_minmax(0,1fr)]">
							<div
								role="group"
								class="flex flex-col gap-1 border-b p-2 md:border-r md:border-b-0"
								aria-label={m.settings_attributes()}
							>
								{#each attributes as attribute (attribute.id)}
									<div class="flex items-center gap-1" data-saved-alone>
										{#if renaming === attribute.id}
											<Field.Field class="min-w-0 flex-1">
												<Input
													id="attribute-name"
													aria-label={m.option_name()}
													bind:ref={nameField}
													aria-invalid={attributeErrors[attribute.id] !== undefined || undefined}
													bind:value={
														() => attributeEdits[attribute.id] ?? attribute.name,
														(name) => (attributeEdits[attribute.id] = name)
													}
													onkeydown={(event: KeyboardEvent) => {
														if (event.key === 'Enter') nameField?.blur();
														if (event.key === 'Escape') {
															delete attributeEdits[attribute.id];
															delete attributeErrors[attribute.id];
															renaming = undefined;
														}
													}}
													onblur={() => {
														if (attributeEdits[attribute.id] !== undefined)
															saveAttributeName(attribute);
														else renaming = undefined;
													}}
												/>
												{#if attributeErrors[attribute.id]}<p class="text-xs text-destructive">
														{attributeErrors[attribute.id]}
													</p>{/if}
											</Field.Field>
										{:else}
											<div class="min-w-0 flex-1">
												{@render navItem(
													attribute.name,
													`${attributeKinds[attribute.shape]()} · ${count(attribute.size, m.settings_value_one, m.settings_value_other)}`,
													attribute === shownAttribute,
													() => chooseAttribute(attribute.id)
												)}
											</div>
											<IconButton
												label={m.settings_attribute_rename({ name: attribute.name })}
												onclick={() => editAttribute(attribute)}
											>
												<PencilIcon />
											</IconButton>
										{/if}
										<IconButton
											label={m.delete()}
											tone="destructive"
											onclick={() => askAttributeDeletion(attribute)}
										>
											<Trash2Icon />
										</IconButton>
									</div>
								{/each}
							</div>
							{#if shownAttribute}
								{@render attributeDetail(shownAttribute)}
							{/if}
						</div>
					{/if}
				</Section>
			</Tabs.Content>

			<Tabs.Content value="products" class="flex flex-col gap-8">
				{#if settings}
					<Section title={m.settings_sku_section()} padded>
						<div class="grid items-start gap-4 sm:grid-cols-2">
							<Field.Field
								data-saved-alone
								onchange={() => saveSettings({ sku_pattern: settings!.sku_pattern })}
							>
								<Field.Label for="sku-pattern" hint={m.settings_sku_pattern_hint()}>
									{m.settings_sku_template()}
								</Field.Label>
								<div class="flex gap-2">
									<Input
										id="sku-pattern"
										class="font-mono"
										bind:ref={patternField}
										bind:value={settings.sku_pattern}
									/>
									{#if settings.sku_pattern !== DEFAULT_SKU_PATTERN}
										<IconButton
											label={m.settings_sku_reset()}
											onclick={() => {
												settings!.sku_pattern = DEFAULT_SKU_PATTERN;
												saveSettings({ sku_pattern: DEFAULT_SKU_PATTERN });
											}}
										>
											<RotateCcwIcon />
										</IconButton>
									{/if}
								</div>
								<!-- Each part goes in where the cursor stands, written in braces. -->
								<div class="flex flex-wrap gap-2">
									{#each skuParts as part (part)}
										<Button variant="outline" size="sm" onclick={() => insertPart(part)}>
											<PlusIcon />{partLabels[part]()}
										</Button>
									{/each}
								</div>
							</Field.Field>
							<Field.Field>
								<Field.Label for="sku-example">{m.settings_sku_example()}</Field.Label>
								<!-- What the pattern makes for a variant of the catalogue; it is shown, not typed. -->
								<ShownValue
									id="sku-example"
									class="font-mono"
									value={sampleVariant ? sample : ''}
								/>
							</Field.Field>
						</div>
					</Section>
					<Section title={m.settings_costs()} padded>
						<div class="grid items-start gap-4 sm:grid-cols-2 lg:grid-cols-3">
							<Field.Field>
								<Field.Label for="shown-cost" hint={m.settings_shown_cost_hint()}>
									{m.settings_shown_cost()}
								</Field.Label>
								<Select.Root
									type="single"
									value={settings.shown_cost}
									onValueChange={(value: string) => {
										settings!.shown_cost = value as ShownCost;
										saveSettings({ shown_cost: settings!.shown_cost });
									}}
								>
									<Select.Trigger id="shown-cost" class="w-full">
										{shownCosts[settings.shown_cost]()}
									</Select.Trigger>
									<Select.Content>
										{#each Object.entries(shownCosts) as [value, label] (value)}
											<Select.Item {value} label={label()} />
										{/each}
									</Select.Content>
								</Select.Root>
							</Field.Field>
							{@render rate(
								'loss-rate',
								m.settings_loss_rate(),
								m.settings_loss_rate_hint(),
								'loss_rate'
							)}
							{@render rate(
								'overhead-rate',
								m.settings_overhead_rate(),
								m.settings_overhead_rate_hint(),
								'overhead_rate'
							)}
						</div>
					</Section>
					<div class="grid gap-6 xl:grid-cols-2">
						<Section title={m.settings_margins()} padded>
							<div class="grid items-start gap-4 sm:grid-cols-2">
								<Field.Field
									data-saved-alone
									onchange={() =>
										saveSettings({ direct_target_margin: settings!.direct_target_margin })}
								>
									<Field.Label for="margin-direct" hint={m.settings_margin_hint()}>
										{m.variant_margin_direct()}
									</Field.Label>
									<QuantityInput
										id="margin-direct"
										bind:value={settings.direct_target_margin}
										units={[{ label: '%', factor: 0.01 }]}
									/>
								</Field.Field>
								<Field.Field
									data-saved-alone
									onchange={() =>
										saveSettings({ reseller_target_margin: settings!.reseller_target_margin })}
								>
									<Field.Label for="margin-reseller" hint={m.settings_margin_hint()}>
										{m.variant_margin_reseller()}
									</Field.Label>
									<QuantityInput
										id="margin-reseller"
										bind:value={settings.reseller_target_margin}
										units={[{ label: '%', factor: 0.01 }]}
									/>
								</Field.Field>
							</div>
						</Section>
						<Section title={m.settings_vat()} padded>
							<div class="grid grid-cols-1 items-start gap-4">
								{@render rate(
									'vat-rate',
									m.settings_vat_rate(),
									m.settings_vat_rate_hint(),
									'vat_rate'
								)}
							</div>
						</Section>
					</div>
				{/if}
			</Tabs.Content>

			<Tabs.Content value="machines" class="flex flex-col gap-8">
				{#if settings}
					<Section title={m.settings_machines_wear()} padded class="max-w-xl">
						<div class="grid gap-4">
							<Field.Field
								data-saved-alone
								onchange={() => saveSettings({ lifetime_warning: settings!.lifetime_warning })}
							>
								<Field.Label for="lifetime-warning" hint={m.settings_lifetime_warning_hint()}>
									{m.settings_lifetime_warning()}
								</Field.Label>
								<QuantityInput
									id="lifetime-warning"
									bind:value={settings.lifetime_warning}
									units={[{ label: '%', factor: 0.01 }]}
								/>
							</Field.Field>
						</div>
					</Section>
				{/if}
			</Tabs.Content>

			<Tabs.Content value="stock" class="flex flex-col gap-4">
				{#if fromVariant}
					<Button variant="ghost" class="self-start" onclick={() => history.back()}>
						<ArrowLeftIcon />{m.stock_defect_return()}
					</Button>
				{/if}
				{#if settings}
					<Section title={m.stock_discounts()}>
						<Table.Root>
							<Table.Header>
								<Table.Row>
									<Table.Head>{m.stock_severity()}</Table.Head>
									<Table.Head class="w-44">{m.stock_discount()}</Table.Head>
								</Table.Row>
							</Table.Header>
							<Table.Body>
								{#each severityOrder as severity (severity)}
									<Table.Row class={editableRow}>
										<Table.Cell>{severities[severity]()}</Table.Cell>
										<Table.Cell>
											<InputGroup.Root>
												<InputGroup.Input
													aria-label={severities[severity]()}
													type="number"
													required
													min={0}
													max={100}
													step={1}
													inputmode="numeric"
													value={settings[`${severity}_defect_discount`]}
													onchange={(event: Event & { currentTarget: HTMLInputElement }) =>
														saveDiscount(severity, event.currentTarget)}
												/>
												<InputGroup.Addon
													align="inline-end"
													class="self-stretch border-l px-2 py-0"
												>
													<InputGroup.Text>{m.unit_percent()}</InputGroup.Text>
												</InputGroup.Addon>
											</InputGroup.Root>
										</Table.Cell>
									</Table.Row>
								{/each}
							</Table.Body>
						</Table.Root>
					</Section>
				{/if}
			</Tabs.Content>

			<Tabs.Content value="display" class="flex flex-col gap-8">
				<div class="grid gap-6 xl:grid-cols-2">
					<Section title={m.settings_interface()} padded>
						<div class="grid items-start gap-4 sm:grid-cols-2">
							<Field.Field>
								<Field.Label for="theme">{m.settings_theme()}</Field.Label>
								<Select.Root
									type="single"
									bind:value={
										() => userPrefersMode.current,
										(value) => (value === 'system' ? resetMode() : setMode(value))
									}
								>
									<Select.Trigger id="theme" class="w-full">
										{themes[userPrefersMode.current]()}
									</Select.Trigger>
									<Select.Content>
										{#each Object.entries(themes) as [value, label] (value)}
											<Select.Item {value} label={label()} />
										{/each}
									</Select.Content>
								</Select.Root>
							</Field.Field>
							<Field.Field>
								<Field.Label for="language">{m.language()}</Field.Label>
								<Select.Root
									type="single"
									bind:value={() => language.current, (value) => changeLanguage(value)}
								>
									<Select.Trigger id="language" class="w-full">
										{languageNames[language.current]}
									</Select.Trigger>
									<Select.Content>
										{#each locales as locale (locale)}
											<Select.Item value={locale} label={languageNames[locale]} />
										{/each}
									</Select.Content>
								</Select.Root>
							</Field.Field>
						</div>
					</Section>
					<Section title={m.settings_tables()} padded>
						<div class="grid items-start gap-4 sm:grid-cols-2">
							<Field.Field data-saved-alone onchange={() => savePageSize('list_rows_per_page')}>
								<Field.Label for="page-size">{m.settings_page_size()}</Field.Label>
								<QuantityInput
									id="page-size"
									bind:value={pageSizes.list_rows_per_page}
									units={[{ label: m.settings_rows(), factor: 1 }]}
								/>
							</Field.Field>
							<Field.Field data-saved-alone onchange={() => savePageSize('table_rows_per_page')}>
								<Field.Label for="nested-page-size" hint={m.settings_nested_page_size_hint()}>
									{m.settings_nested_page_size()}
								</Field.Label>
								<QuantityInput
									id="nested-page-size"
									bind:value={pageSizes.table_rows_per_page}
									units={[{ label: m.settings_rows(), factor: 1 }]}
								/>
							</Field.Field>
						</div>
					</Section>
				</div>
				<Section title={m.accounting()} padded>
					<Field.Field class="max-w-sm">
						<Field.Label for="opening-period">{m.overview_default()}</Field.Label>
						<Select.Root
							type="single"
							value={period}
							onValueChange={(value: string) => {
								if (value !== 'month' && value !== 'all') return;
								setAccountingPeriod(value);
								period = value;
							}}
						>
							<Select.Trigger id="opening-period" class="w-full">
								{period === 'all' ? m.overview_since() : m.settings_opening_month()}
							</Select.Trigger>
							<Select.Content>
								<Select.Item value="month" label={m.settings_opening_month()} />
								<Select.Item value="all" label={m.overview_since()} />
							</Select.Content>
						</Select.Root>
					</Field.Field>
				</Section>
				<Section title={m.settings_units()} padded>
					<div class="grid items-start gap-4 sm:grid-cols-2 lg:grid-cols-4">
						{#each Object.entries(preferred) as [kind, choice] (kind)}
							{const key = $derived(kind as keyof typeof preferred)}
							<Field.Field>
								<Field.Label for={`unit-${kind}`}>{choice.label()}</Field.Label>
								<Select.Root
									type="single"
									value={display[key]}
									onValueChange={(value: string) => saveSettings({ [key]: value })}
								>
									<Select.Trigger id={`unit-${kind}`} class="w-full">
										{display[key]}
									</Select.Trigger>
									<Select.Content>
										{#each choice.units as unit (unit)}
											<Select.Item value={unit} label={unit} />
										{/each}
									</Select.Content>
								</Select.Root>
							</Field.Field>
						{/each}
					</div>
				</Section>
			</Tabs.Content>
			<Tabs.Content value="business">
				{#if tab.current === 'business'}
					<BusinessSettings autosave={businessAutosave} />
				{/if}
			</Tabs.Content>
		</form>
	</Tabs.Root>
</div>

{#snippet rate(
	id: string,
	label: string,
	hint: string,
	key: 'loss_rate' | 'overhead_rate' | 'vat_rate'
)}
	<Field.Field data-saved-alone onchange={() => saveSettings({ [key]: settings![key] })}>
		<Field.Label for={id} {hint}>{label}</Field.Label>
		<QuantityInput {id} bind:value={settings![key]} units={[{ label: '%', factor: 0.01 }]} />
	</Field.Field>
{/snippet}

{#snippet navItem(label: string, detail: string, current: boolean, onclick: () => void)}
	<Button
		variant="ghost"
		class="h-auto w-full flex-col items-start gap-0 px-3 py-2 text-left font-normal wrap-anywhere whitespace-normal {current
			? 'bg-muted font-medium text-foreground hover:bg-muted'
			: ''}"
		aria-current={current ? 'true' : undefined}
		{onclick}
	>
		{label}
		<span class="text-xs font-normal text-muted-foreground">
			{detail}
		</span>
	</Button>
{/snippet}

{#snippet vocabularyTerms(vocabulary: Builtin)}
	{const coded = $derived(vocabulary.shape === 'code')}
	<div class="flex min-w-0 flex-col" data-saved-alone>
		<Table.Root>
			<Table.Header>
				<Table.Row>
					<Table.Head>{m.option_name()}</Table.Head>
					{#if coded}
						<Table.Head class="w-40 min-w-40">{m.settings_code()}</Table.Head>
					{/if}
					<Table.Head class="w-32 text-right">{m.settings_used_by()}</Table.Head>
					<Table.Head class="w-28 min-w-28">
						<span class="sr-only">{m.row_actions()}</span>
					</Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#if newEntry}
					{const entry = $derived(newEntry)}
					<Table.Row class={editableRow} data-pending>
						<Table.Cell class={requiredCell(true)}>
							<div class="flex flex-col gap-1">
								<Input id="entry-new-name" aria-label={m.option_name()} bind:value={entry.name} />
								{#if newEntryError}
									<p class="text-xs text-destructive">{newEntryError}</p>
								{/if}
							</div>
						</Table.Cell>
						{#if coded}
							<Table.Cell>
								{@render codeField(
									'entry-new-code',
									() => entry.code,
									(code) => (entry.code = code)
								)}
							</Table.Cell>
						{/if}
						<Table.Cell></Table.Cell>
						<Table.Cell>
							<RowEditActions
								pending
								ready={entry.name.trim() !== ''}
								onconfirm={() => confirmEntry(vocabulary)}
								oncancel={closeEntry}
								onremove={() => {}}
							/>
						</Table.Cell>
					</Table.Row>
				{:else}
					<AddRow
						columns={coded ? 4 : 3}
						label={m.option_value_add()}
						onclick={() => (newEntry = { name: '', code: '' })}
					/>
				{/if}
				{#each vocabularyTable.rows as value (value.id)}
					{const id = $derived(`value-${value.id}`)}
					{const error = $derived(valueErrors[value.id])}
					<Table.Row class={editableRow}>
						<Table.Cell>
							<div class="flex flex-col gap-1">
								<Input
									id={`${id}-name`}
									aria-label={m.option_name()}
									aria-invalid={error?.field === 'name' || undefined}
									bind:value={
										() => shownField(value, 'name'), (text) => editField(value, 'name', text)
									}
									onchange={() => saveValue(vocabulary, value, 'name')}
								/>
								{#if error?.field === 'name'}
									<p class="text-xs text-destructive">{error.message}</p>
								{/if}
							</div>
						</Table.Cell>
						{#if coded}
							<Table.Cell>
								{@render codeField(
									`${id}-code`,
									() => shownField(value, 'code'),
									(code) => editField(value, 'code', code),
									error?.field === 'code' ? error.message : undefined,
									() => saveValue(vocabulary, value, 'code')
								)}
							</Table.Cell>
						{/if}
						<Table.Cell class="text-right tabular-nums">{value.uses}</Table.Cell>
						<Table.Cell>
							<RowEditActions
								pending={false}
								onremove={() => askEntryDeletion(vocabulary, value, values)}
							/>
						</Table.Cell>
					</Table.Row>
				{/each}
			</Table.Body>
		</Table.Root>
		<TablePagination view={vocabularyTable} list="values" />
	</div>
{/snippet}

{#snippet attributeDetail(attribute: UserReferential)}
	<div class="flex min-w-0 flex-col" data-saved-alone>
		<Table.Root>
			<Table.Header>
				<Table.Row>
					{#if attribute.shape === 'colour'}
						<Table.Head class="w-28">{m.option_kind_color()}</Table.Head>
					{/if}
					<Table.Head>{m.option_value()}</Table.Head>
					<Table.Head class="w-40 min-w-40">{m.settings_code()}</Table.Head>
					<Table.Head class="w-32 text-right">{m.settings_used_by()}</Table.Head>
					<Table.Head class="w-28 min-w-28">
						<span class="sr-only">{m.row_actions()}</span>
					</Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#if newValue}
					{const value = $derived(newValue)}
					<Table.Row class={editableRow} data-pending>
						{#if attribute.shape === 'colour'}
							<Table.Cell>
								<ColorInput
									id="attribute-value-new-shade"
									label={m.option_value_color()}
									bind:value={
										() => value.colour ?? DEFAULT_SHADE, (shade) => (value.colour = shade)
									}
								/>
							</Table.Cell>
						{/if}
						<Table.Cell class={requiredCell(true)}>
							<div class="flex flex-col gap-1">
								<Input
									id="attribute-value-new-name"
									aria-label={m.option_value()}
									bind:value={value.name}
								/>
								{#if newValueError}
									<p class="text-xs text-destructive">{newValueError}</p>
								{/if}
							</div>
						</Table.Cell>
						<Table.Cell>
							{@render codeField(
								'attribute-value-new-code',
								() => value.code,
								(code) => (value.code = code)
							)}
						</Table.Cell>
						<Table.Cell></Table.Cell>
						<Table.Cell>
							<RowEditActions
								pending
								ready={value.name.trim() !== ''}
								onconfirm={() => confirmValue(attribute)}
								oncancel={closeValue}
								onremove={() => {}}
							/>
						</Table.Cell>
					</Table.Row>
				{:else}
					<AddRow
						columns={attribute.shape === 'colour' ? 5 : 4}
						label={m.option_value_add()}
						onclick={() => (newValue = { name: '', code: '', colour: null })}
					/>
				{/if}
				{#each attributeTable.rows as value (value.id)}
					{const id = $derived(`attribute-value-${value.id}`)}
					{const edits = $derived(attributeValueEdits[value.id])}
					{const error = $derived(attributeValueErrors[value.id])}
					{const shade = $derived(edits?.shade === undefined ? value.shade : edits.shade)}
					<Table.Row class={editableRow}>
						{#if attribute.shape === 'colour'}
							<Table.Cell>
								<!-- The shade saves once picked, not at each colour crossed on the way. -->
								<div class="flex flex-col gap-1">
									<div class="flex items-center gap-1">
										<ColorInput
											id={`${id}-shade`}
											label={m.option_value_color()}
											bind:value={
												() => shade ?? DEFAULT_SHADE,
												(shade) => (attributeValueEdits[value.id] = { ...edits, shade })
											}
											onchange={() => saveAttributeValue(attribute, value, 'shade')}
										/>
										{#if shade}
											<IconButton
												label={m.option_value_color_clear()}
												onclick={() => {
													attributeValueEdits[value.id] = { ...edits, shade: null };
													saveAttributeValue(attribute, value, 'shade');
												}}
											>
												<XIcon />
											</IconButton>
										{/if}
									</div>
									{#if error?.field === 'shade'}
										<p class="text-xs text-destructive">{error.message}</p>
									{/if}
								</div>
							</Table.Cell>
						{/if}
						<Table.Cell>
							<div class="flex flex-col gap-1">
								<Input
									id={`${id}-name`}
									aria-label={m.option_value()}
									aria-invalid={error?.field === 'name' || undefined}
									bind:value={
										() => edits?.name ?? value.name,
										(name) => (attributeValueEdits[value.id] = { ...edits, name })
									}
									onchange={() => saveAttributeValue(attribute, value, 'name')}
								/>
								{#if error?.field === 'name'}
									<p class="text-xs text-destructive">{error.message}</p>
								{/if}
							</div>
						</Table.Cell>
						<Table.Cell>
							{@render codeField(
								`${id}-code`,
								() => edits?.code ?? value.code ?? '',
								(code) => (attributeValueEdits[value.id] = { ...edits, code }),
								error?.field === 'code' ? error.message : undefined,
								() => saveAttributeValue(attribute, value, 'code')
							)}
						</Table.Cell>
						<Table.Cell class="text-right tabular-nums">{value.uses}</Table.Cell>
						<Table.Cell>
							<RowEditActions
								pending={false}
								onremove={() => askEntryDeletion(attribute, value, attributeValues)}
							/>
						</Table.Cell>
					</Table.Row>
				{/each}
			</Table.Body>
		</Table.Root>
		<TablePagination view={attributeTable} list="values" />
	</div>
{/snippet}

<!-- A code is written in capitals; when it is refused, the reason shows under it. -->
{#snippet codeField(
	id: string,
	get: () => string,
	set: (code: string) => void,
	error?: string,
	onchange?: () => void
)}
	<div class="flex flex-col gap-1">
		<Input
			{id}
			class="w-32 font-mono"
			aria-label={m.settings_code()}
			aria-invalid={error !== undefined || undefined}
			bind:value={get, (code) => set(code.toUpperCase())}
			{onchange}
		/>
		{#if error}<p class="text-xs text-destructive">{error}</p>{/if}
	</div>
{/snippet}

<Dialog.Root open={newAttribute !== null} onOpenChange={(open) => !open && (newAttribute = null)}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{m.settings_attribute_add()}</Dialog.Title>
		</Dialog.Header>
		{#if newAttribute}
			{const attribute = $derived(newAttribute)}
			<Dialog.Body class="grid content-start gap-4 sm:grid-cols-2">
				<Field.Field>
					<Field.Label for="attribute-new-name" required>{m.option_name()}</Field.Label>
					<Input
						id="attribute-new-name"
						required
						aria-invalid={newAttributeError !== undefined || undefined}
						bind:value={attribute.name}
					/>
				</Field.Field>
				<Field.Field>
					<Field.Label for="attribute-new-kind">{m.option_kind()}</Field.Label>
					<Select.Root type="single" bind:value={attribute.shape}>
						<Select.Trigger id="attribute-new-kind" class="w-full">
							{attributeKinds[attribute.shape]()}
						</Select.Trigger>
						<Select.Content>
							{#each Object.entries(attributeKinds) as [shape, label] (shape)}
								<Select.Item value={shape} label={label()} />
							{/each}
						</Select.Content>
					</Select.Root>
				</Field.Field>
				{#if newAttributeError}
					<p class="text-sm text-destructive sm:col-span-2">{newAttributeError}</p>
				{/if}
			</Dialog.Body>
			<Dialog.Footer>
				<Dialog.Close>
					{#snippet child({ props })}
						<Button variant="outline" {...props}>{m.cancel()}</Button>
					{/snippet}
				</Dialog.Close>
				<ActionButton action={createAttribute} disabled={!attribute.name.trim()}>
					{m.create()}
				</ActionButton>
			</Dialog.Footer>
		{/if}
	</Dialog.Content>
</Dialog.Root>

{#if deletion}
	<DeletionDialog bind:open={deleting} {...deletion} />
{/if}
