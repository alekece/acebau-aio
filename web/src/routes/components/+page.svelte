<script lang="ts">
	import DownloadIcon from '@lucide/svelte/icons/download';
	import ExternalLinkIcon from '@lucide/svelte/icons/external-link';
	import FileBoxIcon from '@lucide/svelte/icons/file-box';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import Trash2Icon from '@lucide/svelte/icons/trash-2';
	import UploadIcon from '@lucide/svelte/icons/upload';
	import { toast } from 'svelte-sonner';

	import ActionButton from '#lib/components/ActionButton.svelte';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import QualityRating from '#lib/components/QualityRating.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import RowActions from '#lib/components/RowActions.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Sheet from '#lib/components/ui/sheet/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';

	type Tab = 'pieces' | 'materials' | 'filaments' | 'suppliers';
	type Editor = Tab | 'profile';
	type Offer = {
		supplier: string;
		brand?: string;
		link: string;
		price: number;
		perLot?: number;
		reference?: boolean;
	};

	// Example data to validate the style; the real screen reads it from the API, which also calculates every price
	// and picks each piece's best profile. Costs use each material's and filament's reference offer.
	const pieces = [
		{
			name: 'Socle',
			versions: [
				{ number: 1, file: 'socle-v1.3mf', size: '2,1 Mo', added: '15/08/2025' },
				{ number: 2, file: 'socle-v2.3mf', size: '2,4 Mo', added: '02/11/2026' }
			],
			current: 2,
			best: { minutes: 84, grams: 70 },
			profiles: [
				{ model: 'Bambu Lab P1S', nozzle: 0.4, minutes: 84, grams: 70, perPlate: 1, quality: 5 },
				{ model: 'Creality K2 Plus', nozzle: 0.6, minutes: 62, grams: 74, perPlate: 2, quality: 4 },
				{ model: 'Prusa MK3S+', nozzle: 0.4, minutes: 110, grams: 72, perPlate: 1, quality: 3 }
			]
		},
		{
			name: 'Couvercle',
			versions: [{ number: 1, file: 'couvercle.3mf', size: '0,8 Mo', added: '15/08/2025' }],
			current: 1,
			best: { minutes: 24, grams: 10 },
			profiles: [
				{ model: 'Bambu Lab P1S', nozzle: 0.4, minutes: 24, grams: 10, perPlate: 6, quality: 4 }
			]
		},
		{
			name: 'Abat-jour Lampe',
			versions: [
				{ number: 1, file: 'abat-jour-v1.3mf', size: '5,2 Mo', added: '15/08/2025' },
				{ number: 2, file: 'abat-jour-v2.3mf', size: '5,6 Mo', added: '20/01/2026' },
				{ number: 3, file: 'abat-jour-v3.3mf', size: '5,9 Mo', added: '17/06/2026' }
			],
			current: 3,
			best: { minutes: 294, grams: 220 },
			profiles: [
				{ model: 'Bambu Lab P1S', nozzle: 0.4, minutes: 294, grams: 220, perPlate: 1, quality: 5 }
			]
		},
		{
			name: 'Cache douille',
			versions: [{ number: 1, file: 'cache-douille.3mf', size: '0,6 Mo', added: '15/08/2025' }],
			current: 1,
			best: null,
			profiles: []
		}
	];

	let categories = $state([
		'Électrique',
		'Quincaillerie',
		'Emballage produit',
		'Emballage expédition'
	]);
	let suppliers = $state([
		{ name: 'Amazon', site: 'amazon.fr', email: '', phone: '', note: '' },
		{ name: 'Elegoo', site: 'eu.elegoo.com', email: 'support@elegoo.com', phone: '', note: '' },
		{ name: 'Ikea', site: 'ikea.com', email: '', phone: '', note: '' },
		{
			name: 'Leroy Merlin',
			site: 'leroymerlin.fr',
			email: '',
			phone: '02 97 00 00 00',
			note: 'Magasin de Lanester'
		},
		{
			name: 'Packhelp',
			site: 'packhelp.fr',
			email: 'contact@packhelp.fr',
			phone: '',
			note: 'Prix dégressifs dès 100'
		},
		{ name: 'Weldom', site: 'weldom.fr', email: '', phone: '', note: '' }
	]);

	const materials: { name: string; category: string; unitPrice: number; offers: Offer[] }[] = [
		{
			name: 'Monture électrique Strala',
			category: 'Électrique',
			unitPrice: 5,
			offers: [
				{ reference: true, supplier: 'Ikea', brand: 'Ikea', link: 'ikea.com', price: 5, perLot: 1 }
			]
		},
		{
			name: 'Douille E14',
			category: 'Électrique',
			unitPrice: 1.99,
			offers: [
				{
					reference: true,
					supplier: 'Leroy Merlin',
					brand: 'Lexman',
					link: 'leroymerlin.fr',
					price: 1.99,
					perLot: 1
				},
				{ supplier: 'Weldom', brand: 'Tibelec', link: 'weldom.fr', price: 2.19, perLot: 1 }
			]
		},
		{
			name: 'Domino Wago 4 entrées',
			category: 'Électrique',
			unitPrice: 0.199,
			offers: [
				{
					reference: true,
					supplier: 'Leroy Merlin',
					brand: 'Wago',
					link: 'leroymerlin.fr',
					price: 19.9,
					perLot: 100
				},
				{ supplier: 'Amazon', brand: 'Wago', link: 'amazon.fr', price: 24.38, perLot: 100 }
			]
		},
		{
			name: 'Carton simple 30×20×20',
			category: 'Emballage expédition',
			unitPrice: 0.45,
			offers: [
				{ reference: true, supplier: 'Packhelp', link: 'packhelp.fr', price: 45, perLot: 100 }
			]
		}
	];

	const filaments: {
		brand: string;
		type: string;
		color: string;
		price: number;
		offers: Offer[];
	}[] = [
		{
			brand: 'Elegoo',
			type: 'PLA Matte',
			color: 'Café',
			price: 14.39,
			offers: [
				{ reference: true, supplier: 'Elegoo', link: 'eu.elegoo.com', price: 14.39 },
				{ supplier: 'Amazon', link: 'amazon.fr', price: 16.99 }
			]
		},
		{
			brand: 'Elegoo',
			type: 'PLA Matte',
			color: 'Blé',
			price: 14.39,
			offers: [{ reference: true, supplier: 'Elegoo', link: 'eu.elegoo.com', price: 14.39 }]
		},
		{
			brand: 'Sunlu',
			type: 'PLA Silk',
			color: 'Or',
			price: 21.99,
			offers: [{ reference: true, supplier: 'Amazon', link: 'amazon.fr', price: 21.99 }]
		},
		{
			brand: 'Francofil',
			type: 'PLA Eco',
			color: 'Lin',
			price: 39.99,
			offers: [{ reference: true, supplier: 'Amazon', link: 'amazon.fr', price: 39.99 }]
		}
	];

	const models = ['Bambu Lab P1S', 'Creality K2 Plus', 'Prusa MK3S+'];

	const euro = new Intl.NumberFormat(getLocale(), { style: 'currency', currency: 'EUR' });
	const preciseEuro = new Intl.NumberFormat(getLocale(), {
		style: 'currency',
		currency: 'EUR',
		maximumFractionDigits: 3
	});
	const millimetre = new Intl.NumberFormat(getLocale(), {
		style: 'unit',
		unit: 'millimeter',
		minimumFractionDigits: 1
	});
	const gram = new Intl.NumberFormat(getLocale(), { style: 'unit', unit: 'gram' });

	let tab = $state<Tab>('pieces');
	let editor = $state<{ kind: Editor; editing: boolean } | null>(null);
	let opened = $state<(typeof pieces)[number] | null>(null);
	let version = $state('');
	let deletion = $state<{
		title: string;
		description: string;
		done: string;
		alsoDeleted?: string[];
	} | null>(null);
	let deleting = $state(false);
	let draft = $state({
		category: 'Électrique',
		model: models[0],
		quality: '4',
		offers: [] as Offer[]
	});

	const addLabels: Record<Tab, () => string> = {
		pieces: m.piece_add,
		materials: m.material_add,
		filaments: m.filament_add,
		suppliers: m.supplier_add
	};

	function duration(minutes: number) {
		const hours = Math.floor(minutes / 60);
		const rest = String(minutes % 60).padStart(2, '0');

		return hours ? `${hours} h ${rest}` : `${minutes} min`;
	}

	function open(piece: (typeof pieces)[number]) {
		opened = piece;
		version = String(piece.current);
	}

	function edit(kind: Editor, offers: Offer[] = []) {
		draft.offers = offers.map((offer) => ({ ...offer }));
		editor = { kind, editing: true };
	}

	function add(kind: Editor) {
		draft.offers = [];
		editor = { kind, editing: false };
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

	function usersOf(supplier: string) {
		const supplies = (offers: Offer[]) => offers.some((offer) => offer.supplier === supplier);

		return [
			...materials.filter((material) => supplies(material.offers)).map((material) => material.name),
			...filaments
				.filter((filament) => supplies(filament.offers))
				.map((filament) => `${filament.brand} ${filament.type} ${filament.color}`)
		];
	}
</script>

<svelte:head>
	<title>{m.components_title()} · {m.app_name()}</title>
</svelte:head>

<header class="flex h-12 items-center gap-2 border-b px-4">
	<Sidebar.Trigger class="-ml-1" aria-label={m.nav_toggle()} />
	<h1 class="text-sm font-medium">{m.components_title()}</h1>
</header>

<main class="flex flex-col gap-4 p-6">
	<Tabs.Root bind:value={tab}>
		<div class="flex items-center justify-between gap-4">
			<Tabs.List>
				<Tabs.Trigger value="pieces">{m.components_tab_pieces()}</Tabs.Trigger>
				<Tabs.Trigger value="materials">{m.components_tab_materials()}</Tabs.Trigger>
				<Tabs.Trigger value="filaments">{m.components_tab_filaments()}</Tabs.Trigger>
				<Tabs.Trigger value="suppliers">{m.components_tab_suppliers()}</Tabs.Trigger>
			</Tabs.List>
			<Button onclick={() => add(tab)}><PlusIcon />{addLabels[tab]()}</Button>
		</div>

		<Tabs.Content value="pieces" class="mt-4">
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head>{m.piece_name()}</Table.Head>
							<Table.Head class="w-28">{m.piece_version()}</Table.Head>
							<Table.Head class="w-28 text-right">{m.piece_profiles()}</Table.Head>
							<Table.Head class="w-32 text-right">{m.piece_best_time()}</Table.Head>
							<Table.Head class="w-28 text-right">{m.piece_filament()}</Table.Head>
							<Table.Head class="w-24"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each pieces as piece (piece.name)}
							<Table.Row class="cursor-pointer" onclick={() => open(piece)}>
								<Table.Cell class="font-medium">{piece.name}</Table.Cell>
								<Table.Cell>
									<Badge variant="secondary">v{piece.current}</Badge>
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">{piece.profiles.length}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{piece.best ? duration(piece.best.minutes) : '—'}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{piece.best ? gram.format(piece.best.grams) : '—'}
								</Table.Cell>
								<Table.Cell onclick={(event: MouseEvent) => event.stopPropagation()}>
									<RowActions
										onedit={() => edit('pieces')}
										ondelete={() =>
											askDeletion({
												title: m.delete_title({ name: piece.name }),
												description: m.piece_delete_description(),
												done: m.piece_deleted()
											})}
									/>
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			</div>
		</Tabs.Content>

		<Tabs.Content value="materials" class="mt-4">
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head>{m.material_name()}</Table.Head>
							<Table.Head class="w-48">{m.material_category()}</Table.Head>
							<Table.Head class="w-32 text-right">{m.material_unit_price()}</Table.Head>
							<Table.Head class="w-28 text-right">{m.offers()}</Table.Head>
							<Table.Head class="w-24"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each materials as material (material.name)}
							<Table.Row>
								<Table.Cell class="font-medium">{material.name}</Table.Cell>
								<Table.Cell><Badge variant="outline">{material.category}</Badge></Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{preciseEuro.format(material.unitPrice)}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">{material.offers.length}</Table.Cell>
								<Table.Cell>
									<RowActions
										onedit={() => edit('materials', material.offers)}
										ondelete={() =>
											askDeletion({
												title: m.delete_title({ name: material.name }),
												description: m.material_delete_description(),
												done: m.material_deleted()
											})}
									/>
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			</div>
		</Tabs.Content>

		<Tabs.Content value="filaments" class="mt-4">
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head>{m.filament_brand()}</Table.Head>
							<Table.Head>{m.filament_type()}</Table.Head>
							<Table.Head>{m.filament_color()}</Table.Head>
							<Table.Head class="w-32 text-right">{m.filament_price()}</Table.Head>
							<Table.Head class="w-28 text-right">{m.offers()}</Table.Head>
							<Table.Head class="w-24"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each filaments as filament (`${filament.brand}${filament.type}${filament.color}`)}
							<Table.Row>
								<Table.Cell>{filament.brand}</Table.Cell>
								<Table.Cell>{filament.type}</Table.Cell>
								<Table.Cell class="font-medium">{filament.color}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{euro.format(filament.price)}{m.per_kilogram()}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">{filament.offers.length}</Table.Cell>
								<Table.Cell>
									<RowActions
										onedit={() => edit('filaments', filament.offers)}
										ondelete={() =>
											askDeletion({
												title: m.delete_title({
													name: `${filament.brand} ${filament.type} ${filament.color}`
												}),
												description: m.filament_delete_description(),
												done: m.filament_deleted()
											})}
									/>
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			</div>
		</Tabs.Content>

		<Tabs.Content value="suppliers" class="mt-4">
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head>{m.supplier_name()}</Table.Head>
							<Table.Head>{m.supplier_site()}</Table.Head>
							<Table.Head>{m.supplier_email()}</Table.Head>
							<Table.Head>{m.supplier_phone()}</Table.Head>
							<Table.Head>{m.supplier_note()}</Table.Head>
							<Table.Head class="w-24"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each suppliers as supplier (supplier.name)}
							<Table.Row>
								<Table.Cell class="font-medium">{supplier.name}</Table.Cell>
								<Table.Cell class="text-muted-foreground">{supplier.site || '—'}</Table.Cell>
								<Table.Cell class="text-muted-foreground">{supplier.email || '—'}</Table.Cell>
								<Table.Cell class="text-muted-foreground tabular-nums">
									{supplier.phone || '—'}
								</Table.Cell>
								<Table.Cell class="max-w-64 truncate text-muted-foreground">
									{supplier.note || '—'}
								</Table.Cell>
								<Table.Cell>
									<RowActions
										onedit={() => edit('suppliers')}
										ondelete={() => {
											const users = usersOf(supplier.name);

											askDeletion({
												title: m.delete_title({ name: supplier.name }),
												description: users.length
													? m.supplier_delete_cascade_description()
													: m.supplier_delete_description(),
												alsoDeleted: users,
												done: m.supplier_deleted()
											});
										}}
									/>
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			</div>
		</Tabs.Content>
	</Tabs.Root>

	<p class="text-xs text-muted-foreground">{m.example_data()}</p>
</main>

<Sheet.Root open={opened !== null} onOpenChange={(isOpen) => !isOpen && (opened = null)}>
	<Sheet.Content class="w-full gap-0 sm:max-w-2xl">
		{#if opened}
			{@const shown = opened.versions.find((item) => String(item.number) === version)}
			<Sheet.Header class="border-b">
				<Sheet.Title class="text-lg">{opened.name}</Sheet.Title>
				<Sheet.Description>{m.piece_sheet_description()}</Sheet.Description>
			</Sheet.Header>

			<div class="flex flex-col gap-6 overflow-y-auto p-4">
				<section class="flex flex-col gap-3">
					<div class="flex items-center justify-between gap-4">
						<h2 class="text-sm font-medium">{m.piece_version()}</h2>
						<Button variant="outline" size="sm"><UploadIcon />{m.piece_version_add()}</Button>
					</div>
					<div class="flex items-center gap-3">
						<Select.Root type="single" bind:value={version}>
							<Select.Trigger class="w-48">
								v{version}
								{#if version === String(opened.current)}
									<Badge variant="success">{m.piece_version_current()}</Badge>
								{/if}
							</Select.Trigger>
							<Select.Content>
								{#each opened.versions.toReversed() as item (item.number)}
									<Select.Item value={String(item.number)} label={`v${item.number}`}>
										v{item.number}
										{#if item.number === opened.current}
											<Badge variant="success">{m.piece_version_current()}</Badge>
										{/if}
									</Select.Item>
								{/each}
							</Select.Content>
						</Select.Root>
						{#if version !== String(opened.current)}
							<ActionButton
								variant="outline"
								action={async () => {
									await new Promise((resolve) => setTimeout(resolve, 800));
									toast.success(m.piece_version_made_current({ version: `v${version}` }));
								}}
							>
								{m.piece_version_make_current()}
							</ActionButton>
						{/if}
					</div>
					{#if shown}
						<div class="flex items-center gap-3 rounded-lg border p-3">
							<FileBoxIcon class="size-5 text-muted-foreground" />
							<div class="flex min-w-0 flex-1 flex-col">
								<span class="truncate text-sm font-medium">{shown.file}</span>
								<span class="text-xs text-muted-foreground">
									{m.piece_file_details({ size: shown.size, date: shown.added })}
								</span>
							</div>
							<Button variant="ghost" size="icon-sm" aria-label={m.download()}>
								<DownloadIcon />
							</Button>
						</div>
					{/if}
				</section>

				<section class="flex flex-col gap-3">
					<div class="flex items-center justify-between gap-4">
						<h2 class="text-sm font-medium">{m.piece_profiles()}</h2>
						<Button variant="outline" size="sm" onclick={() => add('profile')}>
							<PlusIcon />{m.profile_add()}
						</Button>
					</div>
					{#if opened.profiles.length}
						<div class="rounded-lg border">
							<Table.Root>
								<Table.Header>
									<Table.Row>
										<Table.Head>{m.profile_model()}</Table.Head>
										<Table.Head class="text-right">{m.machine_nozzle()}</Table.Head>
										<Table.Head class="text-right">{m.profile_time()}</Table.Head>
										<Table.Head class="text-right">{m.piece_filament()}</Table.Head>
										<Table.Head class="text-right">{m.profile_per_plate()}</Table.Head>
										<Table.Head>{m.profile_quality()}</Table.Head>
										<Table.Head class="w-20">
											<span class="sr-only">{m.row_actions()}</span>
										</Table.Head>
									</Table.Row>
								</Table.Header>
								<Table.Body>
									{#each opened.profiles as profile (`${profile.model}${profile.nozzle}`)}
										<Table.Row>
											<Table.Cell class="font-medium">{profile.model}</Table.Cell>
											<Table.Cell class="text-right tabular-nums">
												{millimetre.format(profile.nozzle)}
											</Table.Cell>
											<Table.Cell class="text-right tabular-nums">
												{duration(profile.minutes)}
											</Table.Cell>
											<Table.Cell class="text-right tabular-nums">
												{gram.format(profile.grams)}
											</Table.Cell>
											<Table.Cell class="text-right tabular-nums">{profile.perPlate}</Table.Cell>
											<Table.Cell><QualityRating value={profile.quality} /></Table.Cell>
											<Table.Cell>
												<RowActions
													onedit={() => edit('profile')}
													ondelete={() =>
														askDeletion({
															title: m.profile_delete_title({
																model: profile.model,
																nozzle: millimetre.format(profile.nozzle)
															}),
															description: m.profile_delete_description(),
															done: m.profile_deleted()
														})}
												/>
											</Table.Cell>
										</Table.Row>
									{/each}
								</Table.Body>
							</Table.Root>
						</div>
					{:else}
						<p
							class="rounded-lg border border-dashed p-6 text-center text-sm text-muted-foreground"
						>
							{m.piece_no_profile()}
						</p>
					{/if}
				</section>
			</div>
		{/if}
	</Sheet.Content>
</Sheet.Root>

<Dialog.Root open={editor?.kind === 'pieces'} onOpenChange={(isOpen) => !isOpen && (editor = null)}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{editor?.editing ? m.piece_edit() : m.piece_add()}</Dialog.Title>
			<Dialog.Description>{m.piece_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<Field.Field>
				<Field.Label for="piece-name">{m.piece_name()}</Field.Label>
				<Input id="piece-name" value="Socle" />
			</Field.Field>
			{#if !editor?.editing}
				<Field.Field>
					<Field.Label for="piece-file">{m.piece_file()}</Field.Label>
					<Input id="piece-file" type="file" accept=".3mf" />
					<Field.Description>{m.piece_file_hint()}</Field.Description>
				</Field.Field>
			{/if}
		</Field.Group>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={() => save(m.piece_saved())}>{m.save()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root
	open={editor?.kind === 'profile'}
	onOpenChange={(isOpen) => !isOpen && (editor = null)}
>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{editor?.editing ? m.profile_edit() : m.profile_add()}</Dialog.Title>
			<Dialog.Description>{m.profile_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<div class="grid grid-cols-2 gap-4">
				<Field.Field>
					<Field.Label for="profile-model">{m.profile_model()}</Field.Label>
					<Select.Root type="single" bind:value={draft.model}>
						<Select.Trigger id="profile-model" class="w-full">{draft.model}</Select.Trigger>
						<Select.Content>
							{#each models as model (model)}
								<Select.Item value={model} label={model} />
							{/each}
						</Select.Content>
					</Select.Root>
				</Field.Field>
				<Field.Field>
					<Field.Label for="profile-nozzle">{m.machine_nozzle()}</Field.Label>
					<QuantityInput id="profile-nozzle" value="0.4" units={[{ label: 'mm', factor: 1 }]} />
				</Field.Field>
			</div>
			<div class="grid grid-cols-2 gap-4">
				<Field.Field>
					<Field.Label for="profile-time">{m.profile_time()}</Field.Label>
					<QuantityInput
						id="profile-time"
						value="84"
						units={[
							{ label: m.unit_minute(), factor: 1 },
							{ label: m.unit_hour(), factor: 60 }
						]}
					/>
				</Field.Field>
				<Field.Field>
					<Field.Label for="profile-grams">{m.piece_filament()}</Field.Label>
					<QuantityInput
						id="profile-grams"
						value="70"
						units={[
							{ label: 'g', factor: 1 },
							{ label: 'kg', factor: 1000 }
						]}
					/>
				</Field.Field>
			</div>
			<div class="grid grid-cols-2 gap-4">
				<Field.Field>
					<HintedLabel
						for="profile-per-plate"
						label={m.profile_per_plate()}
						hint={m.profile_per_plate_hint()}
					/>
					<QuantityInput
						id="profile-per-plate"
						value="1"
						units={[{ label: m.unit_piece(), factor: 1 }]}
					/>
				</Field.Field>
				<Field.Field>
					<HintedLabel
						for="profile-quality"
						label={m.profile_quality()}
						hint={m.profile_quality_hint()}
					/>
					<Select.Root type="single" bind:value={draft.quality}>
						<Select.Trigger id="profile-quality" class="w-full">
							<QualityRating value={Number(draft.quality)} />
						</Select.Trigger>
						<Select.Content>
							{#each [5, 4, 3, 2, 1] as stars (stars)}
								<Select.Item value={String(stars)} label={String(stars)}>
									<QualityRating value={stars} />
								</Select.Item>
							{/each}
						</Select.Content>
					</Select.Root>
				</Field.Field>
			</div>
		</Field.Group>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={() => save(m.profile_saved())}>{m.save()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

{#snippet offerList(withLot: boolean)}
	<section class="flex flex-col gap-3">
		<div class="flex items-center justify-between gap-4">
			<h2 class="text-sm font-medium">{m.offers()}</h2>
			<Button
				variant="outline"
				size="sm"
				onclick={() =>
					draft.offers.push({
						supplier: '',
						brand: '',
						link: '',
						price: 0,
						perLot: 1,
						reference: draft.offers.length === 0
					})}
			>
				<PlusIcon />{m.offer_add()}
			</Button>
		</div>
		{#each draft.offers as offer, index (index)}
			<div class="flex flex-col gap-3 rounded-lg border p-3">
				<div class="flex h-8 items-center">
					{#if offer.reference}
						<Badge variant="success">{m.offer_reference()}</Badge>
					{:else}
						<Button
							variant="ghost"
							size="sm"
							class="-ml-2"
							onclick={() => draft.offers.forEach((other) => (other.reference = other === offer))}
						>
							{m.offer_make_reference()}
						</Button>
					{/if}
				</div>
				<div class="grid grid-cols-2 gap-3">
					<Field.Field>
						<Field.Label for={`offer-supplier-${index}`}>{m.offer_supplier()}</Field.Label>
						<CreatableCombobox
							id={`offer-supplier-${index}`}
							bind:value={offer.supplier}
							options={suppliers.map((supplier) => supplier.name)}
							placeholder={m.offer_supplier_choose()}
							oncreate={(name: string) =>
								suppliers.push({ name, site: '', email: '', phone: '', note: '' })}
						/>
					</Field.Field>
					{#if withLot}
						<Field.Field>
							<Field.Label for={`offer-brand-${index}`}>{m.offer_brand()}</Field.Label>
							<Input id={`offer-brand-${index}`} bind:value={offer.brand} />
						</Field.Field>
					{/if}
				</div>
				<div class="grid grid-cols-[1fr_1fr_auto] items-end gap-3">
					<Field.Field>
						<Field.Label for={`offer-price-${index}`}>
							{withLot ? m.offer_lot_price() : m.filament_price()}
						</Field.Label>
						<QuantityInput
							id={`offer-price-${index}`}
							value={String(offer.price)}
							units={[
								{
									label: withLot ? m.unit_excluding_vat() : m.unit_excluding_vat_kilogram(),
									factor: 1
								}
							]}
						/>
					</Field.Field>
					{#if withLot}
						<Field.Field>
							<Field.Label for={`offer-lot-${index}`}>{m.offer_per_lot()}</Field.Label>
							<QuantityInput
								id={`offer-lot-${index}`}
								value={String(offer.perLot ?? 1)}
								units={[{ label: m.unit_piece(), factor: 1 }]}
							/>
						</Field.Field>
					{:else}
						<div></div>
					{/if}
					<Button
						variant="ghost"
						size="icon"
						class="hover:text-destructive"
						aria-label={m.offer_remove()}
						onclick={() => draft.offers.splice(index, 1)}
					>
						<Trash2Icon />
					</Button>
				</div>
				<Field.Field>
					<Field.Label for={`offer-link-${index}`}>{m.offer_link()}</Field.Label>
					<div class="flex gap-2">
						<Input id={`offer-link-${index}`} type="url" bind:value={offer.link} />
						<Button variant="outline" size="icon" aria-label={m.offer_open()}>
							<ExternalLinkIcon />
						</Button>
					</div>
				</Field.Field>
			</div>
		{:else}
			<p class="rounded-lg border border-dashed p-4 text-center text-sm text-muted-foreground">
				{m.offer_none()}
			</p>
		{/each}
	</section>
{/snippet}

<Dialog.Root
	open={editor?.kind === 'materials'}
	onOpenChange={(isOpen) => !isOpen && (editor = null)}
>
	<Dialog.Content class="max-h-[90vh] overflow-y-auto sm:max-w-xl">
		<Dialog.Header>
			<Dialog.Title>{editor?.editing ? m.material_edit() : m.material_add()}</Dialog.Title>
			<Dialog.Description>{m.material_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<div class="grid grid-cols-2 gap-4">
				<Field.Field>
					<Field.Label for="material-name">{m.material_name()}</Field.Label>
					<Input id="material-name" value="Douille E14" />
				</Field.Field>
				<Field.Field>
					<Field.Label for="material-category">{m.material_category()}</Field.Label>
					<CreatableCombobox
						id="material-category"
						bind:value={draft.category}
						options={categories}
						placeholder={m.material_category_choose()}
						oncreate={(name: string) => categories.push(name)}
					/>
				</Field.Field>
			</div>
			{@render offerList(true)}
		</Field.Group>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={() => save(m.material_saved())}>{m.save()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root
	open={editor?.kind === 'filaments'}
	onOpenChange={(isOpen) => !isOpen && (editor = null)}
>
	<Dialog.Content class="max-h-[90vh] overflow-y-auto sm:max-w-xl">
		<Dialog.Header>
			<Dialog.Title>{editor?.editing ? m.filament_edit() : m.filament_add()}</Dialog.Title>
			<Dialog.Description>{m.filament_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<div class="grid grid-cols-3 gap-4">
				<Field.Field>
					<Field.Label for="filament-brand">{m.filament_brand()}</Field.Label>
					<Input id="filament-brand" value="Elegoo" />
				</Field.Field>
				<Field.Field>
					<Field.Label for="filament-type">{m.filament_type()}</Field.Label>
					<Input id="filament-type" value="PLA Matte" />
				</Field.Field>
				<Field.Field>
					<Field.Label for="filament-color">{m.filament_color()}</Field.Label>
					<Input id="filament-color" value="Café" />
				</Field.Field>
			</div>
			{@render offerList(false)}
		</Field.Group>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={() => save(m.filament_saved())}>{m.save()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root
	open={editor?.kind === 'suppliers'}
	onOpenChange={(isOpen) => !isOpen && (editor = null)}
>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{editor?.editing ? m.supplier_edit() : m.supplier_add()}</Dialog.Title>
			<Dialog.Description>{m.supplier_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<div class="grid grid-cols-2 gap-4">
				<Field.Field>
					<Field.Label for="supplier-name">{m.supplier_name()}</Field.Label>
					<Input id="supplier-name" value="Leroy Merlin" />
				</Field.Field>
				<Field.Field>
					<Field.Label for="supplier-site">{m.supplier_site()}</Field.Label>
					<Input id="supplier-site" type="url" value="https://www.leroymerlin.fr" />
				</Field.Field>
			</div>
			<div class="grid grid-cols-2 gap-4">
				<Field.Field>
					<Field.Label for="supplier-email">{m.supplier_email()}</Field.Label>
					<Input id="supplier-email" type="email" />
				</Field.Field>
				<Field.Field>
					<Field.Label for="supplier-phone">{m.supplier_phone()}</Field.Label>
					<Input id="supplier-phone" type="tel" value="02 97 00 00 00" />
				</Field.Field>
			</div>
			<Field.Field>
				<Field.Label for="supplier-note">{m.supplier_note()}</Field.Label>
				<Textarea id="supplier-note" value="Magasin de Lanester" />
			</Field.Field>
		</Field.Group>
		<Dialog.Footer>
			<Dialog.Close>
				{#snippet child({ props })}
					<Button variant="outline" {...props}>{m.cancel()}</Button>
				{/snippet}
			</Dialog.Close>
			<ActionButton action={() => save(m.supplier_saved())}>{m.save()}</ActionButton>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>

<DeleteDialog
	bind:open={deleting}
	title={deletion?.title ?? ''}
	description={deletion?.description ?? ''}
	alsoDeleted={deletion?.alsoDeleted}
	action={remove}
/>
