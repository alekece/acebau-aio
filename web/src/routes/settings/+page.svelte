<script lang="ts">
	import PlusIcon from '@lucide/svelte/icons/plus';

	import { Autosave } from '#lib/autosave.svelte.js';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import ExpandButton from '#lib/components/ExpandButton.svelte';
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import RowEditActions from '#lib/components/RowEditActions.svelte';
	import SaveStatus from '#lib/components/SaveStatus.svelte';
	import Section from '#lib/components/Section.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { editableRow, requiredCell } from '#lib/editable-row.js';
	import { m } from '#lib/paraglide/messages.js';

	import { categories, materials } from '../components/example.svelte.js';
	import {
		collections,
		currentVersion,
		fileKinds,
		optionLibrary,
		productCategories,
		products,
		skuOf,
		suggestedCode,
		suggestedValueCode,
		uniqueCode,
		type Coded,
		type LibraryOption
	} from '../products/example.svelte.js';
	import { settings, skuParts, type ShownCost } from './example.svelte.js';

	type Tab = 'products' | 'costs' | 'lists' | 'display';
	type Use = { get: () => string; set: (value: string) => void };

	// Each change is sent as soon as it is made; the example stands in for the API.
	const autosave = new Autosave(() => new Promise((resolve) => setTimeout(resolve, 500)));

	const partLabels: Record<(typeof skuParts)[number], () => string> = {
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

	let tab = $state<Tab>('products');
	let patternField = $state<HTMLInputElement | null>(null);
	// A new entry of a coded list or of an option's values stays apart until confirmed.
	let newEntry = $state<{ list: Coded[]; entry: Coded } | null>(null);
	let newOption = $state<LibraryOption | null>(null);
	let newListItem = $state<{ list: string[]; name: string } | null>(null);
	// Options whose values show under them.
	const opened = $state<LibraryOption[]>([]);
	let deletion = $state<{ title: string; description: string; remove: () => void }>();
	let deleting = $state(false);

	// A variant of the example, to show what the pattern makes.
	const sample = $derived.by(() => {
		const product = products[0];
		const version = currentVersion(product);
		const variant = version.variants[0];

		return variant ? skuOf(product, version, variant.options) : '';
	});
	// Without the options, two variants of a product would get the same SKU.
	const missesOptions = $derived(!settings.skuPattern.includes('{options}'));

	function save() {
		void autosave.save();
	}

	/** Puts a part of the pattern where the cursor stands, or at its end. */
	function insertPart(part: string) {
		const at = patternField?.selectionStart ?? settings.skuPattern.length;

		settings.skuPattern = `${settings.skuPattern.slice(0, at)}{${part}}${settings.skuPattern.slice(at)}`;
		save();
		patternField?.focus();
	}

	function clash(list: Coded[], entry: Coded) {
		return list.some((other) => other !== entry && other.code === entry.code);
	}

	function confirmEntry() {
		if (!newEntry) return;

		newEntry.list.push(newEntry.entry);
		newEntry = null;
		save();
	}

	function confirmOption() {
		if (!newOption) return;

		optionLibrary.push(newOption);
		opened.push(optionLibrary[optionLibrary.length - 1]);
		newOption = null;
		save();
	}

	function confirmListItem() {
		if (!newListItem) return;

		newListItem.list.push(newListItem.name.trim());
		newListItem = null;
		save();
	}

	function toggle(option: LibraryOption) {
		const at = opened.indexOf(option);

		if (at < 0) opened.push(option);
		else opened.splice(at, 1);
	}

	function productsUsing(field: 'collection' | 'category', name: string) {
		return products.filter((product) => product[field] === name).length;
	}

	function productsUsingOption(option: LibraryOption) {
		return products.filter((product) =>
			product.versions.some((version) =>
				version.options.some((item) => item.source === option.name)
			)
		).length;
	}

	/** Renames an entry of a list, and the same name wherever it is used. */
	function rename(list: string[], index: number, name: string, uses: Use[]) {
		const old = list[index];

		for (const use of uses) if (use.get() === old) use.set(name);
		list[index] = name;
	}

	function materialUses(): Use[] {
		return materials.map((material) => ({
			get: () => material.category,
			set: (value) => (material.category = value)
		}));
	}

	function fileUses(): Use[] {
		return products.flatMap((product) =>
			product.versions.flatMap((version) =>
				version.files.map((file) => ({ get: () => file.kind, set: (value) => (file.kind = value) }))
			)
		);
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

<main class="mx-auto flex w-full max-w-6xl flex-col gap-4 p-6">
	{#if autosave.status === 'failed'}
		<p class="text-sm text-destructive">{m.autosave_failed_hint()}</p>
	{/if}

	<Tabs.Root bind:value={tab}>
		<Tabs.List>
			<Tabs.Trigger value="products">{m.settings_tab_products()}</Tabs.Trigger>
			<Tabs.Trigger value="costs">{m.settings_tab_costs()}</Tabs.Trigger>
			<Tabs.Trigger value="lists">{m.settings_tab_lists()}</Tabs.Trigger>
			<Tabs.Trigger value="display">{m.settings_tab_display()}</Tabs.Trigger>
		</Tabs.List>

		<!-- A field saves when it is left or, for a choice, when it is picked; rows of a table save the same way. -->
		<form
			class="mt-4"
			onchange={(event) =>
				(event.target as Element).closest('[data-pending]') ? undefined : save()}
			onsubmit={(event) => event.preventDefault()}
		>
			<Tabs.Content value="products" class="flex flex-col gap-8">
				<Section title={m.settings_sku_pattern()} padded>
					<Field.Field>
						<div class="flex flex-wrap items-center gap-2">
							<Input
								id="sku-pattern"
								class="max-w-md font-mono"
								aria-label={m.settings_sku_pattern()}
								aria-invalid={missesOptions || undefined}
								bind:ref={patternField}
								bind:value={settings.skuPattern}
							/>
							{#each skuParts as part (part)}
								<Button variant="outline" size="sm" onclick={() => insertPart(part)}>
									<PlusIcon />{partLabels[part]()}
								</Button>
							{/each}
						</div>
						{#if missesOptions}
							<Field.Error>{m.settings_sku_pattern_options()}</Field.Error>
						{:else}
							<Field.Description>
								{m.settings_sku_example()}
								<span class="font-mono text-foreground">{sample}</span>. {m.settings_sku_kept()}
							</Field.Description>
						{/if}
					</Field.Field>
				</Section>

				{@render codedTable(
					m.settings_collections(),
					collections,
					(name: string) => productsUsing('collection', name),
					m.settings_collection_add()
				)}
				{@render codedTable(
					m.settings_categories(),
					productCategories,
					(name: string) => productsUsing('category', name),
					m.settings_category_add()
				)}

				<Section title={m.settings_options()}>
					{#snippet actions()}
						<Button
							variant="outline"
							disabled={Boolean(newOption)}
							onclick={() => (newOption = { name: '', values: [] })}
						>
							<PlusIcon />{m.option_add()}
						</Button>
					{/snippet}
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<Table.Head class="w-12">
									<span class="sr-only">{m.option_values()}</span>
								</Table.Head>
								<Table.Head class="w-56 min-w-56">{m.option_name()}</Table.Head>
								<Table.Head>{m.option_values()}</Table.Head>
								<Table.Head class="w-40 min-w-40">{m.settings_code()}</Table.Head>
								<Table.Head class="w-32 text-right">{m.settings_used_by()}</Table.Head>
								<Table.Head class="w-28 min-w-28">
									<span class="sr-only">{m.row_actions()}</span>
								</Table.Head>
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each optionLibrary as option, row (option)}
								{@const used = productsUsingOption(option)}
								{@const open = opened.includes(option)}
								<Table.Row class={editableRow}>
									<Table.Cell>
										<ExpandButton
											label={m.option_show_values({ name: option.name })}
											bind:open={() => open, () => toggle(option)}
										/>
									</Table.Cell>
									<Table.Cell>
										<Input
											id={`option-${row}-name`}
											aria-label={m.option_name()}
											bind:value={option.name}
										/>
									</Table.Cell>
									<Table.Cell class="text-muted-foreground">
										{option.values.map((value) => value.name).join(' · ')}
									</Table.Cell>
									<Table.Cell></Table.Cell>
									<Table.Cell class="text-right tabular-nums">{used}</Table.Cell>
									<Table.Cell>
										{#if !used}
											<RowEditActions
												pending={false}
												onremove={() =>
													askDeletion({
														title: m.delete_title({ name: option.name }),
														description: m.settings_option_delete_description(),
														remove: () => optionLibrary.splice(optionLibrary.indexOf(option), 1)
													})}
											/>
										{/if}
									</Table.Cell>
								</Table.Row>
								{#if open}
									{#each option.values as value, at (value)}
										{@render valueRow(option, value, `option-${row}-value-${at}`, false)}
									{/each}
									{#if newEntry?.list === option.values}
										{@render valueRow(option, newEntry.entry, `option-${row}-value-new`, true)}
									{/if}
									<Table.Row class="hover:bg-transparent">
										<Table.Cell></Table.Cell>
										<Table.Cell colspan={5}>
											<Button
												variant="ghost"
												size="sm"
												class="text-muted-foreground"
												disabled={newEntry?.list === option.values}
												onclick={() =>
													(newEntry = { list: option.values, entry: { name: '', code: '' } })}
											>
												<PlusIcon />{m.option_value_add()}
											</Button>
										</Table.Cell>
									</Table.Row>
								{/if}
							{/each}
							{#if newOption}
								<Table.Row class={editableRow} data-pending>
									<Table.Cell></Table.Cell>
									<Table.Cell class={requiredCell(true)}>
										<Input
											id="option-new-name"
											aria-label={m.option_name()}
											bind:value={newOption.name}
										/>
									</Table.Cell>
									<Table.Cell colspan={3}></Table.Cell>
									<Table.Cell>
										<RowEditActions
											pending
											ready={Boolean(newOption.name.trim())}
											onconfirm={confirmOption}
											oncancel={() => (newOption = null)}
											onremove={() => {}}
										/>
									</Table.Cell>
								</Table.Row>
							{/if}
						</Table.Body>
					</Table.Root>
				</Section>
			</Tabs.Content>

			<Tabs.Content value="costs" class="flex flex-col gap-8">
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

			<Tabs.Content value="lists" class="flex flex-col gap-8">
				{@render plainList(
					m.settings_material_categories(),
					categories,
					(name: string) => materials.filter((material) => material.category === name).length,
					materialUses,
					m.settings_material_category_add()
				)}
				{@render plainList(
					m.settings_file_kinds(),
					fileKinds,
					(name: string) => fileUses().filter((use) => use.get() === name).length,
					fileUses,
					m.settings_file_kind_add()
				)}
			</Tabs.Content>

			<Tabs.Content value="display" class="flex flex-col gap-8">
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

<!-- A list whose entries each carry a SKU code; an entry in use cannot be removed. -->
{#snippet codedTable(title: string, list: Coded[], usedBy: (name: string) => number, add: string)}
	<Section {title}>
		{#snippet actions()}
			<Button
				variant="outline"
				disabled={newEntry?.list === list}
				onclick={() => (newEntry = { list, entry: { name: '', code: '' } })}
			>
				<PlusIcon />{add}
			</Button>
		{/snippet}
		<Table.Root>
			<Table.Header>
				<Table.Row>
					<Table.Head>{m.option_name()}</Table.Head>
					<Table.Head class="w-40 min-w-40">{m.settings_code()}</Table.Head>
					<Table.Head class="w-32 text-right">{m.settings_used_by()}</Table.Head>
					<Table.Head class="w-28 min-w-28">
						<span class="sr-only">{m.row_actions()}</span>
					</Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each list as entry, row (entry)}
					{@render codedRow(list, entry, `${title}-${row}`, false, usedBy(entry.name))}
				{/each}
				{#if newEntry?.list === list}
					{@render codedRow(list, newEntry.entry, `${title}-new`, true, 0)}
				{/if}
			</Table.Body>
		</Table.Root>
	</Section>
{/snippet}

{#snippet codedRow(list: Coded[], entry: Coded, id: string, pending: boolean, used: number)}
	<Table.Row class={editableRow} data-pending={pending || undefined}>
		<Table.Cell class={requiredCell(pending)}>
			<Input
				id={`${id}-name`}
				aria-label={m.option_name()}
				bind:value={entry.name}
				onchange={() => (entry.code ||= uniqueCode(list, suggestedCode(entry.name)))}
			/>
		</Table.Cell>
		<Table.Cell class={requiredCell(pending)}>
			{@render codeField(`${id}-code`, entry, clash(list, entry))}
		</Table.Cell>
		<Table.Cell class="text-right tabular-nums">{pending ? '' : used}</Table.Cell>
		<Table.Cell>
			{#if pending || !used}
				<RowEditActions
					{pending}
					ready={Boolean(entry.name.trim() && entry.code.trim() && !clash(list, entry))}
					onconfirm={confirmEntry}
					oncancel={() => (newEntry = null)}
					onremove={() =>
						askDeletion({
							title: m.delete_title({ name: entry.name }),
							description: m.settings_entry_delete_description(),
							remove: () => list.splice(list.indexOf(entry), 1)
						})}
				/>
			{/if}
		</Table.Cell>
	</Table.Row>
{/snippet}

{#snippet valueRow(option: LibraryOption, value: Coded, id: string, pending: boolean)}
	<Table.Row class={editableRow} data-pending={pending || undefined}>
		<Table.Cell></Table.Cell>
		<Table.Cell class={requiredCell(pending)}>
			<Input
				id={`${id}-name`}
				aria-label={m.option_value()}
				placeholder={m.option_value()}
				bind:value={value.name}
				onchange={() => (value.code ||= uniqueCode(option.values, suggestedValueCode(value.name)))}
			/>
		</Table.Cell>
		<Table.Cell></Table.Cell>
		<Table.Cell class={requiredCell(pending)}>
			{@render codeField(`${id}-code`, value, clash(option.values, value))}
		</Table.Cell>
		<Table.Cell></Table.Cell>
		<Table.Cell>
			<RowEditActions
				{pending}
				ready={Boolean(value.name.trim() && value.code.trim() && !clash(option.values, value))}
				onconfirm={confirmEntry}
				oncancel={() => (newEntry = null)}
				onremove={() =>
					askDeletion({
						title: m.delete_title({ name: value.name }),
						description: m.settings_value_delete_description(),
						remove: () => option.values.splice(option.values.indexOf(value), 1)
					})}
			/>
		</Table.Cell>
	</Table.Row>
{/snippet}

<!-- A SKU code is written in capitals; no two entries of a list share one. -->
{#snippet codeField(id: string, entry: Coded, taken: boolean)}
	<div class="flex flex-col gap-1">
		<Input
			{id}
			class="w-32 font-mono"
			aria-label={m.settings_code()}
			aria-invalid={taken || undefined}
			bind:value={() => entry.code, (code) => (entry.code = code.toUpperCase())}
		/>
		{#if taken}<p class="text-xs text-destructive">{m.settings_code_taken()}</p>{/if}
	</div>
{/snippet}

<!-- A list grown from fields: renaming an entry renames it where it is used; an entry in use cannot be removed. -->
{#snippet plainList(
	title: string,
	list: string[],
	usedBy: (name: string) => number,
	uses: () => Use[],
	add: string
)}
	<Section {title}>
		{#snippet actions()}
			<Button
				variant="outline"
				disabled={newListItem?.list === list}
				onclick={() => (newListItem = { list, name: '' })}
			>
				<PlusIcon />{add}
			</Button>
		{/snippet}
		<Table.Root>
			<Table.Header>
				<Table.Row>
					<Table.Head>{m.option_name()}</Table.Head>
					<Table.Head class="w-32 text-right">{m.settings_used_by()}</Table.Head>
					<Table.Head class="w-28 min-w-28">
						<span class="sr-only">{m.row_actions()}</span>
					</Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each list as name, row (row)}
					{@const used = usedBy(name)}
					<Table.Row class={editableRow}>
						<Table.Cell>
							<Input
								id={`${title}-${row}`}
								aria-label={m.option_name()}
								bind:value={() => list[row], (value) => rename(list, row, value, uses())}
							/>
						</Table.Cell>
						<Table.Cell class="text-right tabular-nums">{used}</Table.Cell>
						<Table.Cell>
							{#if !used}
								<RowEditActions
									pending={false}
									onremove={() =>
										askDeletion({
											title: m.delete_title({ name }),
											description: m.settings_entry_delete_description(),
											remove: () => list.splice(list.indexOf(name), 1)
										})}
								/>
							{/if}
						</Table.Cell>
					</Table.Row>
				{/each}
				{#if newListItem?.list === list}
					<Table.Row class={editableRow} data-pending>
						<Table.Cell class={requiredCell(true)}>
							<Input
								id={`${title}-new`}
								aria-label={m.option_name()}
								bind:value={newListItem.name}
							/>
						</Table.Cell>
						<Table.Cell></Table.Cell>
						<Table.Cell>
							<RowEditActions
								pending
								ready={Boolean(newListItem.name.trim() && !list.includes(newListItem.name.trim()))}
								onconfirm={confirmListItem}
								oncancel={() => (newListItem = null)}
								onremove={() => {}}
							/>
						</Table.Cell>
					</Table.Row>
				{/if}
			</Table.Body>
		</Table.Root>
	</Section>
{/snippet}

<DeleteDialog
	bind:open={deleting}
	title={deletion?.title ?? ''}
	description={deletion?.description ?? ''}
	action={remove}
/>
