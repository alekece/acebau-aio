<script lang="ts">
	import ChevronLeftIcon from '@lucide/svelte/icons/chevron-left';
	import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import { resetMode, setMode, userPrefersMode } from 'mode-watcher';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';

	import { replaceState } from '$app/navigation';
	import { Autosave } from '#lib/autosave.svelte.js';
	import ColorInput from '#lib/components/ColorInput.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import IconButton from '#lib/components/IconButton.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import RowEditActions from '#lib/components/RowEditActions.svelte';
	import SaveStatus from '#lib/components/SaveStatus.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import Section from '#lib/components/Section.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { editableRow, requiredCell } from '#lib/editable-row.js';
	import { m } from '#lib/paraglide/messages.js';
	import { changeLanguage, language } from '#lib/language.svelte.js';
	import { locales } from '#lib/paraglide/runtime.js';
	import { TableView } from '#lib/table-view.svelte.js';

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

	type Tab = 'lists' | 'options' | 'products' | 'display';
	type ListType = 'collection' | 'productCategory' | 'materialCategory' | 'fileKind';
	/** Something using an entry of a list, which follows its renaming and is emptied by its deletion. */
	type Use = { label: string; set: (name: string) => void };
	type ListRow = { type: ListType; index: number };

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

	const tabs: Tab[] = ['lists', 'options', 'products', 'display'];
	// The tab is part of the address, so a reload or a redraw in another language opens it again.
	const asked = new URL(location.href).searchParams.get('tab') as Tab;
	let tab = $state<Tab>(tabs.includes(asked) ? asked : 'lists');

	function openTab(value: string) {
		const url = new URL(location.href);

		tab = value as Tab;
		url.searchParams.set('tab', value);
		// Only the query of the current address changes, so there is nothing to resolve.
		// eslint-disable-next-line svelte/no-navigation-without-resolve
		void replaceState(url, {});
	}

	let typeFilter = $state<ListType | ''>('');
	// A new entry stays apart until confirmed, so nothing half-filled is ever saved.
	let newEntry = $state<{ type: ListType; name: string; code: string } | null>(null);
	let newOption = $state<LibraryOption | null>(null);
	// The option shown on the right, the first one until another is chosen.
	let selected = $state<LibraryOption>();
	const shown = $derived(
		selected && optionLibrary.includes(selected) ? selected : optionLibrary[0]
	);
	let newValue = $state<{ option: LibraryOption; value: OptionValue } | null>(null);
	let deletion = $state<{
		title: string;
		description: string;
		affected: string[];
		remove: () => void;
	}>();
	let deleting = $state(false);

	const rows = $derived(
		listTypes
			.filter((type) => !typeFilter || type === typeFilter)
			.flatMap((type) => namesOf(type).map((_, index): ListRow => ({ type, index })))
	);
	const listView = new TableView(() => rows, {
		type: (row) => lists[row.type].label(),
		name: (row) => nameOf(row),
		code: (row) => lists[row.type].coded?.[row.index].code ?? '',
		uses: (row) => lists[row.type].uses(nameOf(row)).length
	});

	// A variant of the example, to show what the parts make.
	const sample = $derived.by(() => {
		const product = products[0];
		const version = currentVersion(product);
		const variant = version.variants[0];

		return variant ? skuOf(product, version, variant.options) : '';
	});

	function save() {
		void autosave.save();
	}

	function namesOf(type: ListType) {
		const list = lists[type];

		return list.coded?.map((entry) => entry.name) ?? list.plain ?? [];
	}

	function nameOf(row: ListRow) {
		return namesOf(row.type)[row.index] ?? '';
	}

	/** Renames an entry, and the same name wherever it is used. */
	function rename(row: ListRow, name: string) {
		const list = lists[row.type];

		for (const use of list.uses(nameOf(row))) use.set(name);
		if (list.coded) list.coded[row.index].name = name;
		else if (list.plain) list.plain[row.index] = name;
	}

	function clash(list: Coded[], entry: Coded) {
		return list.some((other) => other !== entry && other.code === entry.code);
	}

	function entryReady(entry: { type: ListType; name: string; code: string }) {
		const name = entry.name.trim();
		const coded = lists[entry.type].coded;

		return Boolean(
			name &&
			!namesOf(entry.type).includes(name) &&
			(!coded || (entry.code && !coded.some((other) => other.code === entry.code)))
		);
	}

	function suggestEntryCode() {
		const coded = newEntry && lists[newEntry.type].coded;

		if (newEntry && coded && !newEntry.code)
			newEntry.code = uniqueCode(coded, suggestedCode(newEntry.name));
	}

	function confirmEntry() {
		if (!newEntry) return;

		const list = lists[newEntry.type];
		const name = newEntry.name.trim();

		if (list.coded) list.coded.push({ name, code: newEntry.code });
		else list.plain?.push(name);
		newEntry = null;
		save();
	}

	/** Deletes the entry; what used it stays, with the field to fill in again. */
	function askEntryDeletion(row: ListRow) {
		const name = nameOf(row);
		const uses = lists[row.type].uses(name);

		askDeletion({
			title: m.delete_title({ name }),
			description: m.settings_entry_delete_description(),
			affected: uses.map((use) => use.label),
			remove: () => {
				const list = lists[row.type];

				for (const use of uses) use.set('');
				list.coded?.splice(row.index, 1);
				list.plain?.splice(row.index, 1);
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

	function confirmOption() {
		if (!newOption) return;

		optionLibrary.push({ ...newOption, name: newOption.name.trim() });
		selected = optionLibrary[optionLibrary.length - 1];
		newOption = null;
		save();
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

<header class="flex h-12 items-center gap-2 border-b px-4">
	<Sidebar.Trigger class="-ml-1" aria-label={m.nav_toggle()} />
	<h1 class="text-sm font-medium">{m.settings_title()}</h1>
	<SaveStatus {autosave} />
</header>

<main class="flex flex-col gap-4 p-6">
	{#if autosave.status === 'failed'}
		<p class="text-sm text-destructive">{m.autosave_failed_hint()}</p>
	{/if}

	<Tabs.Root value={tab} onValueChange={openTab}>
		<Tabs.List>
			<Tabs.Trigger value="lists">{m.settings_tab_lists()}</Tabs.Trigger>
			<Tabs.Trigger value="options">{m.settings_tab_options()}</Tabs.Trigger>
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
				<Section title={m.settings_tab_lists()}>
					{#snippet actions()}
						<SearchInput bind:value={listView.search} />
						<Select.Root
							type="single"
							bind:value={() => typeFilter, (value) => (typeFilter = value)}
						>
							<Select.Trigger class="w-52" aria-label={m.settings_list_type()}>
								{typeFilter ? lists[typeFilter].label() : m.settings_all_types()}
							</Select.Trigger>
							<Select.Content>
								<Select.Item value="" label={m.settings_all_types()} />
								{#each listTypes as type (type)}
									<Select.Item value={type} label={lists[type].label()} />
								{/each}
							</Select.Content>
						</Select.Root>
						<Button
							variant="outline"
							disabled={Boolean(newEntry)}
							onclick={() => (newEntry = { type: typeFilter || 'collection', name: '', code: '' })}
						>
							<PlusIcon />{m.settings_list_add()}
						</Button>
					{/snippet}
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<SortableHead
									view={listView}
									column="type"
									label={m.settings_list_type()}
									class="w-56 min-w-56"
								/>
								<SortableHead view={listView} column="name" label={m.option_name()} />
								<SortableHead
									view={listView}
									column="code"
									label={m.settings_code()}
									class="w-40 min-w-40"
								/>
								<SortableHead
									view={listView}
									column="uses"
									label={m.settings_used_by()}
									class="w-32"
									end
								/>
								<Table.Head class="w-28 min-w-28">
									<span class="sr-only">{m.row_actions()}</span>
								</Table.Head>
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each listView.rows as row (`${row.type}-${row.index}`)}
								{@const coded = lists[row.type].coded?.[row.index]}
								{@const id = `${row.type}-${row.index}`}
								<Table.Row class={editableRow}>
									<Table.Cell class="text-muted-foreground">{lists[row.type].label()}</Table.Cell>
									<Table.Cell>
										<Input
											id={`${id}-name`}
											aria-label={m.option_name()}
											bind:value={() => nameOf(row), (name) => rename(row, name)}
										/>
									</Table.Cell>
									<Table.Cell>
										{#if coded}
											{@render codeField(
												`${id}-code`,
												() => coded.code,
												(code) => (coded.code = code),
												clash(lists[row.type].coded ?? [], coded)
											)}
										{/if}
									</Table.Cell>
									<Table.Cell class="text-right tabular-nums">
										{lists[row.type].uses(nameOf(row)).length}
									</Table.Cell>
									<Table.Cell>
										<RowEditActions pending={false} onremove={() => askEntryDeletion(row)} />
									</Table.Cell>
								</Table.Row>
							{/each}
							{#if newEntry}
								{@const entry = newEntry}
								<Table.Row class={editableRow} data-pending>
									<Table.Cell class={requiredCell(true)}>
										<Select.Root
											type="single"
											bind:value={
												() => entry.type,
												(type) => {
													entry.type = type;
													entry.code = '';
													suggestEntryCode();
												}
											}
										>
											<Select.Trigger
												id="entry-new-type"
												class="w-full"
												aria-label={m.settings_list_type()}
											>
												{lists[entry.type].label()}
											</Select.Trigger>
											<Select.Content>
												{#each listTypes as type (type)}
													<Select.Item value={type} label={lists[type].label()} />
												{/each}
											</Select.Content>
										</Select.Root>
									</Table.Cell>
									<Table.Cell class={requiredCell(true)}>
										<Input
											id="entry-new-name"
											aria-label={m.option_name()}
											bind:value={entry.name}
											onchange={suggestEntryCode}
										/>
									</Table.Cell>
									<Table.Cell class={lists[entry.type].coded ? requiredCell(true) : ''}>
										{#if lists[entry.type].coded}
											{@render codeField(
												'entry-new-code',
												() => entry.code,
												(code) => (entry.code = code),
												Boolean(lists[entry.type].coded?.some((other) => other.code === entry.code))
											)}
										{/if}
									</Table.Cell>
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
							{/if}
						</Table.Body>
					</Table.Root>
					<TablePagination view={listView} />
				</Section>
			</Tabs.Content>

			<Tabs.Content value="options" class="flex flex-col gap-8">
				<Section title={m.settings_options()}>
					{#snippet actions()}
						<Button
							variant="outline"
							disabled={Boolean(newOption)}
							onclick={() => (newOption = { name: '', kind: 'text', values: [] })}
						>
							<PlusIcon />{m.option_add()}
						</Button>
					{/snippet}
					<!-- The options on the left; the chosen one on the right, with its values. -->
					<div class="grid md:grid-cols-[16rem_minmax(0,1fr)]">
						<nav
							class="flex flex-col gap-1 border-b p-2 md:border-r md:border-b-0"
							aria-label={m.settings_options()}
						>
							{#each optionLibrary as option (option)}
								<button
									type="button"
									class="flex flex-col items-start rounded-md px-3 py-2 text-left text-sm outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring/50 {option ===
										shown && !newOption
										? 'bg-muted font-medium'
										: ''}"
									aria-current={option === shown && !newOption ? 'true' : undefined}
									onclick={() => {
										newOption = null;
										selected = option;
									}}
								>
									{option.name}
									<span class="text-xs font-normal text-muted-foreground">
										{optionKinds[option.kind]()} · {(option.values.length === 1
											? m.settings_value_one
											: m.settings_value_other)({
											count: option.values.length
										})}
									</span>
								</button>
							{/each}
						</nav>
						<div class="flex min-w-0 flex-col">
							{#if newOption}
								{@const option = newOption}
								<div class="flex flex-wrap items-end gap-4 p-4" data-pending>
									{@render optionFields('option-new', option)}
									<div class="ml-auto">
										<RowEditActions
											pending
											ready={Boolean(
												option.name.trim() &&
												!optionLibrary.some((other) => other.name === option.name.trim())
											)}
											onconfirm={confirmOption}
											oncancel={() => (newOption = null)}
											onremove={() => {}}
										/>
									</div>
								</div>
							{:else if shown}
								{@const option = shown}
								<div class="flex flex-wrap items-end gap-4 border-b p-4">
									{@render optionFields('option', option)}
									<span class="ml-auto self-center text-sm text-muted-foreground">
										{m.settings_option_used({ count: productsUsing(option).length })}
									</span>
									<IconButton
										label={m.delete()}
										tone="destructive"
										class="self-center"
										onclick={() => askOptionDeletion(option)}
									>
										<Trash2Icon />
									</IconButton>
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
										{:else}
											{#if newValue?.option !== option}
												<Table.Row>
													<Table.Cell colspan={5} class="py-6 text-center text-muted-foreground">
														{m.settings_no_value()}
													</Table.Cell>
												</Table.Row>
											{/if}
										{/each}
										{#if newValue?.option === option}
											{@render valueRow(option, newValue.value, 'option-value-new', true)}
										{/if}
									</Table.Body>
								</Table.Root>
								<div class="border-t p-2">
									<Button
										variant="ghost"
										size="sm"
										class="text-muted-foreground"
										disabled={newValue?.option === option}
										onclick={() => startValue(option)}
									>
										<PlusIcon />{m.option_value_add()}
									</Button>
								</div>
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

{#snippet optionFields(id: string, option: LibraryOption)}
	<Field.Field class="w-64">
		<Field.Label for={`${id}-name`} required>{m.option_name()}</Field.Label>
		<Input
			id={`${id}-name`}
			bind:value={
				() => option.name,
				(name) => (option === newOption ? (option.name = name) : renameOption(option, name))
			}
		/>
	</Field.Field>
	<Field.Field class="w-40">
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

<DeleteDialog
	bind:open={deleting}
	title={deletion?.title ?? ''}
	description={deletion?.description ?? ''}
	affected={deletion?.affected}
	action={remove}
/>
