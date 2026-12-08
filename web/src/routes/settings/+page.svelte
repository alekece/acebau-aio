<script lang="ts">
	import ChevronLeftIcon from '@lucide/svelte/icons/chevron-left';
	import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import { resetMode, setMode, userPrefersMode } from 'mode-watcher';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';

	import { resolve } from '$app/paths';
	import { Autosave } from '#lib/autosave.svelte.js';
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
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { editableRow, requiredCell } from '#lib/editable-row.js';
	import { m } from '#lib/paraglide/messages.js';
	import { changeLanguage, language } from '#lib/language.svelte.js';
	import { locales } from '#lib/paraglide/runtime.js';
	import { UrlTab } from '#lib/url-tab.svelte.js';

	import { categories, materials } from '../components/example.svelte.js';
	import {
		collections,
		currentVersion,
		fileKinds,
		optionLibrary,
		productCategories,
		productName,
		products,
		skuOf,
		suggestedCode,
		suggestedValueCode,
		uniqueCode,
		type Coded,
		type LibraryOption,
		type OptionValue
	} from '../products/example.svelte.js';
	import { settings, type ShownCost, type SkuPart } from './example.svelte.js';

	type ListType = 'collection' | 'productCategory' | 'materialCategory' | 'fileKind';
	/** Something using an entry of a list, which follows its renaming and is emptied by its deletion. */
	type Use = { label: string; set: (name: string) => void };

	// Each change is sent as soon as it is made; the example stands in for the API.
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
	const preferred: Record<keyof typeof settings.units, { label: () => string; units: string[] }> = {
		length: { label: m.settings_unit_length, units: ['mm', 'cm', 'm'] },
		mass: { label: m.settings_unit_mass, units: ['g', 'kg'] },
		power: { label: m.settings_unit_power, units: ['W', 'kW'] },
		duration: { label: m.settings_unit_duration, units: ['min', 'h'] }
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

	// The kinds of list are fixed: each one feeds a field of a screen. Only collections and product categories
	// carry a code, as they make up SKUs.
	const lists: Record<
		ListType,
		{ label: () => string; coded?: Coded[]; plain?: string[]; uses: (name: string) => Use[] }
	> = {
		collection: {
			label: m.settings_type_collection,
			coded: collections,
			uses: (name) =>
				products
					.filter((product) => product.collection === name)
					.map((product) => ({
						label: productName(product),
						set: (value) => (product.collection = value)
					}))
		},
		productCategory: {
			label: m.settings_type_product_category,
			coded: productCategories,
			uses: (name) =>
				products
					.filter((product) => product.category === name)
					.map((product) => ({
						label: productName(product),
						set: (value) => (product.category = value)
					}))
		},
		materialCategory: {
			label: m.settings_type_material_category,
			plain: categories,
			uses: (name) =>
				materials
					.filter((material) => material.category === name)
					.map((material) => ({
						label: material.name,
						set: (value) => (material.category = value)
					}))
		},
		fileKind: {
			label: m.settings_type_file_kind,
			plain: fileKinds,
			uses: (name) =>
				products.flatMap((product) =>
					product.versions.flatMap((version) =>
						version.files
							.filter((file) => file.kind === name)
							.map((file) => ({ label: file.name, set: (value) => (file.kind = value) }))
					)
				)
		}
	};
	const listTypes = Object.keys(lists) as ListType[];

	const tab = new UrlTab({
		lists: m.settings_tab_lists,
		products: m.settings_tab_products,
		display: m.settings_tab_display
	});

	// A new entry stays apart until confirmed, so nothing half-filled is ever saved.
	let newEntry = $state<{ name: string; code: string } | null>(null);
	let newOption = $state<LibraryOption | null>(null);
	// The list and the attribute shown on the right of their section, the first ones until others are chosen.
	let shownList = $state<ListType>('collection');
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
		remove: () => void;
	}>();
	let deleting = $state(false);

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

	function namesOf(type: ListType) {
		const list = lists[type];

		return list.coded?.map((entry) => entry.name) ?? list.plain ?? [];
	}

	/** Renames an entry, and the same name wherever it is used. */
	function rename(type: ListType, index: number, name: string) {
		const list = lists[type];

		for (const use of list.uses(namesOf(type)[index])) use.set(name);
		if (list.coded) list.coded[index].name = name;
		else if (list.plain) list.plain[index] = name;
	}

	function chooseList(type: ListType) {
		shownList = type;
		newEntry = null;
	}

	function chooseAttribute(option: LibraryOption) {
		selectedAttribute = option;
		newValue = null;
	}

	function clash(list: Coded[], entry: Coded) {
		return list.some((other) => other !== entry && other.code === entry.code);
	}

	function entryReady(entry: { name: string; code: string }) {
		const name = entry.name.trim();
		const coded = lists[shownList].coded;

		return Boolean(
			name &&
			!namesOf(shownList).includes(name) &&
			(!coded || (entry.code && !coded.some((other) => other.code === entry.code)))
		);
	}

	function suggestEntryCode() {
		const coded = lists[shownList].coded;

		if (newEntry && coded && !newEntry.code)
			newEntry.code = uniqueCode(coded, suggestedCode(newEntry.name));
	}

	function confirmEntry() {
		if (!newEntry) return;

		const list = lists[shownList];
		const name = newEntry.name.trim();

		if (list.coded) list.coded.push({ name, code: newEntry.code });
		else list.plain?.push(name);
		newEntry = null;
		save();
	}

	/** Deletes the entry; what used it stays, with the field to fill in again. */
	function askEntryDeletion(type: ListType, index: number) {
		const name = namesOf(type)[index];
		const uses = lists[type].uses(name);

		askDeletion({
			title: m.delete_title({ name }),
			description: m.settings_entry_delete_description(),
			affected: uses.map((use) => use.label),
			remove: () => {
				const list = lists[type];

				for (const use of uses) use.set('');
				list.coded?.splice(index, 1);
				list.plain?.splice(index, 1);
			}
		});
	}

	function move(at: number, by: number) {
		const parts = settings.sku.parts;

		[parts[at], parts[at + by]] = [parts[at + by], parts[at]];
		save();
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
			remove: () => {
				for (const { item } of using) item.source = '';
				optionLibrary.splice(optionLibrary.indexOf(option), 1);
			}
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
			remove: () => {
				for (const { item } of productOptions(option)) {
					item.values = item.values.filter((other) => other !== value.name);
				}
				for (const { variant, item } of using) variant.options[item.name] = '';
				option.values.splice(option.values.indexOf(value), 1);
			}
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
		const target = deletion;

		await new Promise((resolve) => setTimeout(resolve, 600));
		target?.remove();
		save();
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
			<Tabs.Trigger value="lists">{m.settings_tab_lists()}</Tabs.Trigger>
			<Tabs.Trigger value="products">{m.settings_tab_products()}</Tabs.Trigger>
			<Tabs.Trigger value="display">{m.settings_tab_display()}</Tabs.Trigger>
		</Tabs.List>

		<!-- A field saves when it is left or, for a choice, when it is picked; rows of a table save the same way. -->
		<form
			class="mt-4"
			onchange={(event) =>
				(event.target as Element).closest('[data-pending]') ? undefined : save()}
			onsubmit={(event) => event.preventDefault()}
		>
			<Tabs.Content value="lists" class="flex flex-col gap-8">
				<Section title={m.settings_lists()}>
					<div class="grid md:grid-cols-[16rem_minmax(0,1fr)]">
						<nav
							class="flex flex-col gap-1 border-b p-2 md:border-r md:border-b-0"
							aria-label={m.settings_lists()}
						>
							{#each listTypes as type (type)}
								{@render navItem(
									lists[type].label(),
									count(namesOf(type).length, m.settings_entry_one, m.settings_entry_other),
									type === shownList,
									() => chooseList(type)
								)}
							{/each}
						</nav>
						{@render listEntries(shownList)}
					</div>
				</Section>

				<Section title={m.settings_attributes()}>
					{#snippet actions()}
						<Button
							variant="outline"
							onclick={() => (newOption = { name: '', kind: 'text', values: [] })}
						>
							<PlusIcon />{m.settings_attribute_add()}
						</Button>
					{/snippet}
					<div class="grid md:grid-cols-[16rem_minmax(0,1fr)]">
						<nav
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
						</nav>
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
											{@render addRow(option.kind === 'color' ? 5 : 4, m.option_value_add(), () =>
												startValue(option)
											)}
										{/if}
									</Table.Body>
								</Table.Root>
							{/if}
						</div>
					</div>
				</Section>
			</Tabs.Content>

			<Tabs.Content value="products" class="flex flex-col gap-8">
				<Section title={m.settings_sku_pattern()} padded>
					<div class="flex flex-wrap items-start gap-4">
						<Field.Field class="w-32">
							<HintedLabel
								for="sku-prefix"
								label={m.settings_sku_prefix()}
								hint={m.settings_sku_prefix_hint()}
							/>
							<Input
								id="sku-prefix"
								class="font-mono"
								bind:value={
									() => settings.sku.prefix,
									(prefix) => (settings.sku.prefix = prefix.toUpperCase())
								}
							/>
						</Field.Field>
						<Field.Field class="w-auto">
							<HintedLabel
								for="sku-part-0"
								label={m.settings_sku_parts()}
								hint={m.settings_sku_pattern_options()}
							/>
							<!-- The parts read in the SKU's order; the arrows move one before or after its neighbour. -->
							<div class="flex flex-wrap items-center gap-2">
								{#each settings.sku.parts as item, at (item.part)}
									{@const label = partLabels[item.part]()}
									<div class="flex h-9 items-center gap-2 rounded-md border pr-1 pl-3">
										<Checkbox
											id={`sku-part-${at}`}
											checked={item.enabled}
											onCheckedChange={(checked: boolean) => {
												item.enabled = checked;
												save();
											}}
										/>
										<label for={`sku-part-${at}`} class="text-sm">{label}</label>
										<IconButton
											label={m.settings_sku_move_left({ name: label })}
											disabled={at === 0}
											onclick={() => move(at, -1)}
										>
											<ChevronLeftIcon />
										</IconButton>
										<IconButton
											label={m.settings_sku_move_right({ name: label })}
											disabled={at === settings.sku.parts.length - 1}
											onclick={() => move(at, 1)}
										>
											<ChevronRightIcon />
										</IconButton>
									</div>
								{/each}
							</div>
						</Field.Field>
						<Field.Field class="w-64">
							<HintedLabel
								for="sku-example"
								label={m.settings_sku_example()}
								hint={m.settings_sku_pattern_hint()}
							/>
							<Input id="sku-example" class="font-mono" readonly value={sample} />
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
				<Section title={m.settings_machines()} padded>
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
						<Field.Field>
							<Field.Label for="page-size">{m.settings_page_size()}</Field.Label>
							<QuantityInput
								id="page-size"
								bind:value={settings.pageSize}
								units={[{ label: m.settings_rows(), factor: 1 }]}
							/>
						</Field.Field>
						<Field.Field>
							<HintedLabel
								for="nested-page-size"
								label={m.settings_nested_page_size()}
								hint={m.settings_nested_page_size_hint()}
							/>
							<QuantityInput
								id="nested-page-size"
								bind:value={settings.nestedPageSize}
								units={[{ label: m.settings_rows(), factor: 1 }]}
							/>
						</Field.Field>
					</div>
				</Section>
				<Section title={m.settings_units()} padded>
					<div class="grid items-start gap-4 sm:grid-cols-2 lg:grid-cols-4">
						{#each Object.entries(preferred) as [kind, choice] (kind)}
							{@const key = kind as keyof typeof settings.units}
							<Field.Field>
								<Field.Label for={`unit-${kind}`}>{choice.label()}</Field.Label>
								<Select.Root
									type="single"
									value={settings.units[key]}
									onValueChange={(value: string) => {
										settings.units[key] = value;
										save();
									}}
								>
									<Select.Trigger id={`unit-${kind}`} class="w-full">
										{settings.units[key]}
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
					<p class="mt-4 text-sm text-muted-foreground">{m.settings_units_hint()}</p>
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
	<button
		type="button"
		class="flex w-full flex-col items-start rounded-md px-3 py-2 text-left text-sm outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring/50 {current
			? 'bg-muted font-medium'
			: ''}"
		aria-current={current ? 'true' : undefined}
		{onclick}
	>
		{label}
		<span class="text-xs font-normal text-muted-foreground">{detail}</span>
	</button>
{/snippet}

{#snippet listEntries(type: ListType)}
	{@const list = lists[type]}
	<Table.Root>
		<Table.Header>
			<Table.Row>
				<Table.Head>{m.option_name()}</Table.Head>
				{#if list.coded}
					<Table.Head class="w-40 min-w-40">{m.settings_code()}</Table.Head>
				{/if}
				<Table.Head class="w-32 text-right">{m.settings_used_by()}</Table.Head>
				<Table.Head class="w-28 min-w-28">
					<span class="sr-only">{m.row_actions()}</span>
				</Table.Head>
			</Table.Row>
		</Table.Header>
		<Table.Body>
			{#each namesOf(type) as name, index (`${type}-${index}`)}
				{@const coded = list.coded?.[index]}
				{@const id = `${type}-${index}`}
				<Table.Row class={editableRow}>
					<Table.Cell>
						<Input
							id={`${id}-name`}
							aria-label={m.option_name()}
							bind:value={() => name, (value) => rename(type, index, value)}
						/>
					</Table.Cell>
					{#if coded}
						<Table.Cell>
							{@render codeField(
								`${id}-code`,
								() => coded.code,
								(code) => (coded.code = code),
								clash(list.coded ?? [], coded)
							)}
						</Table.Cell>
					{/if}
					<Table.Cell class="text-right tabular-nums">{list.uses(name).length}</Table.Cell>
					<Table.Cell>
						<RowEditActions pending={false} onremove={() => askEntryDeletion(type, index)} />
					</Table.Cell>
				</Table.Row>
			{/each}
			{#if newEntry}
				{@const entry = newEntry}
				<Table.Row class={editableRow} data-pending>
					<Table.Cell class={requiredCell(true)}>
						<Input
							id="entry-new-name"
							aria-label={m.option_name()}
							bind:value={entry.name}
							onchange={suggestEntryCode}
						/>
					</Table.Cell>
					{#if list.coded}
						<Table.Cell class={requiredCell(true)}>
							{@render codeField(
								'entry-new-code',
								() => entry.code,
								(code) => (entry.code = code),
								Boolean(list.coded.some((other) => other.code === entry.code))
							)}
						</Table.Cell>
					{/if}
					<Table.Cell></Table.Cell>
					<Table.Cell>
						<RowEditActions
							pending
							ready={entryReady(entry)}
							onconfirm={confirmEntry}
							oncancel={() => (newEntry = null)}
							onremove={() => {}}
						/>
					</Table.Cell>
				</Table.Row>
			{:else}
				{@render addRow(list.coded ? 4 : 3, m.settings_list_add(), () => {
					newEntry = { name: '', code: '' };
				})}
			{/if}
		</Table.Body>
	</Table.Root>
{/snippet}

<!-- The last row of a table adds an entry: it turns into the row to fill in, and comes back under it once done. -->
{#snippet addRow(columns: number, label: string, onclick: () => void)}
	<Table.Row class="hover:bg-transparent">
		<Table.Cell colspan={columns} class="p-1">
			<button
				type="button"
				class="flex w-full items-center justify-center gap-2 rounded-md py-2 text-sm text-muted-foreground outline-none hover:bg-muted hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50 [&_svg]:size-4"
				{onclick}
			>
				<PlusIcon />{label}
			</button>
		</Table.Cell>
	</Table.Row>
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
				clash(option.values, value)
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
<!-- A code is written in capitals; no two entries of a list share one. -->
{#snippet codeField(id: string, get: () => string, set: (code: string) => void, taken: boolean)}
	<div class="flex flex-col gap-1">
		<Input
			{id}
			class="w-32 font-mono"
			aria-label={m.settings_code()}
			aria-invalid={taken || undefined}
			bind:value={get, (code) => set(code.toUpperCase())}
		/>
		{#if taken}<p class="text-xs text-destructive">{m.settings_code_taken()}</p>{/if}
	</div>
{/snippet}

<Dialog.Root open={newOption !== null} onOpenChange={(open) => !open && (newOption = null)}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{m.settings_attribute_add()}</Dialog.Title>
			<Dialog.Description>{m.create_essentials()}</Dialog.Description>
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
