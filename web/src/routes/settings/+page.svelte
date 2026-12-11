<script lang="ts">
	import PlusIcon from '@lucide/svelte/icons/plus';
	import RotateCcwIcon from '@lucide/svelte/icons/rotate-ccw';
	import { resetMode, setMode, userPrefersMode } from 'mode-watcher';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';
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
		currentVersion,
		optionLibrary,
		productName,
		products,
		skuOf,
		suggestedValueCode,
		uniqueCode,
		type Coded,
		type LibraryOption,
		type OptionValue
	} from '../products/example.svelte.js';
	import {
		DEFAULT_SKU_PATTERN,
		settings,
		skuParts,
		type ShownCost,
		type SkuPart
	} from './example.svelte.js';
	import {
		addTerm,
		changeTerm,
		CODED_KINDS,
		deleteTerm,
		listVocabularies,
		listTerms,
		termUses,
		type VocabularyKind,
		type VocabularySummary,
		type Term,
		type TermPatch
	} from './vocabularies.js';

	// Each change is sent as soon as it is made; outside the vocabularies, the example stands in for the API.
	const autosave = new Autosave(() => new Promise((resolve) => setTimeout(resolve, 500)));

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
	const optionKinds: Record<LibraryOption['kind'], () => string> = {
		text: m.option_kind_text,
		color: m.option_kind_color
	};

	const vocabularyLabels: Record<VocabularyKind, () => string> = {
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
	let newOption = $state<LibraryOption | null>(null);
	// The vocabulary and the attribute shown on the right of their section, the first ones until others are chosen.
	let shownVocabulary = $state<VocabularyKind>('collection');
	let vocabularies = $state<VocabularySummary[]>([]);
	const values = new ApiList(() => listTerms(shownVocabulary));
	/** Why the API refused a change to a value's field, by value, until the value is saved again. */
	let valueErrors = $state<Record<number, { field: keyof TermPatch; message: string }>>({});
	/** The text typed in a value's fields, by value, until it is saved: listing the values again never replaces it. */
	let valueEdits = $state<Record<number, { name?: string; code?: string }>>({});
	let selectedAttribute = $state<LibraryOption>();
	const shownAttribute = $derived(
		selectedAttribute && optionLibrary.includes(selectedAttribute)
			? selectedAttribute
			: optionLibrary[0]
	);
	let newValue = $state<{ option: LibraryOption; value: OptionValue } | null>(null);
	let deletion = $state<{
		title: string;
		description: string;
		affected: string[];
		remove: () => Promise<unknown>;
	}>();
	let deleting = $state(false);
	let patternField = $state<HTMLInputElement | null>(null);

	// A variant of the example, to show what the parts make.
	const sample = $derived.by(() => {
		const product = products[0];
		const version = currentVersion(product);
		const variant = version.variants[0];

		return variant ? skuOf(product, version, variant.options) : '';
	});

	/** The count with its word, in the singular for one. */
	function count(
		number: number,
		one: (inputs: { count: number }) => string,
		other: (inputs: { count: number }) => string
	) {
		return (number === 1 ? one : other)({ count: number });
	}

	function save() {
		void autosave.save();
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

	/** Lists the shown vocabulary's terms again, showing why it failed without failing what asked for it. */
	function reloadValues() {
		void values
			.load()
			.catch(failed)
			.catch(() => {});
	}

	/** Lists the vocabularies and the shown vocabulary's terms again. */
	function reloadVocabularies() {
		void listVocabularies()
			.then((listed) => (vocabularies = listed))
			.catch(failed)
			.catch(() => {});
		reloadValues();
	}

	// Lists them again once a save ends, by this page or one left since.
	$effect(() => {
		void savesEnded();
		untrack(reloadVocabularies);
	});

	function chooseVocabulary(kind: VocabularyKind) {
		shownVocabulary = kind;
		values.items = [];
		closeEntry();
		reloadValues();
	}

	function chooseAttribute(option: LibraryOption) {
		selectedAttribute = option;
		newValue = null;
	}

	/** A value's field as shown: the text typed in it until saved, otherwise as listed. */
	function shownField(value: Term, field: 'name' | 'code') {
		return valueEdits[value.id]?.[field] ?? value[field] ?? '';
	}

	function editField(value: Term, field: 'name' | 'code', text: string) {
		valueEdits[value.id] = { ...valueEdits[value.id], [field]: text };
	}

	/**
	 * Saves a field of a value as typed when left. Once saved, the field shows the value as listed again; a refusal
	 * keeps the typed text and shows its reason beside the field.
	 */
	function saveValue(kind: VocabularyKind, value: Term, field: 'name' | 'code') {
		const id = value.id;
		const text = valueEdits[id]?.[field];

		if (text === undefined) return;

		delete valueErrors[id];
		void autosave.save(
			() =>
				changeTerm(kind, id, { [field]: text }).then(
					(saved) => {
						if (valueEdits[id]?.[field] === text) delete valueEdits[id][field];
						values.saved(saved);
					},
					(error: unknown) => {
						valueErrors[id] = { field, message: ApiError.message(error) };
						throw error;
					}
				),
			`/api/vocabularies/${kind}/terms/${id}`
		);
	}

	function clash(list: Coded[], entry: Coded) {
		return list.some((other) => other !== entry && other.code === entry.code);
	}

	async function confirmEntry() {
		if (!newEntry) return;

		const kind = shownVocabulary;
		const code = newEntry.code.trim();

		try {
			await addTerm(kind, { name: newEntry.name, code: code === '' ? null : code });
		} catch (error) {
			newEntryError = ApiError.message(error);
			return;
		}

		closeEntry();
		reloadVocabularies();
	}

	function closeEntry() {
		newEntry = null;
		newEntryError = undefined;
	}

	/** Deletes the value once confirmed; the items using it stay, with the field to fill in again. */
	async function askEntryDeletion(kind: VocabularyKind, value: Term) {
		const affected = await termUses(kind, value.id).catch(failed);

		askDeletion({
			title: m.delete_title({ name: value.name }),
			description: m.settings_entry_delete_description(),
			affected,
			remove: async () => {
				await deleteTerm(kind, value.id).catch(failed);
				values.deleted(value.id);
				reloadVocabularies();
			}
		});
	}

	/** Applies a change to the example once its fake request ends, then shows it as saved. */
	async function changeExample(apply: () => void) {
		await new Promise((resolve) => setTimeout(resolve, 600));
		apply();
		save();
	}

	/** Puts a part where the cursor stands in the pattern, or at its end. */
	function insertPart(part: SkuPart) {
		const at = patternField?.selectionStart ?? settings.skuPattern.length;

		settings.skuPattern = `${settings.skuPattern.slice(0, at)}{${part}}${settings.skuPattern.slice(at)}`;
		save();
		patternField?.focus();
	}

	/** The options of the products made from the library option, each with its product. */
	function productOptions(option: LibraryOption) {
		return products.flatMap((product) =>
			product.versions.flatMap((version) =>
				version.options
					.filter((item) => item.source === option.name)
					.map((item) => ({ product, version, item }))
			)
		);
	}

	function productsUsing(option: LibraryOption) {
		return [...new Set(productOptions(option).map(({ product }) => product))];
	}

	function renameOption(option: LibraryOption, name: string) {
		for (const { item } of productOptions(option)) item.source = name;
		option.name = name;
	}

	/** Renames a value, in the products' options and their variants too. */
	function renameValue(option: LibraryOption, value: OptionValue, name: string) {
		for (const { version, item } of productOptions(option)) {
			item.values = item.values.map((other) => (other === value.name ? name : other));
			for (const variant of version.variants) {
				if (variant.options[item.name] === value.name) variant.options[item.name] = name;
			}
		}
		value.name = name;
	}

	/** Deletes the option; the products keep theirs, to attach to another library option. */
	function askOptionDeletion(option: LibraryOption) {
		const using = productOptions(option);

		askDeletion({
			title: m.delete_title({ name: option.name }),
			description: m.settings_option_delete_description(),
			affected: productsUsing(option).map(productName),
			remove: () =>
				changeExample(() => {
					for (const { item } of using) item.source = '';
					optionLibrary.splice(optionLibrary.indexOf(option), 1);
				})
		});
	}

	function variantsUsing(option: LibraryOption, value: OptionValue) {
		return productOptions(option).flatMap(({ version, item }) =>
			version.variants
				.filter((variant) => variant.options[item.name] === value.name)
				.map((variant) => ({ variant, item }))
		);
	}

	/** Deletes the value; the variants using it stay, without a value for the option. */
	function askValueDeletion(option: LibraryOption, value: OptionValue) {
		const using = variantsUsing(option, value);

		askDeletion({
			title: m.delete_title({ name: value.name }),
			description: m.settings_value_delete_description(),
			affected: using.map(({ variant }) => variant.sku),
			remove: () =>
				changeExample(() => {
					for (const { item } of productOptions(option)) {
						item.values = item.values.filter((other) => other !== value.name);
					}
					for (const { variant, item } of using) variant.options[item.name] = '';
					option.values.splice(option.values.indexOf(value), 1);
				})
		});
	}

	async function createOption() {
		const option = newOption && { ...$state.snapshot(newOption), name: newOption.name.trim() };

		await new Promise((resolve) => setTimeout(resolve, 600));

		if (!option) return;

		optionLibrary.push(option);
		chooseAttribute(optionLibrary[optionLibrary.length - 1]);
		setTimeout(() => (newOption = null), 500);
	}

	function startValue(option: LibraryOption) {
		newValue = {
			option,
			value: {
				name: '',
				code: '',
				color: option.kind === 'color' ? 'rgb(200 200 200)' : undefined
			}
		};
	}

	function valueReady(option: LibraryOption, value: OptionValue) {
		return Boolean(
			value.name.trim() &&
			value.code &&
			!option.values.some((other) => other.name === value.name.trim()) &&
			!clash(option.values, value)
		);
	}

	function confirmValue() {
		if (!newValue) return;

		newValue.option.values.push({ ...newValue.value, name: newValue.value.name.trim() });
		newValue = null;
		save();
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
		<form
			class="mt-4"
			onchange={(event) =>
				(event.target as Element).closest('[data-pending], [data-saved-alone]')
					? undefined
					: save()}
			onsubmit={(event) => event.preventDefault()}
		>
			<Tabs.Content value="reference-data" class="flex flex-col gap-8">
				<Section collapsible title={m.settings_vocabularies()}>
					<div class="grid md:grid-cols-[16rem_minmax(0,1fr)]">
						<div
							role="group"
							class="flex flex-col gap-1 border-b p-2 md:border-r md:border-b-0"
							aria-label={m.settings_vocabularies()}
						>
							{#each vocabularies as vocabulary (vocabulary.kind)}
								{@render navItem(
									vocabularyLabels[vocabulary.kind](),
									count(vocabulary.size, m.settings_value_one, m.settings_value_other),
									vocabulary.kind === shownVocabulary,
									() => chooseVocabulary(vocabulary.kind)
								)}
							{/each}
						</div>
						{@render vocabularyTerms(shownVocabulary)}
					</div>
				</Section>

				<Section collapsible title={m.settings_attributes()}>
					{#snippet actions()}
						<Button
							variant="outline"
							onclick={() => (newOption = { name: '', kind: 'text', values: [] })}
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
							{#each optionLibrary as option (option)}
								<div class="flex items-center gap-1">
									<div class="min-w-0 flex-1">
										{@render navItem(
											option.name,
											`${optionKinds[option.kind]()} · ${count(option.values.length, m.settings_value_one, m.settings_value_other)}`,
											option === shownAttribute,
											() => chooseAttribute(option)
										)}
									</div>
									<IconButton
										label={m.delete()}
										tone="destructive"
										onclick={() => askOptionDeletion(option)}
									>
										<Trash2Icon />
									</IconButton>
								</div>
							{/each}
						</div>
						<div class="flex min-w-0 flex-col">
							{#if shownAttribute}
								{@const option = shownAttribute}
								<div class="flex flex-wrap items-end gap-4 border-b p-4">
									{@render optionFields('option', option)}
								</div>
								<Table.Root>
									<Table.Header>
										<Table.Row>
											{#if option.kind === 'color'}
												<Table.Head class="w-20">{m.option_kind_color()}</Table.Head>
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
										{#each option.values as value, at (value)}
											{@render valueRow(option, value, `option-value-${at}`, false)}
										{/each}
										{#if newValue?.option === option}
											{@render valueRow(option, newValue.value, 'option-value-new', true)}
										{:else}
											<AddRow
												columns={option.kind === 'color' ? 5 : 4}
												label={m.option_value_add()}
												onclick={() => startValue(option)}
											/>
										{/if}
									</Table.Body>
								</Table.Root>
							{/if}
						</div>
					</div>
				</Section>
			</Tabs.Content>

			<Tabs.Content value="products" class="flex flex-col gap-8">
				<Section title={m.settings_sku_section()} padded>
					<div class="grid items-start gap-4 sm:grid-cols-2 lg:grid-cols-3">
						<Field.Field class="lg:col-span-2">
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
									bind:value={settings.skuPattern}
								/>
								{#if settings.skuPattern !== DEFAULT_SKU_PATTERN}
									<IconButton
										label={m.settings_sku_reset()}
										onclick={() => {
											settings.skuPattern = DEFAULT_SKU_PATTERN;
											save();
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
							<!-- What the pattern makes for a variant of the example; it is shown, not typed. -->
							<ShownValue id="sku-example" class="font-mono" value={sample} />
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
								value={settings.shownCost}
								onValueChange={(value: string) => {
									settings.shownCost = value as ShownCost;
									save();
								}}
							>
								<Select.Trigger id="shown-cost" class="w-full">
									{shownCosts[settings.shownCost]()}
								</Select.Trigger>
								<Select.Content>
									{#each Object.entries(shownCosts) as [value, label] (value)}
										<Select.Item {value} label={label()} />
									{/each}
								</Select.Content>
							</Select.Root>
						</Field.Field>
						{@render factor(
							'loss-factor',
							m.settings_loss_factor(),
							m.settings_loss_factor_hint(),
							'lossFactor'
						)}
						{@render factor(
							'overhead-factor',
							m.settings_overhead_factor(),
							m.settings_overhead_factor_hint(),
							'overheadFactor'
						)}
					</div>
				</Section>
				<Section title={m.settings_margins()} padded>
					<div class="grid items-start gap-4 sm:grid-cols-2 lg:grid-cols-3">
						<Field.Field>
							<HintedLabel
								for="margin-direct"
								label={m.variant_margin_direct()}
								hint={m.settings_margin_hint()}
							/>
							<QuantityInput
								id="margin-direct"
								bind:value={settings.targetMargins.direct}
								units={[{ label: '%', factor: 1 }]}
							/>
						</Field.Field>
						<Field.Field>
							<HintedLabel
								for="margin-reseller"
								label={m.variant_margin_reseller()}
								hint={m.settings_margin_hint()}
							/>
							<QuantityInput
								id="margin-reseller"
								bind:value={settings.targetMargins.reseller}
								units={[{ label: '%', factor: 1 }]}
							/>
						</Field.Field>
					</div>
				</Section>
			</Tabs.Content>

			<Tabs.Content value="machines" class="flex flex-col gap-8">
				<Section title={m.settings_machines_wear()} padded>
					<div class="grid items-start gap-4 sm:grid-cols-2 lg:grid-cols-3">
						<Field.Field>
							<HintedLabel
								for="lifetime-warning"
								label={m.settings_lifetime_warning()}
								hint={m.settings_lifetime_warning_hint()}
							/>
							<QuantityInput
								id="lifetime-warning"
								bind:value={settings.lifetimeWarning}
								units={[{ label: '%', factor: 1 }]}
							/>
						</Field.Field>
					</div>
				</Section>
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

	<p class="text-xs text-muted-foreground">{m.example_data()}</p>
</main>

{#snippet factor(id: string, label: string, hint: string, key: 'lossFactor' | 'overheadFactor')}
	<Field.Field>
		<HintedLabel for={id} {label} {hint} />
		<QuantityInput {id} bind:value={settings[key]} units={[{ label: '×', factor: 1 }]} />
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

{#snippet vocabularyTerms(kind: VocabularyKind)}
	{@const coded = CODED_KINDS.has(kind)}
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
									onchange={() => saveValue(kind, value, 'name')}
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
									() => saveValue(kind, value, 'code')
								)}
							</Table.Cell>
						{/if}
						<Table.Cell class="text-right tabular-nums">{value.uses}</Table.Cell>
						<Table.Cell>
							<RowEditActions pending={false} onremove={() => askEntryDeletion(kind, value)} />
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
								onconfirm={confirmEntry}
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

<!-- On a page the fields keep a set width; in a dialog they share its width. -->
{#snippet optionFields(id: string, option: LibraryOption, inline = true)}
	<Field.Field class={inline ? 'w-64' : ''}>
		<Field.Label for={`${id}-name`} required>{m.option_name()}</Field.Label>
		<Input
			id={`${id}-name`}
			bind:value={
				() => option.name,
				(name) => (option === newOption ? (option.name = name) : renameOption(option, name))
			}
		/>
	</Field.Field>
	<Field.Field class={inline ? 'w-40' : ''}>
		<Field.Label for={`${id}-kind`}>{m.option_kind()}</Field.Label>
		<Select.Root
			type="single"
			bind:value={
				() => option.kind,
				(kind) => {
					option.kind = kind;
					if (option !== newOption) save();
				}
			}
		>
			<Select.Trigger id={`${id}-kind`} class="w-full">{optionKinds[option.kind]()}</Select.Trigger>
			<Select.Content>
				{#each Object.entries(optionKinds) as [kind, label] (kind)}
					<Select.Item value={kind} label={label()} />
				{/each}
			</Select.Content>
		</Select.Root>
	</Field.Field>
{/snippet}

<!-- A value of an option; a new one gets its code from its name, as long as no code is typed. -->
{#snippet valueRow(option: LibraryOption, value: OptionValue, id: string, pending: boolean)}
	<Table.Row class={editableRow} data-pending={pending || undefined}>
		{#if option.kind === 'color'}
			<Table.Cell>
				<ColorInput
					id={`${id}-color`}
					label={m.option_value_color()}
					bind:value={() => value.color ?? '', (color) => (value.color = color)}
				/>
			</Table.Cell>
		{/if}
		<Table.Cell class={requiredCell(pending)}>
			<Input
				id={`${id}-name`}
				aria-label={m.option_value()}
				bind:value={
					() => value.name,
					(name) => (pending ? (value.name = name) : renameValue(option, value, name))
				}
				onchange={() => (value.code ||= uniqueCode(option.values, suggestedValueCode(value.name)))}
			/>
		</Table.Cell>
		<Table.Cell class={requiredCell(pending)}>
			{@render codeField(
				`${id}-code`,
				() => value.code,
				(code) => (value.code = code),
				clash(option.values, value) ? m.settings_code_taken() : undefined
			)}
		</Table.Cell>
		<Table.Cell class="text-right tabular-nums">
			{pending ? '' : variantsUsing(option, value).length}
		</Table.Cell>
		<Table.Cell>
			<RowEditActions
				{pending}
				ready={valueReady(option, value)}
				onconfirm={confirmValue}
				oncancel={() => (newValue = null)}
				onremove={() => askValueDeletion(option, value)}
			/>
		</Table.Cell>
	</Table.Row>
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

<Dialog.Root open={newOption !== null} onOpenChange={(open) => !open && (newOption = null)}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{m.settings_attribute_add()}</Dialog.Title>
		</Dialog.Header>
		{#if newOption}
			{@const option = newOption}
			<div class="grid gap-4 sm:grid-cols-2">
				{@render optionFields('option-new', option, false)}
			</div>
			<Dialog.Footer>
				<Dialog.Close>
					{#snippet child({ props })}
						<Button variant="outline" {...props}>{m.cancel()}</Button>
					{/snippet}
				</Dialog.Close>
				<ActionButton
					action={createOption}
					disabled={!option.name.trim() ||
						optionLibrary.some((other) => other.name === option.name.trim())}
				>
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
	affected={deletion?.affected}
	action={remove}
/>
