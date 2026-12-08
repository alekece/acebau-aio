<script lang="ts">
	import PlusIcon from '@lucide/svelte/icons/plus';
	import InfoIcon from '@lucide/svelte/icons/info';
	import RefreshCwIcon from '@lucide/svelte/icons/refresh-cw';
	import { untrack } from 'svelte';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { Autosave } from '#lib/autosave.svelte.js';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import Figure from '#lib/components/Figure.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import RowEditActions from '#lib/components/RowEditActions.svelte';
	import SaveStatus from '#lib/components/SaveStatus.svelte';
	import SwatchDot from '#lib/components/SwatchDot.svelte';
	import Thumbnail from '#lib/components/Thumbnail.svelte';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import * as Tooltip from '#lib/components/ui/tooltip/index.js';
	import { SHOWN_COST } from '#lib/cost.js';
	import { editableRow, requiredCell } from '#lib/editable-row.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';

	import {
		filamentName,
		filaments,
		materials,
		pieces,
		units
	} from '../../../components/example.svelte.js';
	import {
		costBreakdown,
		currentVersion,
		estimatedCost,
		productName,
		products,
		resellerPrice,
		skuOf,
		type RecipeLine
	} from '../../example.svelte.js';
	import VariantFields from '../../VariantFields.svelte';

	type Kind = RecipeLine['kind'];

	const euro = new Intl.NumberFormat(getLocale(), { style: 'currency', currency: 'EUR' });
	const percent = new Intl.NumberFormat(getLocale(), {
		style: 'percent',
		maximumFractionDigits: 1
	});

	const sections: { kind: Kind; title: () => string }[] = [
		{ kind: 'piece', title: m.components_tab_pieces },
		{ kind: 'material', title: m.components_tab_materials },
		{ kind: 'packaging', title: m.recipe_packaging }
	];

	// Packaging is a material too: the categories whose name says so.
	const isPackaging = (category: string) => category.startsWith('Emballage');
	const choices: Record<Exclude<Kind, 'piece'>, string[]> = $derived({
		material: materials.filter((item) => !isPackaging(item.category)).map((item) => item.name),
		packaging: materials.filter((item) => isPackaging(item.category)).map((item) => item.name)
	});

	// Each change is sent as soon as it is made; the example stands in for the API.
	const autosave = new Autosave(() => new Promise((resolve) => setTimeout(resolve, 500)));

	const product = $derived(products.find((item) => item.slug === page.params.slug));
	const version = $derived(product && currentVersion(product));
	// Found once per address, so the variant stays on the page while its SKU is being retyped.
	let index = $state(-1);
	const variant = $derived(version && index >= 0 ? version.variants[index] : undefined);

	// The price figures show the saved price, not the one being typed.
	let savedPrice = $state('');

	const breakdown = $derived(variant && costBreakdown(variant));

	// What the API calculates from the recipe; nothing here is typed.
	const figures = $derived(
		version && variant && breakdown
			? [
					{
						label: m.product_price(),
						value: euro.format(Number(savedPrice || version.price)),
						detail: [
							{
								label: m.product_reseller_price(),
								value: euro.format(resellerPrice(version, { ...variant, price: savedPrice }))
							}
						]
					},
					{
						label: m.variant_manufacturing(),
						value: euro.format(variant.manufacturing[SHOWN_COST]),
						detail: [
							{ label: m.cost_printing(), value: euro.format(breakdown.printing) },
							{ label: m.cost_materials(), value: euro.format(breakdown.materials) },
							{ label: m.recipe_packaging(), value: euro.format(breakdown.packaging) },
							{ label: m.cost_labour(), value: euro.format(breakdown.labour) }
						]
					},
					{ label: m.variant_margin_direct(), value: percent.format(variant.margins.direct) },
					{ label: m.variant_margin_reseller(), value: percent.format(variant.margins.reseller) }
				]
			: []
	);

	// The title shows the saved SKU.
	let title = $state('');
	let newLine = $state<RecipeLine | null>(null);
	let deletion = $state<{ title: string; remove: () => void }>();
	let deleting = $state(false);

	$effect.pre(() => {
		const sku = page.params.sku;

		untrack(() => {
			index = version?.variants.findIndex((item) => item.sku === sku) ?? -1;
			title = variant?.sku ?? '';
			savedPrice = variant?.price ?? '';
		});
	});

	function save() {
		if (!product || !version || !variant) return;

		title = variant.sku;
		savedPrice = variant.price;
		void autosave.save();

		// The address follows the SKU, so a regenerated one can still be reloaded and shared.
		if (variant.sku !== page.params.sku) {
			void goto(resolve('/products/[slug]/[sku]', { slug: product.slug, sku: variant.sku }), {
				replace: true,
				reset: false
			});
		}
	}

	// The SKU stays as created; when the options no longer match it, it can be made again on purpose.
	const expectedSku = $derived(
		product && version && variant ? skuOf(product, version, variant.options) : ''
	);
	const skuTaken = $derived(
		Boolean(version?.variants.some((item) => item !== variant && item.sku === expectedSku))
	);

	function regenerateSku() {
		if (!variant || skuTaken) return;

		variant.sku = expectedSku;
		save();
	}

	let photoInput = $state<HTMLInputElement | null>(null);

	/** Shows the chosen picture at once; the API stores it and makes the small copy the lists show. */
	function choosePhoto(event: Event) {
		const file = (event.currentTarget as HTMLInputElement).files?.[0];

		if (!file || !variant) return;

		const reader = new FileReader();
		const target = variant;

		reader.onload = () => {
			if (typeof reader.result === 'string') target.photo = reader.result;
			save();
		};
		reader.readAsDataURL(file);
	}

	// One heading per filament, its colours under it, so the type is seen at once and the colour picked in a click.
	const filamentGroups = $derived(
		Object.entries(Object.groupBy(filaments, (filament) => `${filament.brand} ${filament.type}`))
	);

	function swatchOf(name: string) {
		return filaments.find((item) => filamentName(item) === name)?.swatch ?? '';
	}

	function unitsOf(name: string) {
		return units[materials.find((item) => item.name === name)?.unit ?? 'piece'].entries();
	}

	// A new line stays apart until it is confirmed; its cost comes back from the API once saved.
	function addLine(kind: Kind) {
		newLine =
			kind === 'piece'
				? { kind, reference: '', filament: '', quantity: '1' }
				: { kind, name: '', quantity: '' };
	}

	function lineReady(line: RecipeLine) {
		return Boolean(
			line.quantity && (line.kind === 'piece' ? line.reference && line.filament : line.name)
		);
	}

	function confirmLine() {
		if (!variant || !newLine) return;

		variant.recipe.push(newLine);
		newLine = null;
		save();
	}

	function askDeletion(line: RecipeLine) {
		const recipe = variant?.recipe;

		deletion = {
			title: m.delete_title({ name: line.kind === 'piece' ? line.reference : line.name }),
			remove: () => recipe?.splice(recipe.indexOf(line), 1)
		};
		deleting = true;
	}

	async function remove() {
		const target = deletion;

		await new Promise((resolve) => setTimeout(resolve, 600));
		target?.remove();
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
			{#if product}
				<Breadcrumb.Separator />
				<Breadcrumb.Item>
					<Breadcrumb.Link href={resolve('/products/[slug]', { slug: product.slug })}>
						{productName(product)}
					</Breadcrumb.Link>
				</Breadcrumb.Item>
			{/if}
			<Breadcrumb.Separator />
			<Breadcrumb.Item>
				<Breadcrumb.Page class="font-mono">{title}</Breadcrumb.Page>
			</Breadcrumb.Item>
		</Breadcrumb.List>
	</Breadcrumb.Root>
</header>

{#if product && version && variant}
	<main class="mx-auto flex w-full max-w-6xl flex-col gap-8 p-6">
		<div class="flex flex-col gap-1">
			<div class="flex items-center gap-3">
				<!-- The photo is changed where it shows: a click opens the file picker. -->
				<button
					type="button"
					class="rounded-md outline-none hover:opacity-80 focus-visible:ring-3 focus-visible:ring-ring/50"
					aria-label={m.variant_photo_choose()}
					title={m.variant_photo_choose()}
					onclick={() => photoInput?.click()}
				>
					<Thumbnail src={variant.photo} alt={variant.sku} class="size-12" />
				</button>
				<input
					bind:this={photoInput}
					type="file"
					accept="image/*"
					class="sr-only"
					tabindex="-1"
					onchange={choosePhoto}
				/>
				<h1 class="font-mono text-xl font-semibold tracking-tight">{title}</h1>
				<SaveStatus {autosave} />
			</div>
			{#if expectedSku !== variant.sku}
				<div class="flex flex-wrap items-center gap-2 text-sm text-muted-foreground">
					<span>{m.variant_sku_outdated()}</span>
					<span class="font-mono">{expectedSku}</span>
					{#if skuTaken}
						<span class="text-destructive">{m.variant_sku_taken()}</span>
					{:else}
						<Button variant="outline" size="sm" onclick={regenerateSku}>
							<RefreshCwIcon />{m.variant_sku_regenerate()}
						</Button>
					{/if}
					<Tooltip.Provider delayDuration={300}>
						<Tooltip.Root>
							<Tooltip.Trigger
								type="button"
								class="rounded-sm text-muted-foreground outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/50"
								aria-label={m.more_info()}
							>
								<InfoIcon class="size-3.5" />
							</Tooltip.Trigger>
							<Tooltip.Content class="max-w-72">{m.variant_sku_regenerate_hint()}</Tooltip.Content>
						</Tooltip.Root>
					</Tooltip.Provider>
				</div>
			{/if}
			{#if autosave.status === 'failed'}
				<p class="text-sm text-destructive">{m.autosave_failed_hint()}</p>
			{/if}
		</div>

		<section class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
			{#each figures as figure (figure.label)}
				<Figure {...figure} />
			{/each}
		</section>

		<!-- A field saves when it is left or, for a choice, when it is picked; rows of a table save the same way. -->
		<form
			class="flex flex-col gap-8"
			onchange={(event) =>
				(event.target as Element).closest('[data-pending], [type=search]') ? undefined : save()}
			onsubmit={(event) => event.preventDefault()}
		>
			<Field.Group>
				<VariantFields bind:variant={version.variants[index]} {version} full onchange={save} />
			</Field.Group>

			{#each sections as section (section.kind)}
				{@const lines = variant.recipe.filter((line) => line.kind === section.kind)}
				<section class="flex flex-col gap-3">
					<div class="flex items-center justify-between gap-2">
						<h2 class="text-sm font-medium">{section.title()}</h2>
						<Button variant="outline" onclick={() => addLine(section.kind)}>
							<PlusIcon />{m.recipe_add()}
						</Button>
					</div>
					<div class="rounded-lg border">
						<Table.Root>
							<Table.Header>
								<Table.Row>
									{#if section.kind === 'piece'}
										<Table.Head>{m.piece_reference()}</Table.Head>
										<Table.Head class="w-72 min-w-72">{m.piece_filament()}</Table.Head>
									{:else}
										<Table.Head>{m.material_name()}</Table.Head>
									{/if}
									<Table.Head class="w-40 min-w-40">{m.recipe_quantity()}</Table.Head>
									<Table.Head class="w-32 text-right">{m.recipe_cost()}</Table.Head>
									<Table.Head class="w-28 min-w-28">
										<span class="sr-only">{m.row_actions()}</span>
									</Table.Head>
								</Table.Row>
							</Table.Header>
							<Table.Body>
								{#each lines as line, row (line)}
									{@render recipeRow(line, `${section.kind}-${row}`, false)}
								{:else}
									{#if newLine?.kind !== section.kind}
										<Table.Row>
											<Table.Cell colspan={5} class="py-6 text-center text-muted-foreground">
												{m.recipe_none()}
											</Table.Cell>
										</Table.Row>
									{/if}
								{/each}
								{#if newLine?.kind === section.kind}
									{@render recipeRow(newLine, `${section.kind}-new`, true)}
								{/if}
							</Table.Body>
						</Table.Root>
					</div>
				</section>
			{/each}
		</form>

		<p class="text-xs text-muted-foreground">{m.example_data()}</p>
	</main>
{/if}

{#snippet recipeRow(line: RecipeLine, id: string, pending: boolean)}
	<Table.Row class={editableRow} data-pending={pending || undefined}>
		{#if line.kind === 'piece'}
			<Table.Cell class={requiredCell(pending)}>
				<CreatableCombobox
					id={`${id}-piece`}
					mono
					bind:value={
						() => line.reference, (value) => ((line.reference = value), pending || save())
					}
					options={pieces.map((item) => item.reference)}
					placeholder={m.recipe_choose()}
				/>
			</Table.Cell>
			<Table.Cell class={requiredCell(pending)}>
				<Select.Root
					type="single"
					value={line.filament}
					onValueChange={(value: string) => {
						line.filament = value;
						if (!pending) save();
					}}
				>
					<Select.Trigger id={`${id}-filament`} class="w-full" aria-label={m.piece_filament()}>
						{#if line.filament}
							<span class="flex items-center gap-2">
								<SwatchDot color={swatchOf(line.filament)} />{line.filament}
							</span>
						{:else}
							{m.recipe_choose()}
						{/if}
					</Select.Trigger>
					<Select.Content>
						{#each filamentGroups as [kind, colours] (kind)}
							<Select.Group>
								<Select.GroupHeading>{kind}</Select.GroupHeading>
								{#each colours as filament (filament)}
									<Select.Item value={filamentName(filament)} label={filamentName(filament)}>
										<SwatchDot color={filament.swatch} />{filament.color}
									</Select.Item>
								{/each}
							</Select.Group>
						{/each}
					</Select.Content>
				</Select.Root>
			</Table.Cell>
		{:else}
			<Table.Cell class={requiredCell(pending)}>
				<CreatableCombobox
					id={`${id}-material`}
					bind:value={() => line.name, (value) => ((line.name = value), pending || save())}
					options={choices[line.kind]}
					placeholder={m.recipe_choose()}
				/>
			</Table.Cell>
		{/if}
		<Table.Cell class={requiredCell(pending)}>
			<QuantityInput
				id={`${id}-quantity`}
				bind:value={line.quantity}
				units={line.kind === 'piece' ? [{ label: m.unit_piece(), factor: 1 }] : unitsOf(line.name)}
			/>
		</Table.Cell>
		<Table.Cell class="text-right">
			{@const cost = line.cost ?? estimatedCost(line)}
			{#if cost === undefined}
				<span class="text-muted-foreground">—</span>
			{:else}
				<span class="tabular-nums">
					{euro.format(typeof cost === 'number' ? cost : cost[SHOWN_COST])}
				</span>
			{/if}
		</Table.Cell>
		<Table.Cell>
			<RowEditActions
				{pending}
				ready={lineReady(line)}
				onconfirm={confirmLine}
				oncancel={() => (newLine = null)}
				onremove={() => askDeletion(line)}
			/>
		</Table.Cell>
	</Table.Row>
{/snippet}

<DeleteDialog
	bind:open={deleting}
	title={deletion?.title ?? ''}
	description={m.recipe_remove_description()}
	action={remove}
/>
