<script lang="ts">
	import PlusIcon from '@lucide/svelte/icons/plus';
	import RotateCcwIcon from '@lucide/svelte/icons/rotate-ccw';
	import { resetMode, setMode, userPrefersMode } from 'mode-watcher';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';
	import XIcon from '@lucide/svelte/icons/x';
	import { untrack } from 'svelte';
	import { toast } from 'svelte-sonner';

	import { resolve } from '$app/paths';
	import { ApiError } from '#lib/api/errors.js';
	import { ApiList } from '#lib/api-list.svelte.js';
	import { Autosave, savesEnded } from '#lib/autosave.svelte.js';
	import ShownValue from '#lib/components/ShownValue.svelte';
	import AddRow from '#lib/components/AddRow.svelte';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import ColorInput from '#lib/components/ColorInput.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import IconButton from '#lib/components/IconButton.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import RowEditActions from '#lib/components/RowEditActions.svelte';
	import SaveStatus from '#lib/components/SaveStatus.svelte';
	import Section from '#lib/components/Section.svelte';
	import TabbedHeader from '#lib/components/TabbedHeader.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { editableRow, requiredCell } from '#lib/editable-row.js';
	import { m } from '#lib/paraglide/messages.js';
	import { changeDisplay, display, type DisplayPatch } from '#lib/display.svelte.js';
	import { changeLanguage, language } from '#lib/language.svelte.js';
	import { locales } from '#lib/paraglide/runtime.js';
	import { UrlTab } from '#lib/url-tab.svelte.js';

	import {
		addEntry,
		addReferential,
		changeEntry,
		deleteEntry,
		deleteReferential,
		entryUses,
		listEntries,
		listReferentials,
		referentialUses,
		renameReferential,
		rgbToShade,
		shadeToRgb,
		type Builtin,
		type BuiltinReferential,
		type Entry,
		type EntryPatch,
		type NewReferential,
		type UserReferential,
		type UserShape
	} from './referentials.js';
	import {
		changeSettings,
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

	const partLabels: Record<SkuPart, () => string> = {
		collection: m.product_collection,
		category: m.product_category,
		name: m.product_name,
		options: m.product_options
	};
	const shownCosts: Record<ShownCost, () => string> = {
		lowest: m.settings_cost_lowest,
		median: m.settings_cost_median,
		average: m.settings_cost_average,
		highest: m.settings_cost_highest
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
	const languageNames: Record<string, string> = { fr: 'Français', en: 'English' };
	const attributeKinds: Record<UserShape, () => string> = {
		code: m.option_kind_text,
		colour: m.option_kind_color
	};
	/** The colour a value of a colour attribute shows until a shade is picked for it. */
	const DEFAULT_COLOUR = 'rgb(200 200 200)';

	const vocabularyLabels: Record<BuiltinReferential, () => string> = {
		collection: m.settings_type_collection,
		product_category: m.settings_type_product_category,
		material_category: m.settings_type_material_category,
		filament_kind: m.settings_type_filament_kind,
		file_type: m.settings_type_file_kind
	};

	const tab = new UrlTab({
		'reference-data': m.settings_tab_reference_data,
		products: m.settings_tab_products,
		machines: m.settings_tab_machines,
		display: m.settings_tab_display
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
		referentials.items.filter((referential): referential is Builtin => 'builtin' in referential)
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
	/** The name typed for an attribute, by attribute, until it is saved; a refusal shows its reason beside it. */
	let attributeEdits = $state<Record<number, string>>({});
	let attributeErrors = $state<Record<number, string>>({});
	/** The fields changed in an attribute's values, by value, until they are saved, the shade as `#rrggbb` or `null` once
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
	let deletion = $state<{
		title: string;
		description: string;
		alsoDeleted?: string[];
		kept?: { caption: string; names: string[] };
		/** The terms that can replace the used term deleted, the one chosen, and why the API refused it. */
		replacing?: { terms: Entry[]; chosen: string; error?: string };
		remove: () => Promise<unknown>;
	}>();
	let deleting = $state(false);
	let patternField = $state<HTMLInputElement | null>(null);

	/** The settings of the products and machines, once read. */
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

	/** Saves a change to the settings of the products and machines, unless a field was left empty. */
	function saveSettings(patch: SettingsPatch) {
		if (Object.values(patch).some((value) => value === undefined)) return;

		void autosave.save(() => changeSettings(patch), '/api/settings');
	}

	/** The page sizes as typed, saved when their field is left. */
	const pageSizes = $state({
		list_rows_per_page: String(display.list_rows_per_page),
		table_rows_per_page: String(display.table_rows_per_page)
	});

	/** Saves a display setting through the API, after any save of the settings still in flight. */
	function saveDisplay(patch: DisplayPatch) {
		void autosave.save(() => changeDisplay(patch), '/api/settings');
	}

	function savePageSize(key: keyof typeof pageSizes) {
		saveDisplay({ [key]: Number(pageSizes[key]) });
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
		shownKind = kind;
		values.items = [];
		closeEntry();
		reload(values);
	}

	function chooseAttribute(id: number) {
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

		closeEntry();
		reloadReferentials();
	}

	function closeEntry() {
		newEntry = null;
		newEntryError = undefined;
	}

	/** Deletes the term once confirmed; the items using it take the term chosen to replace it. */
	async function askEntryDeletion(vocabulary: Builtin, value: Entry) {
		const uses = await entryUses(vocabulary.id, value.id).catch(failed);
		const replacing =
			uses.length > 0
				? { terms: values.items.filter((term) => term.id !== value.id), chosen: '' }
				: undefined;

		askDeletion({
			title: m.delete_title({ name: value.name }),
			description: replacing
				? m.settings_entry_replace_description()
				: m.settings_entry_delete_description(),
			kept: { caption: m.settings_entry_replace_uses(), names: uses.map((use) => use.name) },
			replacing,
			remove: async () => {
				// The dialog's state, which shows a refused replacement's reason.
				const shown = deletion?.replacing;

				if (shown) {
					shown.error = undefined;
					await deleteEntry(vocabulary.id, value.id, Number(shown.chosen)).catch(
						(error: unknown) => {
							shown.error =
								error instanceof ApiError && error.code === 'name_taken'
									? m.settings_entry_replacement_taken()
									: ApiError.message(error);
							throw error;
						}
					);
				} else {
					await deleteEntry(vocabulary.id, value.id).catch(failed);
				}
				values.deleted(value.id);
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
						if (attributeEdits[id] === name) delete attributeEdits[id];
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
	async function askAttributeDeletion(attribute: UserReferential) {
		const [values, uses] = await Promise.all([
			listEntries(attribute.id),
			referentialUses(attribute.id)
		]).catch(failed);
		const alsoDeleted = [...values.map((value) => value.name), ...uses];

		askDeletion({
			title: m.delete_title({ name: attribute.name }),
			description:
				alsoDeleted.length > 0
					? m.settings_option_delete_listed()
					: m.settings_option_delete_description(),
			alsoDeleted,
			remove: async () => {
				await deleteReferential(attribute.id).catch(failed);
				referentials.deleted(attribute.id);
				attributeValues.items = [];
				reloadReferentials();
			}
		});
	}

	/** Deletes the value once confirmed, listing the variants deleted with it and the options it is removed from. */
	async function askAttributeValueDeletion(attribute: UserReferential, value: Entry) {
		const uses = await entryUses(attribute.id, value.id).catch(failed);
		const namesOf = (item: string) =>
			uses.filter((use) => use.item === item).map((use) => use.name);
		const variants = namesOf('product_variant');

		askDeletion({
			title: m.delete_title({ name: value.name }),
			description:
				variants.length > 0
					? m.settings_value_delete_variants()
					: m.settings_value_delete_description(),
			alsoDeleted: variants,
			kept: {
				caption: m.settings_value_delete_options(),
				names: namesOf('product_version_option')
			},
			remove: async () => {
				await deleteEntry(attribute.id, value.id).catch(failed);
				attributeValues.deleted(value.id);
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
				shade: attribute.shape === 'colour' && newValue.colour ? rgbToShade(newValue.colour) : null
			});
		} catch (error) {
			newValueError = ApiError.message(error);
			return;
		}

		closeValue();
		reloadReferentials();
	}

	function closeValue() {
		newValue = null;
		newValueError = undefined;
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
	<title>{m.settings_title()} · {m.app_name()}</title>
</svelte:head>

<TabbedHeader title={m.settings_title()} href={resolve('/settings')} {tab}>
	<SaveStatus {autosave} />
</TabbedHeader>

<main class="flex flex-col gap-4 p-6">
	{#if autosave.status === 'failed'}
		<p class="text-sm text-destructive">{m.autosave_failed_hint()}</p>
	{/if}

	<Tabs.Root value={tab.current} onValueChange={(value: string) => tab.open(value)}>
		<Tabs.List>
			<Tabs.Trigger value="reference-data">{m.settings_tab_reference_data()}</Tabs.Trigger>
			<Tabs.Trigger value="products">{m.settings_tab_products()}</Tabs.Trigger>
			<Tabs.Trigger value="machines">{m.settings_tab_machines()}</Tabs.Trigger>
			<Tabs.Trigger value="display">{m.settings_tab_display()}</Tabs.Trigger>
		</Tabs.List>

		<!-- A field saves when it is left or, for a choice, when it is picked; rows of a table save the same way. A row
		being added saves once confirmed, and the vocabularies' terms save each field themselves. -->
		<form class="mt-4" onsubmit={(event) => event.preventDefault()}>
			<Tabs.Content value="reference-data" class="flex flex-col gap-8">
				<Section collapsible title={m.settings_vocabularies()}>
					<div class="grid md:grid-cols-[16rem_minmax(0,1fr)]">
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

				<Section collapsible title={m.settings_attributes()}>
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
					<div class="grid md:grid-cols-[16rem_minmax(0,1fr)]">
						<div
							role="group"
							class="flex flex-col gap-1 border-b p-2 md:border-r md:border-b-0"
							aria-label={m.settings_attributes()}
						>
							{#each attributes as attribute (attribute.id)}
								<div class="flex items-center gap-1">
									<div class="min-w-0 flex-1">
										{@render navItem(
											attribute.name,
											`${attributeKinds[attribute.shape]()} · ${count(attribute.size, m.settings_value_one, m.settings_value_other)}`,
											attribute === shownAttribute,
											() => chooseAttribute(attribute.id)
										)}
									</div>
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
				</Section>
			</Tabs.Content>

			<Tabs.Content value="products" class="flex flex-col gap-8">
				{#if settings}
					<Section title={m.settings_sku_section()} padded>
						<div class="grid items-start gap-4 sm:grid-cols-2 lg:grid-cols-3">
							<Field.Field
								class="lg:col-span-2"
								data-saved-alone
								onchange={() => saveSettings({ sku_pattern: settings!.sku_pattern })}
							>
								<HintedLabel
									for="sku-pattern"
									label={m.settings_sku_template()}
									hint={m.settings_sku_pattern_hint()}
								/>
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
								<HintedLabel
									for="shown-cost"
									label={m.settings_shown_cost()}
									hint={m.settings_shown_cost_hint()}
								/>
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
					<Section title={m.settings_margins()} padded>
						<div class="grid items-start gap-4 sm:grid-cols-2 lg:grid-cols-3">
							<Field.Field
								data-saved-alone
								onchange={() =>
									saveSettings({ direct_target_margin: settings!.direct_target_margin })}
							>
								<HintedLabel
									for="margin-direct"
									label={m.variant_margin_direct()}
									hint={m.settings_margin_hint()}
								/>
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
								<HintedLabel
									for="margin-reseller"
									label={m.variant_margin_reseller()}
									hint={m.settings_margin_hint()}
								/>
								<QuantityInput
									id="margin-reseller"
									bind:value={settings.reseller_target_margin}
									units={[{ label: '%', factor: 0.01 }]}
								/>
							</Field.Field>
						</div>
					</Section>
				{/if}
			</Tabs.Content>

			<Tabs.Content value="machines" class="flex flex-col gap-8">
				{#if settings}
					<Section title={m.settings_machines_wear()} padded>
						<div class="grid items-start gap-4 sm:grid-cols-2 lg:grid-cols-3">
							<Field.Field
								data-saved-alone
								onchange={() => saveSettings({ lifetime_warning: settings!.lifetime_warning })}
							>
								<HintedLabel
									for="lifetime-warning"
									label={m.settings_lifetime_warning()}
									hint={m.settings_lifetime_warning_hint()}
								/>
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

			<Tabs.Content value="display" class="flex flex-col gap-8">
				<Section title={m.settings_interface()} padded>
					<div class="grid items-start gap-4 sm:grid-cols-2 lg:grid-cols-4">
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
					<div class="grid items-start gap-4 sm:grid-cols-2 lg:grid-cols-3">
						<Field.Field data-saved-alone onchange={() => savePageSize('list_rows_per_page')}>
							<Field.Label for="page-size">{m.settings_page_size()}</Field.Label>
							<QuantityInput
								id="page-size"
								bind:value={pageSizes.list_rows_per_page}
								units={[{ label: m.settings_rows(), factor: 1 }]}
							/>
						</Field.Field>
						<Field.Field data-saved-alone onchange={() => savePageSize('table_rows_per_page')}>
							<HintedLabel
								for="nested-page-size"
								label={m.settings_nested_page_size()}
								hint={m.settings_nested_page_size_hint()}
							/>
							<QuantityInput
								id="nested-page-size"
								bind:value={pageSizes.table_rows_per_page}
								units={[{ label: m.settings_rows(), factor: 1 }]}
							/>
						</Field.Field>
					</div>
				</Section>
				<Section title={m.settings_units()} padded>
					<div class="grid items-start gap-4 sm:grid-cols-2 lg:grid-cols-4">
						{#each Object.entries(preferred) as [kind, choice] (kind)}
							{@const key = kind as keyof typeof preferred}
							<Field.Field>
								<Field.Label for={`unit-${kind}`}>{choice.label()}</Field.Label>
								<Select.Root
									type="single"
									value={display[key]}
									onValueChange={(value: string) => saveDisplay({ [key]: value })}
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
		</form>
	</Tabs.Root>
</main>

{#snippet rate(id: string, label: string, hint: string, key: 'loss_rate' | 'overhead_rate')}
	<Field.Field data-saved-alone onchange={() => saveSettings({ [key]: settings![key] })}>
		<HintedLabel for={id} {label} {hint} />
		<QuantityInput {id} bind:value={settings![key]} units={[{ label: '%', factor: 0.01 }]} />
	</Field.Field>
{/snippet}

{#snippet navItem(label: string, detail: string, current: boolean, onclick: () => void)}
	<Button
		variant="ghost"
		class="h-auto w-full flex-col items-start gap-0 px-3 py-2 text-left font-normal {current
			? 'bg-muted font-medium'
			: ''}"
		aria-current={current ? 'true' : undefined}
		{onclick}
	>
		{label}
		<!-- On the chosen item's shaded background, a muted detail would be too faint to read. -->
		<span class="text-xs font-normal {current ? 'text-foreground' : 'text-muted-foreground'}">
			{detail}
		</span>
	</Button>
{/snippet}

{#snippet vocabularyTerms(vocabulary: Builtin)}
	{@const coded = vocabulary.shape === 'code'}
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
				{#each values.items as value (value.id)}
					{@const id = `value-${value.id}`}
					{@const error = valueErrors[value.id]}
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
								onremove={() => askEntryDeletion(vocabulary, value)}
							/>
						</Table.Cell>
					</Table.Row>
				{/each}
				{#if newEntry}
					{@const entry = newEntry}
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
			</Table.Body>
		</Table.Root>
	</div>
{/snippet}

<!-- An attribute's name saves when left; its type is set at creation and only shown since. -->
{#snippet attributeDetail(attribute: UserReferential)}
	{@const nameError = attributeErrors[attribute.id]}
	<div class="flex min-w-0 flex-col" data-saved-alone>
		<div class="flex flex-wrap items-start gap-4 border-b p-4">
			<Field.Field class="w-64">
				<Field.Label for="attribute-name" required>{m.option_name()}</Field.Label>
				<Input
					id="attribute-name"
					aria-invalid={nameError !== undefined || undefined}
					bind:value={
						() => attributeEdits[attribute.id] ?? attribute.name,
						(name) => (attributeEdits[attribute.id] = name)
					}
					onchange={() => saveAttributeName(attribute)}
				/>
				{#if nameError}<p class="text-xs text-destructive">{nameError}</p>{/if}
			</Field.Field>
			<Field.Field class="w-40">
				<Field.Label for="attribute-kind">{m.option_kind()}</Field.Label>
				<ShownValue id="attribute-kind" value={attributeKinds[attribute.shape]()} />
			</Field.Field>
		</div>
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
				{#each attributeValues.items as value (value.id)}
					{@const id = `attribute-value-${value.id}`}
					{@const edits = attributeValueEdits[value.id]}
					{@const error = attributeValueErrors[value.id]}
					{@const shade = edits?.shade === undefined ? value.shade : edits.shade}
					<Table.Row class={editableRow}>
						{#if attribute.shape === 'colour'}
							<Table.Cell>
								<!-- The shade saves once picked, not at each colour crossed on the way. -->
								<div
									class="flex flex-col gap-1"
									onchange={() => saveAttributeValue(attribute, value, 'shade')}
								>
									<div class="flex items-center gap-1">
										<ColorInput
											id={`${id}-shade`}
											label={m.option_value_color()}
											bind:value={
												() => (shade ? shadeToRgb(shade) : DEFAULT_COLOUR),
												(rgb) =>
													(attributeValueEdits[value.id] = { ...edits, shade: rgbToShade(rgb) })
											}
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
								onremove={() => askAttributeValueDeletion(attribute, value)}
							/>
						</Table.Cell>
					</Table.Row>
				{/each}
				{#if newValue}
					{@const value = newValue}
					<Table.Row class={editableRow} data-pending>
						{#if attribute.shape === 'colour'}
							<Table.Cell>
								<ColorInput
									id="attribute-value-new-shade"
									label={m.option_value_color()}
									bind:value={() => value.colour ?? DEFAULT_COLOUR, (rgb) => (value.colour = rgb)}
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
			</Table.Body>
		</Table.Root>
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
			{@const attribute = newAttribute}
			<div class="grid gap-4 sm:grid-cols-2">
				<Field.Field>
					<Field.Label for="attribute-new-name" required>{m.option_name()}</Field.Label>
					<Input
						id="attribute-new-name"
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
			</div>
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

<DeleteDialog
	bind:open={deleting}
	title={deletion?.title ?? ''}
	description={deletion?.description ?? ''}
	alsoDeleted={deletion?.alsoDeleted}
	kept={deletion?.kept}
	disabled={deletion?.replacing?.chosen === ''}
	action={remove}
>
	{#if deletion?.replacing}
		{@const replacing = deletion.replacing}
		{#if replacing.terms.length > 0}
			<Field.Field>
				<Field.Label for="entry-replacement" required>{m.settings_entry_replacement()}</Field.Label>
				<Select.Root type="single" bind:value={replacing.chosen}>
					<Select.Trigger
						id="entry-replacement"
						class="w-full"
						aria-invalid={replacing.error !== undefined || undefined}
					>
						{replacing.terms.find((term) => String(term.id) === replacing.chosen)?.name ??
							m.recipe_choose()}
					</Select.Trigger>
					<Select.Content>
						{#each replacing.terms as term (term.id)}
							<Select.Item value={String(term.id)} label={term.name} />
						{/each}
					</Select.Content>
				</Select.Root>
				{#if replacing.error}
					<p class="text-sm text-destructive">{replacing.error}</p>
				{/if}
			</Field.Field>
		{:else}
			<p class="text-sm text-destructive">{m.settings_entry_no_replacement()}</p>
		{/if}
	{/if}
</DeleteDialog>
