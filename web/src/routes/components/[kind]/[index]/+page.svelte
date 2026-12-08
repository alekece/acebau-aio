<script lang="ts">
	import CheckIcon from '@lucide/svelte/icons/check';
	import DownloadIcon from '@lucide/svelte/icons/download';
	import ExternalLinkIcon from '@lucide/svelte/icons/external-link';
	import EyeIcon from '@lucide/svelte/icons/eye';
	import FileBoxIcon from '@lucide/svelte/icons/file-box';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import RotateCwIcon from '@lucide/svelte/icons/rotate-cw';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';
	import XIcon from '@lucide/svelte/icons/x';
	import { untrack } from 'svelte';

	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { Autosave } from '#lib/autosave.svelte.js';
	import ActionButton from '#lib/components/ActionButton.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import QualityRating from '#lib/components/QualityRating.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import SaveStatus from '#lib/components/SaveStatus.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { NESTED_PAGE_SIZE, TableView } from '#lib/table-view.svelte.js';

	import {
		filamentName,
		filaments,
		materials,
		models,
		pieces,
		suppliers,
		units,
		type Kind,
		type Offer,
		type Profile
	} from '../../example.svelte.js';
	import FilamentFields from '../../FilamentFields.svelte';
	import MaterialFields from '../../MaterialFields.svelte';
	import PieceFields from '../../PieceFields.svelte';
	import SupplierFields from '../../SupplierFields.svelte';

	const euro = new Intl.NumberFormat(getLocale(), { style: 'currency', currency: 'EUR' });

	const tabs: Record<Kind, () => string> = {
		pieces: m.components_tab_pieces,
		materials: m.components_tab_materials,
		filaments: m.components_tab_filaments,
		suppliers: m.components_tab_suppliers
	};

	// Each change is sent as soon as it is made; the example stands in for the API.
	// Rows grey on hover, but their fields keep the page background.
	const editableRow =
		'[&_[data-slot=input]]:bg-background [&_[data-slot=input-group]]:bg-background [&_[data-slot=select-trigger]]:bg-background [&_[data-slot=toggle-group]]:bg-background';

	// Marks a required field of a new row with an asterisk on its top right corner.
	const required = (pending: boolean) =>
		pending
			? "relative after:absolute after:top-0.5 after:right-1.5 after:text-destructive after:content-['*']"
			: '';

	const autosave = new Autosave(() => new Promise((resolve) => setTimeout(resolve, 500)));

	const kind = $derived(page.params.kind as Kind);
	const index = $derived(Number(page.params.index));
	const piece = $derived(kind === 'pieces' ? pieces[index] : undefined);
	const material = $derived(kind === 'materials' ? materials[index] : undefined);
	const filament = $derived(kind === 'filaments' ? filaments[index] : undefined);
	const supplier = $derived(kind === 'suppliers' ? suppliers[index] : undefined);

	const offers = $derived(material?.offers ?? filament?.offers);
	const sold = $derived(
		supplier
			? [
					...materials.flatMap((item, at) =>
						item.offers
							.filter((offer) => offer.supplier === supplier.name)
							.map((offer) => ({
								name: item.name,
								brand: offer.brand,
								kind: 'materials' as const,
								at,
								offer
							}))
					),
					...filaments.flatMap((item, at) =>
						item.offers
							.filter((offer) => offer.supplier === supplier.name)
							.map((offer) => ({
								name: `${item.type} ${item.color}`,
								brand: item.brand,
								kind: 'filaments' as const,
								at,
								offer
							}))
					)
				]
			: []
	);

	const offerView = new TableView(
		() => offers ?? [],
		{
			supplier: (offer) => offer.supplier,
			brand: (offer) => offer.brand,
			price: (offer) => Number(offer.price),
			lot: (offer) => Number(offer.perLot)
		},
		NESTED_PAGE_SIZE
	);
	const soldView = new TableView(
		() => sold,
		{
			name: (entry) => entry.name,
			brand: (entry) => entry.brand,
			price: (entry) => Number(entry.offer.price)
		},
		NESTED_PAGE_SIZE
	);

	// The title shows the saved name: it changes once the field is left, not at each key.
	let title = $state('');
	let adding = $state(false);
	let newProfile = $state<Profile | null>(null);
	let newOffer = $state<Offer | null>(null);
	let previewing = $state(false);

	// A new page, even of another kind with the same index, starts from its saved name.
	$effect.pre(() => {
		void [kind, index];
		title = untrack(currentName);
	});

	function currentName() {
		return (
			piece?.reference ??
			material?.name ??
			(filament ? filamentName(filament) : undefined) ??
			supplier?.name ??
			''
		);
	}

	function save() {
		title = currentName();
		void autosave.save();
	}

	// A new row stays apart until it is confirmed, so nothing half-filled is ever saved.
	function addOffer() {
		newOffer = { supplier: '', brand: '', price: '', perLot: '', link: '' };
	}

	function offerReady(offer: Offer, withLot: boolean) {
		return Boolean(offer.supplier && offer.price && (!withLot || offer.perLot));
	}

	// The new offer shows on the page where it lands in the chosen order.
	function confirmOffer() {
		if (!offers || !newOffer) return;

		const offer = newOffer;

		offers.push(offer);
		newOffer = null;
		offerView.page = Math.floor(offerView.matching.indexOf(offer) / offerView.perPage) + 1;
		save();
	}

	function addProfile() {
		newProfile = { model: '', nozzle: '', minutes: '', grams: '', perPlate: '', quality: 0 };
	}

	function profileReady(profile: Profile) {
		return Boolean(
			profile.model && profile.nozzle && profile.minutes && profile.grams && profile.perPlate
		);
	}

	function confirmProfile() {
		if (!piece || !newProfile) return;

		piece.profiles.push(newProfile);
		newProfile = null;
		save();
	}

	let deletion = $state<{ title: string; description: string; remove: () => void }>();
	let deleting = $state(false);

	function askDeletion(target: NonNullable<typeof deletion>) {
		deletion = target;
		deleting = true;
	}

	async function remove() {
		const target = deletion;

		await new Promise((resolve) => setTimeout(resolve, 600));

		if (!target) return;

		target.remove();
	}

	function removeFrom<Entry>(entries: Entry[], entry: Entry) {
		return () => entries.splice(entries.indexOf(entry), 1);
	}

	async function addVersion() {
		await new Promise((resolve) => setTimeout(resolve, 600));

		if (!piece) return;

		const number = piece.versions.length + 1;

		piece.versions.push({
			number,
			file: `${piece.reference.toLowerCase()}-v${number}.3mf`,
			size: '2,6 Mo',
			added: '08/12/2026'
		});
		piece.current = number;
		setTimeout(() => (adding = false), 500);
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
				<Breadcrumb.Link href={resolve('/components')}>{m.components_title()}</Breadcrumb.Link>
			</Breadcrumb.Item>
			<Breadcrumb.Separator />
			<Breadcrumb.Item>
				<Breadcrumb.Link href={`${resolve('/components')}?tab=${kind}`}>
					{tabs[kind]()}
				</Breadcrumb.Link>
			</Breadcrumb.Item>
			<Breadcrumb.Separator />
			<Breadcrumb.Item>
				<Breadcrumb.Page>{title}</Breadcrumb.Page>
			</Breadcrumb.Item>
		</Breadcrumb.List>
	</Breadcrumb.Root>
</header>

<main class="mx-auto flex w-full max-w-6xl flex-col gap-8 p-6">
	<div class="flex flex-col gap-1">
		<div class="flex items-center gap-2">
			<h1 class="text-xl font-semibold tracking-tight {piece ? 'font-mono' : ''}">{title}</h1>
			<SaveStatus {autosave} />
		</div>
		{#if autosave.status === 'failed'}
			<p class="text-sm text-destructive">{m.autosave_failed_hint()}</p>
		{/if}
	</div>

	<!-- A field saves when it is left or, for a choice, when it is picked; rows of a table save the same way. -->
	<form
		class="flex flex-col gap-8"
		onchange={(event) =>
			(event.target as Element).closest('[data-pending], [type=search]') ? undefined : save()}
		onsubmit={(event) => event.preventDefault()}
	>
		{#if piece}
			<section class="flex flex-col gap-3">
				<div class="flex items-center gap-3">
					<h2 class="text-sm font-medium">{m.piece_version()}</h2>
					<Select.Root
						type="single"
						value={String(piece.current)}
						onValueChange={(value: string) => {
							piece.current = Number(value);
							save();
						}}
					>
						<Select.Trigger size="sm" class="w-20" aria-label={m.piece_version()}>
							v{piece.current}
						</Select.Trigger>
						<Select.Content>
							{#each piece.versions.toReversed() as item (item.number)}
								<Select.Item value={String(item.number)} label={`v${item.number}`} />
							{/each}
						</Select.Content>
					</Select.Root>
					<Button variant="outline" size="sm" class="ml-auto" onclick={() => (adding = true)}>
						<PlusIcon />{m.piece_version_add()}
					</Button>
				</div>
				{#each piece.versions.filter((item) => item.number === piece.current) as shown (shown.number)}
					<div class="flex items-center gap-3 rounded-lg border p-3">
						<FileBoxIcon class="size-5 text-muted-foreground" />
						<div class="flex min-w-0 flex-1 flex-col">
							<span class="truncate text-sm font-medium">{shown.file}</span>
							<span class="text-xs text-muted-foreground">
								{m.piece_file_details({ size: shown.size, date: shown.added })}
							</span>
						</div>
						<Button
							variant="ghost"
							size="icon-sm"
							aria-label={m.piece_preview()}
							onclick={() => (previewing = true)}
						>
							<EyeIcon />
						</Button>
						<Button variant="ghost" size="icon-sm" aria-label={m.download()}>
							<DownloadIcon />
						</Button>
					</div>
				{/each}
			</section>

			<Field.Group><PieceFields bind:piece={pieces[index]} /></Field.Group>

			<section id="profiles" class="flex flex-col gap-3">
				{@render sectionTitle(m.piece_profiles(), undefined, m.profile_add(), addProfile)}
				<div class="rounded-lg border">
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<Table.Head>{m.profile_model()}</Table.Head>
								<Table.Head class="w-32 min-w-32">
									{m.machine_nozzle()}
								</Table.Head>
								<Table.Head class="w-36 min-w-36">
									{m.profile_time()}
								</Table.Head>
								<Table.Head class="w-36 min-w-36">
									{m.piece_filament()}
								</Table.Head>
								<Table.Head class="w-36 min-w-36">
									<HintedLabel
										for="profile-0-plate"
										label={m.profile_per_plate()}
										hint={m.profile_per_plate_hint()}
									/>
								</Table.Head>
								<Table.Head class="w-48 min-w-48">{m.profile_quality()}</Table.Head>
								<Table.Head class="w-28 min-w-28">
									<span class="sr-only">{m.row_actions()}</span>
								</Table.Head>
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each piece.profiles as profile, row (profile)}
								{@render profileRow(profile, row, false)}
							{:else}
								{#if !newProfile}
									<Table.Row>
										<Table.Cell colspan={7} class="py-6 text-center text-muted-foreground">
											{m.piece_no_profile()}
										</Table.Cell>
									</Table.Row>
								{/if}
							{/each}
							{#if newProfile}{@render profileRow(newProfile, 'new', true)}{/if}
						</Table.Body>
					</Table.Root>
				</div>
			</section>
		{:else if material}
			<Field.Group><MaterialFields bind:material={materials[index]} onchange={save} /></Field.Group>
			{@render offerTable(true)}
		{:else if filament}
			<Field.Group><FilamentFields bind:filament={filaments[index]} /></Field.Group>
			{@render offerTable(false)}
		{:else if supplier}
			<Field.Group><SupplierFields bind:supplier={suppliers[index]} wide /></Field.Group>
			<section class="flex flex-col gap-3">
				{@render sectionTitle(m.offers(), soldView)}
				<div class="rounded-lg border">
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<SortableHead view={soldView} column="name" label={m.offer_item()} />
								<SortableHead view={soldView} column="brand" label={m.offer_brand()} class="w-48" />
								<SortableHead
									view={soldView}
									column="price"
									label={m.offer_price()}
									class="w-40"
									end
								/>
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each soldView.rows as entry (entry.offer)}
								<Table.Row
									class="cursor-pointer"
									onclick={() =>
										goto(
											resolve('/components/[kind]/[index]', {
												kind: entry.kind,
												index: String(entry.at)
											})
										)}
								>
									<Table.Cell class="font-medium">{entry.name}</Table.Cell>
									<Table.Cell>{entry.brand}</Table.Cell>
									<Table.Cell class="text-right tabular-nums">
										{euro.format(Number(entry.offer.price))}
										<span class="text-muted-foreground">
											{entry.kind === 'materials'
												? m.unit_excluding_vat()
												: m.unit_excluding_vat_kilogram()}
										</span>
									</Table.Cell>
								</Table.Row>
							{:else}
								<Table.Row>
									<Table.Cell colspan={3} class="py-6 text-center text-muted-foreground">
										{m.offer_none()}
									</Table.Cell>
								</Table.Row>
							{/each}
						</Table.Body>
					</Table.Root>
					<TablePagination view={soldView} />
				</div>
			</section>
		{/if}
	</form>

	<p class="text-xs text-muted-foreground">{m.example_data()}</p>
</main>

{#snippet confirmation(ready: boolean, onconfirm: () => void, oncancel: () => void)}
	<div class="flex justify-end gap-2">
		<Button
			variant="ghost"
			size="icon-sm"
			class="hover:text-success"
			disabled={!ready}
			aria-label={m.row_confirm()}
			onclick={onconfirm}
		>
			<CheckIcon />
		</Button>
		<Button
			variant="ghost"
			size="icon-sm"
			class="text-muted-foreground hover:text-destructive"
			aria-label={m.cancel()}
			onclick={oncancel}
		>
			<XIcon />
		</Button>
	</div>
{/snippet}

{#snippet removal(onclick: () => void)}
	<div class="flex justify-end">
		<Button
			variant="ghost"
			size="icon-sm"
			class="text-muted-foreground hover:text-destructive"
			aria-label={m.recipe_remove()}
			{onclick}
		>
			<Trash2Icon />
		</Button>
	</div>
{/snippet}

<!-- A section's search narrows its table; its button, if any, adds a row. -->
{#snippet sectionTitle(
	title: string,
	view?: { search: string },
	action?: string,
	onclick?: () => void
)}
	<div class="flex flex-wrap items-center justify-between gap-2">
		<h2 class="text-sm font-medium">{title}</h2>
		<div class="flex items-center gap-2">
			{#if view}<SearchInput bind:value={view.search} />{/if}
			{#if action}<Button variant="outline" {onclick}><PlusIcon />{action}</Button>{/if}
		</div>
	</div>
{/snippet}

{#snippet offerTable(withLot: boolean)}
	<section class="flex flex-col gap-3">
		{@render sectionTitle(m.offers(), offerView, m.offer_add(), addOffer)}
		<div class="rounded-lg border">
			<Table.Root>
				<Table.Header>
					<Table.Row>
						<SortableHead
							view={offerView}
							column="supplier"
							label={m.offer_supplier()}
							class="w-56 min-w-56"
						/>
						{#if withLot}
							<SortableHead
								view={offerView}
								column="brand"
								label={m.offer_brand()}
								class="w-40 min-w-40"
							/>
						{/if}
						<SortableHead
							view={offerView}
							column="price"
							label={withLot ? m.offer_lot_price() : m.filament_price()}
							class="w-40 min-w-40"
						/>
						{#if withLot}
							<SortableHead
								view={offerView}
								column="lot"
								label={m.offer_per_lot()}
								class="w-40 min-w-40"
							/>
						{/if}
						<Table.Head class="min-w-48">{m.offer_link()}</Table.Head>
						<Table.Head class="w-28 min-w-28">
							<span class="sr-only">{m.row_actions()}</span>
						</Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each offerView.rows as offer (offer)}
						{@render offerRow(offer, `offer-${offers?.indexOf(offer)}`, withLot, false)}
					{:else}
						{#if !newOffer}
							<Table.Row>
								<Table.Cell colspan={6} class="py-6 text-center text-muted-foreground">
									{m.offer_none()}
								</Table.Cell>
							</Table.Row>
						{/if}
					{/each}
					{#if newOffer}{@render offerRow(newOffer, 'offer-new', withLot, true)}{/if}
				</Table.Body>
			</Table.Root>
			<TablePagination view={offerView} />
		</div>
	</section>
{/snippet}

{#snippet profileRow(profile: Profile, row: number | 'new', pending: boolean)}
	<Table.Row class={editableRow} data-pending={pending || undefined}>
		<Table.Cell class={required(pending)}>
			<Select.Root
				type="single"
				value={profile.model}
				onValueChange={(value: string) => {
					profile.model = value;
					if (!pending) save();
				}}
			>
				<Select.Trigger class="w-full" aria-label={m.profile_model()}>
					{profile.model || m.recipe_choose()}
				</Select.Trigger>
				<Select.Content>
					{#each models as model (model)}
						<Select.Item value={model} label={model} />
					{/each}
				</Select.Content>
			</Select.Root>
		</Table.Cell>
		<Table.Cell class={required(pending)}>
			<QuantityInput
				id={`profile-${row}-nozzle`}
				bind:value={profile.nozzle}
				units={[{ label: 'mm', factor: 1 }]}
			/>
		</Table.Cell>
		<Table.Cell class={required(pending)}>
			<QuantityInput
				id={`profile-${row}-time`}
				bind:value={profile.minutes}
				units={[
					{ label: m.unit_minute(), factor: 1 },
					{ label: m.unit_hour(), factor: 60 }
				]}
			/>
		</Table.Cell>
		<Table.Cell class={required(pending)}>
			<QuantityInput
				id={`profile-${row}-grams`}
				bind:value={profile.grams}
				units={[
					{ label: 'g', factor: 1 },
					{ label: 'kg', factor: 1000 }
				]}
			/>
		</Table.Cell>
		<Table.Cell class={required(pending)}>
			<QuantityInput
				id={`profile-${row}-plate`}
				bind:value={profile.perPlate}
				units={[{ label: m.unit_piece(), factor: 1 }]}
			/>
		</Table.Cell>
		<Table.Cell>
			<QualityRating
				editable
				bind:value={
					() => profile.quality, (stars) => ((profile.quality = stars), pending || save())
				}
			/>
		</Table.Cell>
		<Table.Cell>
			{#if pending}
				{@render confirmation(profileReady(profile), confirmProfile, () => (newProfile = null))}
			{:else}
				{@render removal(
					() =>
						piece &&
						askDeletion({
							title: m.profile_delete_title({
								model: profile.model,
								nozzle: `${profile.nozzle} mm`
							}),
							description: m.profile_delete_description(),
							remove: removeFrom(piece.profiles, profile)
						})
				)}
			{/if}
		</Table.Cell>
	</Table.Row>
{/snippet}

{#snippet offerRow(offer: Offer, id: string, withLot: boolean, pending: boolean)}
	<Table.Row class={editableRow} data-pending={pending || undefined}>
		<Table.Cell class={required(pending)}>
			<CreatableCombobox
				id={`${id}-supplier`}
				bind:value={() => offer.supplier, (value) => ((offer.supplier = value), pending || save())}
				options={suppliers.map((item) => item.name)}
				placeholder={m.offer_supplier_choose()}
				oncreate={(name: string) =>
					suppliers.push({ name, site: '', email: '', phone: '', note: '' })}
			/>
		</Table.Cell>
		{#if withLot}
			<Table.Cell>
				<Input id={`${id}-brand`} aria-label={m.offer_brand()} bind:value={offer.brand} />
			</Table.Cell>
		{/if}
		<Table.Cell class={required(pending)}>
			<QuantityInput
				id={`${id}-price`}
				bind:value={offer.price}
				units={[
					{
						label: withLot ? m.unit_excluding_vat() : m.unit_excluding_vat_kilogram(),
						factor: 1
					}
				]}
			/>
		</Table.Cell>
		{#if withLot}
			<Table.Cell class={required(pending)}>
				<QuantityInput
					id={`${id}-lot`}
					bind:value={offer.perLot}
					units={units[material?.unit ?? 'piece'].entries()}
				/>
			</Table.Cell>
		{/if}
		<Table.Cell>
			<Input id={`${id}-link`} type="url" aria-label={m.offer_link()} bind:value={offer.link} />
		</Table.Cell>
		<Table.Cell>
			<div class="flex justify-end gap-2">
				{#if offer.link && !pending}
					<Button
						variant="ghost"
						size="icon-sm"
						class="text-muted-foreground hover:text-foreground"
						href={offer.link}
						target="_blank"
						rel="noreferrer"
						aria-label={m.offer_open()}
					>
						<ExternalLinkIcon />
					</Button>
				{/if}
				{#if pending}
					{@render confirmation(offerReady(offer, withLot), confirmOffer, () => (newOffer = null))}
				{:else}
					{@render removal(
						() =>
							offers &&
							askDeletion({
								title: m.offer_delete_title({ name: offer.supplier }),
								description: m.offer_delete_description(),
								remove: removeFrom(offers, offer)
							})
					)}
				{/if}
			</div>
		</Table.Cell>
	</Table.Row>
{/snippet}

<Dialog.Root bind:open={adding}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{m.piece_version_add()}</Dialog.Title>
			<Dialog.Description>{m.piece_version_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<Field.Field>
				<HintedLabel
					for="version-file"
					required
					label={m.piece_file()}
					hint={m.piece_file_hint()}
				/>
				<Input id="version-file" type="file" accept=".3mf" required />
			</Field.Field>
			<Field.Field orientation="horizontal">
				<Checkbox id="version-profiles" checked />
				<Field.Label for="version-profiles">{m.piece_version_copy_profiles()}</Field.Label>
			</Field.Field>
		</Field.Group>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={addVersion}>{m.create()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={previewing}>
	<Dialog.Content class="sm:max-w-3xl">
		<Dialog.Header>
			<Dialog.Title>{piece ? `${piece.reference} · v${piece.current}` : ''}</Dialog.Title>
			<Dialog.Description>{m.piece_preview_description()}</Dialog.Description>
		</Dialog.Header>
		<div
			class="grid aspect-video place-items-center rounded-lg border border-dashed bg-muted text-sm text-muted-foreground"
		>
			<div class="flex flex-col items-center gap-2">
				<RotateCwIcon class="size-6" />
				{m.piece_preview_placeholder()}
			</div>
		</div>
	</Dialog.Content>
</Dialog.Root>

<DeleteDialog
	bind:open={deleting}
	title={deletion?.title ?? ''}
	description={deletion?.description ?? ''}
	action={remove}
/>
