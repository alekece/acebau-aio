<script lang="ts">
	import DownloadIcon from '@lucide/svelte/icons/download';
	import FileTextIcon from '@lucide/svelte/icons/file-text';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';
	import { toast } from 'svelte-sonner';

	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import CostRange from '#lib/components/CostRange.svelte';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import DetailSheet from '#lib/components/DetailSheet.svelte';
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import RowActions from '#lib/components/RowActions.svelte';
	import SwatchBadge from '#lib/components/SwatchBadge.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { isRowClick } from '#lib/row-click.js';
	import { getLocale } from '#lib/paraglide/runtime.js';

	import { products, type RecipeLine, type Variant } from '../example.js';

	type Editor = 'option' | 'variant' | 'version' | 'file';

	const euro = new Intl.NumberFormat(getLocale(), { style: 'currency', currency: 'EUR' });
	const percent = new Intl.NumberFormat(getLocale(), {
		style: 'percent',
		maximumFractionDigits: 1
	});
	const kilogram = new Intl.NumberFormat(getLocale(), { style: 'unit', unit: 'kilogram' });
	const number = new Intl.NumberFormat(getLocale());

	const product = $derived(products.find((item) => item.slug === page.params.slug) ?? products[0]);

	let chosen = $state<number | null>(null);
	let opened = $state<Variant | null>(null);
	let editor = $state<{ kind: Editor; editing: boolean } | null>(null);
	let deletion = $state<{ title: string; description: string; done: string } | null>(null);
	let deleting = $state(false);
	let recipe = $state<RecipeLine[]>([]);
	let fileKinds = $state(['Notice', 'Visuel', 'Étiquette']);
	let fileKind = $state('Notice');

	const versionNumber = $derived(chosen ?? product.current);
	const version = $derived(
		product.versions.find((item) => item.number === versionNumber) ?? product.versions[0]
	);

	const sections: { kind: RecipeLine['kind']; title: () => string }[] = [
		{ kind: 'piece', title: m.components_tab_pieces },
		{ kind: 'material', title: m.components_tab_materials },
		{ kind: 'packaging', title: m.recipe_packaging }
	];

	// Example choices for the recipe; the real screen lists the components.
	const catalogue = {
		pieces: [
			'ONDRA-SOCLE-M',
			'ONDRA-SOCLE-L',
			'ONDRA-ABAT-JOUR-M',
			'ONDRA-ABAT-JOUR-L',
			'ONDRA-COUVERCLE-M'
		],
		filaments: {
			'Francofil PLA Eco Lin': 'rgb(238 228 208)',
			'Francofil PLA Eco Café': 'rgb(111 78 55)',
			'Elegoo PLA Matte Blé': 'rgb(222 196 140)'
		} as Record<string, string>,
		materials: {
			'Douille E14': 'pièce',
			'Câble textile 2×0,75 mm²': 'm',
			'Interrupteur bipolaire': 'pièce',
			'Carton simple 30×20×20': 'pièce'
		} as Record<string, string>
	};

	function openVariant(variant: Variant) {
		opened = variant;
		recipe = variant.recipe.map((line) => ({ ...line }));
	}

	function addLine(kind: RecipeLine['kind']) {
		const cost = { lowest: 0, median: 0, highest: 0 };

		recipe.push(
			kind === 'piece'
				? { kind, reference: '', filament: '', swatch: '', quantity: 1, cost }
				: { kind, name: '', quantity: 1, unit: '', cost: 0 }
		);
	}

	function open(kind: Editor, editing = false) {
		editor = { kind, editing };
	}

	async function save(message: string) {
		const target = editor;

		await new Promise((resolve) => setTimeout(resolve, 800));
		toast.success(message);
		setTimeout(() => {
			if (editor === target) editor = null;
		}, 700);
	}

	function askDeletion(target: NonNullable<typeof deletion>) {
		deletion = target;
		deleting = true;
	}

	async function remove() {
		const target = deletion;

		await new Promise((resolve) => setTimeout(resolve, 800));
		if (target) toast.success(target.done);
	}
</script>

<svelte:head>
	<title>{product.name} · {m.app_name()}</title>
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
				<Breadcrumb.Page>{product.name}</Breadcrumb.Page>
			</Breadcrumb.Item>
		</Breadcrumb.List>
	</Breadcrumb.Root>
</header>

<main class="flex flex-col gap-8 p-6">
	<div class="flex flex-wrap items-start justify-between gap-4">
		<div class="flex flex-col gap-1">
			<div class="flex items-center gap-3">
				<h1 class="text-xl font-semibold tracking-tight">{product.name}</h1>
				<Select.Root
					type="single"
					value={String(versionNumber)}
					onValueChange={(value: string) => {
						chosen = Number(value);
						toast.success(m.piece_version_made_current({ version: `v${value}` }));
					}}
				>
					<Select.Trigger size="sm" class="w-20" aria-label={m.piece_version()}>
						v{versionNumber}
					</Select.Trigger>
					<Select.Content>
						{#each product.versions.toReversed() as item (item.number)}
							<Select.Item value={String(item.number)} label={`v${item.number}`} />
						{/each}
					</Select.Content>
				</Select.Root>
			</div>
			<p class="text-sm text-muted-foreground">{product.collection} · {product.category}</p>
		</div>
		<Button variant="outline" onclick={() => open('version')}>
			<PlusIcon />{m.piece_version_add()}
		</Button>
	</div>

	<section class="grid gap-3 sm:grid-cols-2">
		<div class="flex flex-col gap-1 rounded-lg border p-4">
			<span class="text-xs text-muted-foreground">{m.product_price()}</span>
			<span class="text-xl font-medium tabular-nums">{euro.format(product.price)}</span>
		</div>
		<div class="flex flex-col gap-1 rounded-lg border p-4">
			<span class="text-xs text-muted-foreground">
				{m.product_reseller_price_divided({ divider: number.format(product.divider) })}
			</span>
			<span class="text-xl font-medium tabular-nums">{euro.format(product.resellerPrice)}</span>
		</div>
	</section>

	{#if product.description}
		<section class="flex flex-col gap-1">
			<h2 class="text-sm font-medium">{m.description()}</h2>
			<p class="text-sm text-muted-foreground">{product.description}</p>
		</section>
	{/if}

	<section class="flex flex-col gap-3">
		<div class="flex items-center justify-between gap-4">
			<h2 class="text-sm font-medium">{m.product_files()}</h2>
			<Button variant="outline" size="sm" onclick={() => open('file')}>
				<PlusIcon />{m.product_file_add()}
			</Button>
		</div>
		{#if product.files.length}
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Body>
						{#each product.files as file (file.name)}
							<Table.Row>
								<Table.Cell class="w-8">
									<FileTextIcon class="size-4 text-muted-foreground" />
								</Table.Cell>
								<Table.Cell class="font-medium">{file.name}</Table.Cell>
								<Table.Cell>{file.kind}</Table.Cell>
								<Table.Cell class="text-muted-foreground">
									{m.piece_file_details({ size: file.size, date: file.added })}
								</Table.Cell>
								<Table.Cell class="w-36">
									<div class="flex justify-end gap-1">
										<Button variant="ghost" size="icon-sm" aria-label={m.download()}>
											<DownloadIcon />
										</Button>
										<RowActions
											onedit={() => open('file', true)}
											ondelete={() =>
												askDeletion({
													title: m.delete_title({ name: file.name }),
													description: m.product_file_delete_description(),
													done: m.product_file_deleted()
												})}
										/>
									</div>
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			</div>
		{:else}
			<p class="rounded-lg border border-dashed p-6 text-center text-sm text-muted-foreground">
				{m.product_no_file()}
			</p>
		{/if}
	</section>

	<section class="flex flex-col gap-3">
		<div class="flex items-center justify-between gap-4">
			<h2 class="text-sm font-medium">{m.product_options()}</h2>
			<Button variant="outline" size="sm" onclick={() => open('option')}>
				<PlusIcon />{m.option_add()}
			</Button>
		</div>
		{#if version.options.length}
			<div class="flex flex-col divide-y rounded-lg border">
				{#each version.options as option (option.name)}
					<div class="flex items-center gap-4 px-4 py-2">
						<span class="w-28 text-sm font-medium">{option.name}</span>
						<div class="flex flex-1 flex-wrap gap-1.5">
							{#each option.values as value (value)}
								<Badge variant="secondary">{value}</Badge>
							{/each}
						</div>
						<RowActions
							onedit={() => open('option', true)}
							ondelete={() =>
								askDeletion({
									title: m.delete_title({ name: option.name }),
									description: m.option_delete_description(),
									done: m.option_deleted()
								})}
						/>
					</div>
				{/each}
			</div>
		{:else}
			<p class="rounded-lg border border-dashed p-6 text-center text-sm text-muted-foreground">
				{m.product_no_option()}
			</p>
		{/if}
	</section>

	<section class="flex flex-col gap-3">
		<div class="flex items-center justify-between gap-4">
			<h2 class="text-sm font-medium">{m.product_variants()}</h2>
			<Button variant="outline" size="sm" onclick={() => open('variant')}>
				<PlusIcon />{m.variant_add()}
			</Button>
		</div>
		{#if version.variants.length}
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head>{m.variant_sku()}</Table.Head>
							<Table.Head>{m.product_options()}</Table.Head>
							<Table.Head class="text-right">{m.product_price()}</Table.Head>
							<Table.Head class="text-right">{m.variant_manufacturing()}</Table.Head>
							<Table.Head class="text-right">{m.recipe_packaging()}</Table.Head>
							<Table.Head class="text-right">{m.variant_margin_direct()}</Table.Head>
							<Table.Head class="text-right">{m.variant_margin_reseller()}</Table.Head>
							<Table.Head class="w-28"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each version.variants as variant (variant.sku)}
							<Table.Row
								class="cursor-pointer"
								onclick={(event: MouseEvent) => isRowClick(event) && openVariant(variant)}
							>
								<Table.Cell>
									<Button
										variant="link"
										class="h-auto p-0 font-medium text-foreground hover:no-underline"
										onclick={() => openVariant(variant)}
									>
										{variant.sku}
									</Button>
								</Table.Cell>
								<Table.Cell>
									<div class="flex flex-wrap gap-1.5">
										{#each Object.values(variant.options) as value (value)}
											<Badge variant="secondary">{value}</Badge>
										{/each}
									</div>
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{euro.format(variant.price ?? product.price)}
								</Table.Cell>
								<Table.Cell class="text-right"><CostRange {...variant.manufacturing} /></Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{euro.format(variant.packaging)}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{percent.format(variant.margins.direct)}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{percent.format(variant.margins.reseller)}
								</Table.Cell>
								<Table.Cell>
									<RowActions
										onedit={() => open('variant', true)}
										ondelete={() =>
											askDeletion({
												title: m.delete_title({ name: variant.sku }),
												description: m.variant_delete_description(),
												done: m.variant_deleted()
											})}
									/>
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			</div>
		{:else}
			<p class="rounded-lg border border-dashed p-6 text-center text-sm text-muted-foreground">
				{m.product_no_variant()}
			</p>
		{/if}
	</section>

	<p class="text-xs text-muted-foreground">{m.example_data()}</p>
</main>

<DetailSheet
	open={opened !== null}
	title={opened?.sku ?? ''}
	description={opened ? Object.values(opened.options).join(' · ') : undefined}
	onclose={() => (opened = null)}
>
	{#if opened}
		<section class="grid grid-cols-3 gap-3">
			<div class="flex flex-col gap-1 rounded-lg border p-3">
				<span class="text-xs text-muted-foreground">{m.variant_manufacturing()}</span>
				<CostRange {...opened.manufacturing} />
			</div>
			<div class="flex flex-col gap-1 rounded-lg border p-3">
				<span class="text-xs text-muted-foreground">{m.variant_margin_direct()}</span>
				<span class="font-medium tabular-nums">{percent.format(opened.margins.direct)}</span>
			</div>
			<div class="flex flex-col gap-1 rounded-lg border p-3">
				<span class="text-xs text-muted-foreground">{m.variant_margin_reseller()}</span>
				<span class="font-medium tabular-nums">{percent.format(opened.margins.reseller)}</span>
			</div>
		</section>

		<section class="flex flex-wrap gap-x-8 gap-y-2 text-sm">
			<span>
				<span class="text-muted-foreground">{m.variant_weight()} :</span>
				{kilogram.format(opened.weight)}
			</span>
			<span>
				<span class="text-muted-foreground">{m.variant_dimensions()} :</span>
				{opened.size}
			</span>
			<span>
				<span class="text-muted-foreground">{m.variant_labour()} :</span>
				{m.duration_minutes({ minutes: opened.labourMinutes })}
			</span>
		</section>

		{#each sections as section (section.kind)}
			{@const lines = recipe.filter((line) => line.kind === section.kind)}
			<section class="flex flex-col gap-3">
				<div class="flex items-center justify-between gap-4">
					<h2 class="text-sm font-medium">{section.title()}</h2>
					<Button variant="outline" size="sm" onclick={() => addLine(section.kind)}>
						<PlusIcon />{m.recipe_add()}
					</Button>
				</div>
				{#if lines.length}
					<!-- Each line is edited in place; the API saves it and returns its cost. -->
					<div class="rounded-lg border">
						<Table.Root>
							<Table.Body>
								{#each lines as line, index (index)}
									<Table.Row>
										{#if line.kind === 'piece'}
											<Table.Cell>
												<Select.Root type="single" bind:value={line.reference}>
													<Select.Trigger size="sm" class="w-full" aria-label={m.piece_reference()}>
														{line.reference || m.recipe_choose()}
													</Select.Trigger>
													<Select.Content>
														{#each catalogue.pieces as reference (reference)}
															<Select.Item value={reference} label={reference} />
														{/each}
													</Select.Content>
												</Select.Root>
											</Table.Cell>
											<Table.Cell>
												<Select.Root
													type="single"
													value={line.filament}
													onValueChange={(name: string) => {
														line.filament = name;
														line.swatch = catalogue.filaments[name];
													}}
												>
													<Select.Trigger size="sm" class="w-full" aria-label={m.piece_filament()}>
														{#if line.filament}
															<SwatchBadge color={line.swatch} label={line.filament} />
														{:else}
															{m.recipe_choose()}
														{/if}
													</Select.Trigger>
													<Select.Content>
														{#each Object.entries(catalogue.filaments) as [name, swatch] (name)}
															<Select.Item value={name} label={name}>
																<SwatchBadge color={swatch} label={name} />
															</Select.Item>
														{/each}
													</Select.Content>
												</Select.Root>
											</Table.Cell>
										{:else}
											<Table.Cell colspan={2}>
												<Select.Root
													type="single"
													value={line.name}
													onValueChange={(name: string) => {
														line.name = name;
														line.unit = catalogue.materials[name];
													}}
												>
													<Select.Trigger size="sm" class="w-full" aria-label={m.material_name()}>
														{line.name || m.recipe_choose()}
													</Select.Trigger>
													<Select.Content>
														{#each Object.keys(catalogue.materials) as name (name)}
															<Select.Item value={name} label={name} />
														{/each}
													</Select.Content>
												</Select.Root>
											</Table.Cell>
										{/if}
										<Table.Cell class="w-32">
											<QuantityInput
												id={`line-${section.kind}-${index}`}
												value={String(line.quantity)}
												units={[{ label: line.kind === 'piece' ? '×' : line.unit, factor: 1 }]}
											/>
										</Table.Cell>
										<Table.Cell class="w-28 text-right">
											{#if line.kind === 'piece'}
												<CostRange {...line.cost} />
											{:else}
												<span class="tabular-nums">{euro.format(line.cost)}</span>
											{/if}
										</Table.Cell>
										<Table.Cell class="w-12">
											<Button
												variant="ghost"
												size="icon-sm"
												class="hover:text-destructive"
												aria-label={m.recipe_remove()}
												onclick={() => recipe.splice(recipe.indexOf(line), 1)}
											>
												<Trash2Icon />
											</Button>
										</Table.Cell>
									</Table.Row>
								{/each}
							</Table.Body>
						</Table.Root>
					</div>
				{:else}
					<p class="rounded-lg border border-dashed p-4 text-center text-sm text-muted-foreground">
						{m.recipe_none()}
					</p>
				{/if}
			</section>
		{/each}
	{/if}
</DetailSheet>

{#snippet footer(message: string)}
	<Dialog.Footer>
		<Dialog.Close>
			{#snippet child({ props })}
				<Button variant="outline" {...props}>{m.cancel()}</Button>
			{/snippet}
		</Dialog.Close>
		<ActionButton action={() => save(message)}>{m.save()}</ActionButton>
	</Dialog.Footer>
{/snippet}

<Dialog.Root open={editor?.kind === 'option'} onOpenChange={(isOpen) => !isOpen && (editor = null)}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{editor?.editing ? m.option_edit() : m.option_add()}</Dialog.Title>
			<Dialog.Description>{m.option_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<Field.Field>
				<Field.Label for="option-name" required>{m.option_name()}</Field.Label>
				<Input id="option-name" required value="Couleur" />
			</Field.Field>
			<Field.Field>
				<HintedLabel
					for="option-values"
					required
					label={m.option_values()}
					hint={m.option_values_hint()}
				/>
				<Input id="option-values" required value="Café, Blé, Lin" />
			</Field.Field>
		</Field.Group>
		{@render footer(m.option_saved())}
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root
	open={editor?.kind === 'variant'}
	onOpenChange={(isOpen) => !isOpen && (editor = null)}
>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{editor?.editing ? m.variant_edit() : m.variant_add()}</Dialog.Title>
			<Dialog.Description>{m.variant_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			{#each version.options as option (option.name)}
				<Field.Field>
					<Field.Label for={`variant-${option.name}`} required>{option.name}</Field.Label>
					<Select.Root type="single" value={option.values[0]}>
						<Select.Trigger id={`variant-${option.name}`} aria-required="true" class="w-full">
							{option.values[0]}
						</Select.Trigger>
						<Select.Content>
							{#each option.values as value (value)}
								<Select.Item {value} label={value} />
							{/each}
						</Select.Content>
					</Select.Root>
				</Field.Field>
			{/each}
			<Field.Field>
				<Field.Label for="variant-sku" required>{m.variant_sku()}</Field.Label>
				<Input id="variant-sku" required value="ONDRA-LAMPE-L-BLE" />
			</Field.Field>
			<Field.Field>
				<HintedLabel for="variant-price" label={m.product_price()} hint={m.variant_price_hint()} />
				<QuantityInput id="variant-price" units={[{ label: m.unit_excluding_vat(), factor: 1 }]} />
			</Field.Field>
			<div class="grid grid-cols-2 gap-4">
				<Field.Field>
					<Field.Label for="variant-weight" required>{m.variant_weight()}</Field.Label>
					<QuantityInput
						id="variant-weight"
						required
						value="1100"
						units={[
							{ label: 'kg', factor: 1000 },
							{ label: 'g', factor: 1 }
						]}
					/>
				</Field.Field>
				<Field.Field>
					<Field.Label for="variant-labour" required>{m.variant_labour()}</Field.Label>
					<QuantityInput
						id="variant-labour"
						required
						value="35"
						units={[
							{ label: m.unit_minute(), factor: 1 },
							{ label: m.unit_hour(), factor: 60 }
						]}
					/>
				</Field.Field>
			</div>
			<Field.Field>
				<Field.Label for="variant-length" required>{m.variant_dimensions()}</Field.Label>
				<div class="grid grid-cols-3 gap-2">
					<QuantityInput
						id="variant-length"
						required
						value="240"
						units={[{ label: 'cm', factor: 10 }]}
					/>
					<QuantityInput
						id="variant-width"
						required
						value="240"
						units={[{ label: 'cm', factor: 10 }]}
					/>
					<QuantityInput
						id="variant-height"
						required
						value="420"
						units={[{ label: 'cm', factor: 10 }]}
					/>
				</div>
				<Field.Description>{m.variant_dimensions_hint()}</Field.Description>
			</Field.Field>
			{#if !editor?.editing}
				<Field.Field>
					<HintedLabel for="variant-copy" label={m.variant_copy()} hint={m.variant_copy_hint()} />
					<Select.Root type="single">
						<Select.Trigger id="variant-copy" class="w-full">
							{m.variant_copy_none()}
						</Select.Trigger>
						<Select.Content>
							{#each version.variants as variant (variant.sku)}
								<Select.Item value={variant.sku} label={variant.sku} />
							{/each}
						</Select.Content>
					</Select.Root>
				</Field.Field>
			{/if}
		</Field.Group>
		{@render footer(m.variant_saved())}
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root open={editor?.kind === 'file'} onOpenChange={(isOpen) => !isOpen && (editor = null)}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{editor?.editing ? m.product_file_edit() : m.product_file_add()}</Dialog.Title>
			<Dialog.Description>{m.product_file_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<Field.Field>
				<Field.Label for="file-input" required={!editor?.editing}>{m.product_file()}</Field.Label>
				<Input id="file-input" type="file" required={!editor?.editing} />
			</Field.Field>
			<Field.Field>
				<Field.Label for="file-kind" required>{m.product_file_kind()}</Field.Label>
				<CreatableCombobox
					required
					id="file-kind"
					bind:value={fileKind}
					options={fileKinds}
					placeholder={m.product_file_kind_choose()}
					oncreate={(name: string) => fileKinds.push(name)}
				/>
			</Field.Field>
		</Field.Group>
		{@render footer(m.product_file_saved())}
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root
	open={editor?.kind === 'version'}
	onOpenChange={(isOpen) => !isOpen && (editor = null)}
>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{m.piece_version_add()}</Dialog.Title>
			<Dialog.Description>{m.product_version_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<Field.Field orientation="horizontal">
				<Checkbox id="version-copy" checked />
				<Field.Label for="version-copy">{m.product_version_copy()}</Field.Label>
			</Field.Field>
		</Field.Group>
		{@render footer(m.piece_version_saved())}
	</Dialog.Content>
</Dialog.Root>

<DeleteDialog
	bind:open={deleting}
	title={deletion?.title ?? ''}
	description={deletion?.description ?? ''}
	action={remove}
/>
