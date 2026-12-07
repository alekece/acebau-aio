<script lang="ts">
	import DownloadIcon from '@lucide/svelte/icons/download';
	import FileTextIcon from '@lucide/svelte/icons/file-text';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import { toast } from 'svelte-sonner';

	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import CostRange from '#lib/components/CostRange.svelte';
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
	import { getLocale } from '#lib/paraglide/runtime.js';

	import { products, type RecipeLine, type Variant } from '../example.js';

	type Editor = 'option' | 'variant' | 'line' | 'version';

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
	let lineKind = $state<RecipeLine['kind']>('piece');

	const versionNumber = $derived(chosen ?? product.current);
	const version = $derived(
		product.versions.find((item) => item.number === versionNumber) ?? product.versions[0]
	);

	const sections: { kind: RecipeLine['kind']; title: () => string }[] = [
		{ kind: 'piece', title: m.components_tab_pieces },
		{ kind: 'material', title: m.components_tab_materials },
		{ kind: 'packaging', title: m.recipe_packaging }
	];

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
			<h1 class="text-xl font-semibold tracking-tight">{product.name}</h1>
			<p class="text-sm text-muted-foreground">{product.collection} · {product.category}</p>
		</div>
		<div class="flex items-center gap-2">
			<Select.Root
				type="single"
				value={String(versionNumber)}
				onValueChange={(value: string) => {
					chosen = Number(value);
					product.current = Number(value);
					toast.success(m.piece_version_made_current({ version: `v${value}` }));
				}}
			>
				<Select.Trigger class="w-24">v{versionNumber}</Select.Trigger>
				<Select.Content>
					{#each product.versions.toReversed() as item (item.number)}
						<Select.Item value={String(item.number)} label={`v${item.number}`} />
					{/each}
				</Select.Content>
			</Select.Root>
			<Button variant="outline" onclick={() => open('version')}>
				<PlusIcon />{m.piece_version_add()}
			</Button>
		</div>
	</div>

	<section class="grid gap-3 sm:grid-cols-3">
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
		<div class="flex flex-col gap-1 rounded-lg border p-4">
			<span class="text-xs text-muted-foreground">{m.product_manual()}</span>
			{#if product.manual}
				<div class="flex items-center gap-2">
					<FileTextIcon class="size-4 text-muted-foreground" />
					<span class="min-w-0 flex-1 truncate text-sm font-medium">{product.manual.file}</span>
					<Button variant="ghost" size="icon-sm" aria-label={m.download()}>
						<DownloadIcon />
					</Button>
				</div>
			{:else}
				<span class="text-sm text-muted-foreground">—</span>
			{/if}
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
							<Table.Row class="cursor-pointer" onclick={() => (opened = variant)}>
								<Table.Cell>
									<Button
										variant="link"
										class="h-auto p-0 font-medium text-foreground hover:no-underline"
										onclick={() => (opened = variant)}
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
								<Table.Cell onclick={(event: MouseEvent) => event.stopPropagation()}>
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
			{@const lines = opened.recipe.filter((line) => line.kind === section.kind)}
			<section class="flex flex-col gap-3">
				<div class="flex items-center justify-between gap-4">
					<h2 class="text-sm font-medium">{section.title()}</h2>
					<Button
						variant="outline"
						size="sm"
						onclick={() => {
							lineKind = section.kind;
							open('line');
						}}
					>
						<PlusIcon />{m.recipe_add()}
					</Button>
				</div>
				{#if lines.length}
					<div class="rounded-lg border">
						<Table.Root>
							<Table.Body>
								{#each lines as line, index (index)}
									<Table.Row>
										{#if line.kind === 'piece'}
											<Table.Cell class="font-medium">{line.reference}</Table.Cell>
											<Table.Cell>
												<SwatchBadge color={line.swatch} label={line.filament} />
											</Table.Cell>
											<Table.Cell class="text-right tabular-nums">× {line.quantity}</Table.Cell>
											<Table.Cell class="text-right"><CostRange {...line.cost} /></Table.Cell>
										{:else}
											<Table.Cell class="font-medium" colspan={2}>{line.name}</Table.Cell>
											<Table.Cell class="text-right tabular-nums">
												{number.format(line.quantity)}
												{line.unit}
											</Table.Cell>
											<Table.Cell class="text-right tabular-nums">
												{euro.format(line.cost)}
											</Table.Cell>
										{/if}
										<Table.Cell class="w-24">
											<RowActions
												onedit={() => {
													lineKind = line.kind;
													open('line', true);
												}}
												ondelete={() =>
													askDeletion({
														title: m.recipe_delete_title(),
														description: m.recipe_delete_description(),
														done: m.recipe_deleted()
													})}
											/>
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

<Dialog.Root open={editor?.kind === 'line'} onOpenChange={(isOpen) => !isOpen && (editor = null)}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{editor?.editing ? m.recipe_edit() : m.recipe_add()}</Dialog.Title>
			<Dialog.Description>{m.recipe_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			{#if lineKind === 'piece'}
				<Field.Field>
					<Field.Label for="line-piece" required>{m.piece_reference()}</Field.Label>
					<Select.Root type="single" value="ONDRA-SOCLE-L">
						<Select.Trigger id="line-piece" aria-required="true" class="w-full">
							ONDRA-SOCLE-L
						</Select.Trigger>
						<Select.Content>
							{#each ['ONDRA-SOCLE-M', 'ONDRA-SOCLE-L', 'ONDRA-ABAT-JOUR-M', 'ONDRA-ABAT-JOUR-L'] as reference (reference)}
								<Select.Item value={reference} label={reference} />
							{/each}
						</Select.Content>
					</Select.Root>
				</Field.Field>
				<Field.Field>
					<Field.Label for="line-filament" required>{m.piece_filament()}</Field.Label>
					<Select.Root type="single" value="Francofil PLA Eco Lin">
						<Select.Trigger id="line-filament" aria-required="true" class="w-full">
							Francofil PLA Eco Lin
						</Select.Trigger>
						<Select.Content>
							{#each ['Elegoo PLA Matte Café', 'Elegoo PLA Matte Blé', 'Francofil PLA Eco Lin'] as filament (filament)}
								<Select.Item value={filament} label={filament} />
							{/each}
						</Select.Content>
					</Select.Root>
				</Field.Field>
			{:else}
				<Field.Field>
					<Field.Label for="line-material" required>{m.material_name()}</Field.Label>
					<Select.Root type="single" value="Douille E14">
						<Select.Trigger id="line-material" aria-required="true" class="w-full">
							Douille E14
						</Select.Trigger>
						<Select.Content>
							{#each ['Douille E14', 'Câble textile 2×0,75 mm²', 'Carton simple 30×20×20'] as material (material)}
								<Select.Item value={material} label={material} />
							{/each}
						</Select.Content>
					</Select.Root>
				</Field.Field>
			{/if}
			<Field.Field>
				<Field.Label for="line-quantity" required>{m.recipe_quantity()}</Field.Label>
				<QuantityInput
					id="line-quantity"
					required
					value="1"
					units={[{ label: m.unit_piece(), factor: 1 }]}
				/>
			</Field.Field>
		</Field.Group>
		{@render footer(m.recipe_saved())}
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
