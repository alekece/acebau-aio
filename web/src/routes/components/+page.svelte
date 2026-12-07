<script lang="ts">
	import DownloadIcon from '@lucide/svelte/icons/download';
	import EyeIcon from '@lucide/svelte/icons/eye';
	import ExternalLinkIcon from '@lucide/svelte/icons/external-link';
	import FileBoxIcon from '@lucide/svelte/icons/file-box';
	import RotateCwIcon from '@lucide/svelte/icons/rotate-cw';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import { toast } from 'svelte-sonner';

	import ActionButton from '#lib/components/ActionButton.svelte';
	import ContactInput from '#lib/components/ContactInput.svelte';
	import CreatableCombobox from '#lib/components/CreatableCombobox.svelte';
	import DeleteDialog from '#lib/components/DeleteDialog.svelte';
	import DetailSheet from '#lib/components/DetailSheet.svelte';
	import HintedLabel from '#lib/components/HintedLabel.svelte';
	import QualityRating from '#lib/components/QualityRating.svelte';
	import QuantityInput from '#lib/components/QuantityInput.svelte';
	import RowActions from '#lib/components/RowActions.svelte';
	import SearchInput from '#lib/components/SearchInput.svelte';
	import SortableHead from '#lib/components/SortableHead.svelte';
	import TablePagination from '#lib/components/TablePagination.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Select from '#lib/components/ui/select/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { TableView } from '#lib/table-view.svelte.js';

	type Tab = 'pieces' | 'materials' | 'filaments' | 'suppliers';
	type Editor = Tab | 'profile' | 'offer' | 'version';
	type Offer = {
		supplier: string;
		brand?: string;
		link: string;
		price: number;
		perLot?: number;
	};

	// Example data to validate the style; the real screen reads it from the API, which also calculates every price
	// and picks each piece's best profile. The best price is the cheapest offer.
	const pieces = $state([
		{
			reference: 'ONDRA-SOCLE-L',
			description: '',
			versions: [{ number: 1, file: 'socle-l.3mf', size: '3,2 Mo', added: '20/01/2026' }],
			current: 1,
			best: { minutes: 131, grams: 118 },
			profiles: [
				{ model: 'Bambu Lab P1S', nozzle: 0.4, minutes: 131, grams: 118, perPlate: 1, quality: 5 }
			]
		},
		{
			reference: 'ONDRA-SOCLE-M',
			description: 'Base lestée de la lampe Ondra, qui cache le câble.',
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
			reference: 'ONDRA-COUVERCLE-M',
			description: '',
			versions: [{ number: 1, file: 'couvercle.3mf', size: '0,8 Mo', added: '15/08/2025' }],
			current: 1,
			best: { minutes: 24, grams: 10 },
			profiles: [
				{ model: 'Bambu Lab P1S', nozzle: 0.4, minutes: 24, grams: 10, perPlate: 6, quality: 4 }
			]
		},
		{
			reference: 'ONDRA-ABAT-JOUR-M',
			description: '',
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
			reference: 'ONDRA-CACHE-DOUILLE',
			description: '',
			versions: [{ number: 1, file: 'cache-douille.3mf', size: '0,6 Mo', added: '15/08/2025' }],
			current: 1,
			best: null,
			profiles: []
		}
	]);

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

	const materials: {
		name: string;
		category: string;
		description: string;
		unit: Unit;
		unitPrice: number;
		offers: Offer[];
	}[] = [
		{
			name: 'Monture électrique Strala',
			unit: 'piece',
			category: 'Électrique',
			description: '',
			unitPrice: 5,
			offers: [{ supplier: 'Ikea', brand: 'Ikea', link: 'ikea.com', price: 5, perLot: 1 }]
		},
		{
			name: 'Douille E14',
			unit: 'piece',
			category: 'Électrique',
			description:
				'Douille à vis en thermoplastique blanc, pour les ampoules LED E14 des lampes Ondra.',
			unitPrice: 1.99,
			offers: [
				{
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
			unit: 'piece',
			category: 'Électrique',
			description: '',
			unitPrice: 0.199,
			offers: [
				{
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
			unit: 'piece',
			category: 'Emballage expédition',
			description: '',
			unitPrice: 0.45,
			offers: [{ supplier: 'Packhelp', link: 'packhelp.fr', price: 45, perLot: 100 }]
		},
		{
			name: 'Câble textile 2×0,75 mm²',
			category: 'Électrique',
			unit: 'metre',
			description: 'Câble rond gainé de tissu, coloris lin.',
			unitPrice: 1.29,
			offers: [
				{ supplier: 'Amazon', brand: 'Girard Sudron', link: 'amazon.fr', price: 12.9, perLot: 10 }
			]
		},
		// Enough screws to fill several pages.
		...[6, 8, 10, 12, 16, 20].flatMap((length) =>
			['M2', 'M2.5', 'M3', 'M4', 'M5', 'M6'].map((size, index) => ({
				name: `Vis tête fraisée ${size}×${length}`,
				category: 'Quincaillerie',
				description: '',
				unit: 'piece' as const,
				unitPrice: 0.04 + index * 0.01 + length / 1000,
				offers: [
					{
						supplier: 'Amazon',
						brand: 'Bossard',
						link: 'amazon.fr',
						price: (0.04 + index * 0.01 + length / 1000) * 100,
						perLot: 100
					}
				]
			}))
		)
	];

	const filaments: {
		brand: string;
		type: string;
		color: string;
		// The filament's own colour, stored with it, not a colour of the interface.
		swatch: string;
		description: string;
		price: number;
		offers: Offer[];
	}[] = [
		{
			brand: 'Elegoo',
			type: 'PLA Matte',
			color: 'Café',
			swatch: 'rgb(111 78 55)',
			description: '',
			price: 14.39,
			offers: [
				{ supplier: 'Elegoo', link: 'eu.elegoo.com', price: 14.39 },
				{ supplier: 'Amazon', link: 'amazon.fr', price: 16.99 }
			]
		},
		{
			brand: 'Elegoo',
			type: 'PLA Matte',
			color: 'Blé',
			swatch: 'rgb(222 196 140)',
			description: '',
			price: 14.39,
			offers: [{ supplier: 'Elegoo', link: 'eu.elegoo.com', price: 14.39 }]
		},
		{
			brand: 'Sunlu',
			type: 'PLA Silk',
			color: 'Or',
			swatch: 'rgb(212 175 55)',
			description: '',
			price: 21.99,
			offers: [{ supplier: 'Amazon', link: 'amazon.fr', price: 21.99 }]
		},
		{
			brand: 'Francofil',
			type: 'PLA Eco',
			color: 'Lin',
			swatch: 'rgb(238 228 208)',
			description: '',
			price: 39.99,
			offers: [{ supplier: 'Amazon', link: 'amazon.fr', price: 39.99 }]
		}
	];

	const models = ['Bambu Lab P1S', 'Creality K2 Plus', 'Prusa MK3S+'];

	type Unit = 'piece' | 'metre' | 'gram';

	/** How a material is counted, and the units a quantity of it can be entered in. */
	const units: Record<
		Unit,
		{ label: () => string; per: () => string; entries: () => { label: string; factor: number }[] }
	> = {
		piece: {
			label: m.material_unit_piece,
			per: m.per_piece,
			entries: () => [{ label: m.unit_piece(), factor: 1 }]
		},
		metre: {
			label: m.material_unit_metre,
			per: m.per_metre,
			entries: () => [
				{ label: 'm', factor: 1000 },
				{ label: 'cm', factor: 10 },
				{ label: 'mm', factor: 1 }
			]
		},
		gram: {
			label: m.material_unit_gram,
			per: m.per_gram,
			entries: () => [
				{ label: 'g', factor: 1 },
				{ label: 'kg', factor: 1000 }
			]
		}
	};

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
	let detail = $state<
		| { kind: 'piece'; piece: (typeof pieces)[number] }
		| { kind: 'material'; material: (typeof materials)[number] }
		| { kind: 'filament'; filament: (typeof filaments)[number] }
		| null
	>(null);
	let version = $state('');
	let previewing = $state(false);
	let profileVersion = $state(1);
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
		quality: 4,
		supplier: 'Leroy Merlin',
		email: '',
		phone: '02 97 00 00 00',
		swatch: '',
		unit: 'piece'
	});

	const views = {
		pieces: new TableView(() => pieces, {
			reference: (piece) => piece.reference,
			version: (piece) => piece.current,
			profiles: (piece) => piece.profiles.length,
			time: (piece) => piece.best?.minutes ?? Infinity,
			filament: (piece) => piece.best?.grams ?? Infinity
		}),
		materials: new TableView(() => materials, {
			name: (material) => material.name,
			category: (material) => material.category,
			price: (material) => material.unitPrice,
			offers: (material) => material.offers.length
		}),
		filaments: new TableView(() => filaments, {
			brand: (filament) => filament.brand,
			type: (filament) => filament.type,
			color: (filament) => filament.color,
			price: (filament) => filament.price,
			offers: (filament) => filament.offers.length
		}),
		suppliers: new TableView(() => suppliers, {
			name: (supplier) => supplier.name,
			site: (supplier) => supplier.site,
			email: (supplier) => supplier.email,
			phone: (supplier) => supplier.phone,
			note: (supplier) => supplier.note
		})
	};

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

	function filamentName(filament: (typeof filaments)[number]) {
		return `${filament.brand} ${filament.type} ${filament.color}`;
	}

	function openPiece(piece: (typeof pieces)[number]) {
		detail = { kind: 'piece', piece };
		version = String(piece.current);
	}

	function addProfile(version: number) {
		profileVersion = version;
		add('profile');
	}

	function edit(kind: Editor) {
		editor = { kind, editing: true };
	}

	function add(kind: Editor) {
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
			...filaments.filter((filament) => supplies(filament.offers)).map(filamentName)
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
			<div class="flex items-center gap-2">
				<SearchInput bind:value={views[tab].search} />
				<Button onclick={() => add(tab)}><PlusIcon />{addLabels[tab]()}</Button>
			</div>
		</div>

		<Tabs.Content value="pieces" class="mt-4">
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<SortableHead view={views.pieces} column="reference" label={m.piece_reference()} />
							<SortableHead
								view={views.pieces}
								column="version"
								label={m.piece_version()}
								class="w-28"
							/>
							<SortableHead
								view={views.pieces}
								column="profiles"
								label={m.piece_profiles()}
								class="w-24"
								end
							/>
							<SortableHead
								view={views.pieces}
								column="time"
								label={m.piece_best_time()}
								class="w-28"
								end
							/>
							<SortableHead
								view={views.pieces}
								column="filament"
								label={m.piece_filament()}
								class="w-28"
								end
							/>
							<Table.Head class="w-32"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.pieces.rows as piece (piece.reference)}
							<Table.Row class="cursor-pointer" onclick={() => openPiece(piece)}>
								<Table.Cell>
									<Button
										variant="link"
										class="h-auto p-0 font-medium text-foreground hover:no-underline"
										onclick={() => openPiece(piece)}
									>
										{piece.reference}
									</Button>
								</Table.Cell>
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
										warning={piece.profiles.length
											? undefined
											: {
													label: m.piece_no_profile_short(),
													onclick: () => addProfile(piece.current)
												}}
										onedit={() => edit('pieces')}
										ondelete={() =>
											askDeletion({
												title: m.delete_title({ name: piece.reference }),
												description: m.piece_delete_description(),
												done: m.piece_deleted()
											})}
									/>
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination view={views.pieces} />
			</div>
		</Tabs.Content>

		<Tabs.Content value="materials" class="mt-4">
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<SortableHead view={views.materials} column="name" label={m.material_name()} />
							<SortableHead
								view={views.materials}
								column="category"
								label={m.material_category()}
								class="w-48"
							/>
							<SortableHead
								view={views.materials}
								column="price"
								label={m.material_best_price()}
								class="w-40"
								end
							/>
							<SortableHead
								view={views.materials}
								column="offers"
								label={m.offers()}
								class="w-28"
								end
							/>
							<Table.Head class="w-32"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.materials.rows as material (material.name)}
							<Table.Row
								class="cursor-pointer"
								onclick={() => (detail = { kind: 'material', material })}
							>
								<Table.Cell>
									<Button
										variant="link"
										class="h-auto p-0 font-medium text-foreground hover:no-underline"
										onclick={() => (detail = { kind: 'material', material })}
									>
										{material.name}
									</Button>
								</Table.Cell>
								<Table.Cell><Badge variant="outline">{material.category}</Badge></Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{preciseEuro.format(material.unitPrice)}{units[material.unit].per()}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">{material.offers.length}</Table.Cell>
								<Table.Cell onclick={(event: MouseEvent) => event.stopPropagation()}>
									<RowActions
										onedit={() => edit('materials')}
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
				<TablePagination view={views.materials} />
			</div>
		</Tabs.Content>

		<Tabs.Content value="filaments" class="mt-4">
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<SortableHead view={views.filaments} column="brand" label={m.filament_brand()} />
							<SortableHead view={views.filaments} column="type" label={m.filament_type()} />
							<SortableHead view={views.filaments} column="color" label={m.filament_color()} />
							<SortableHead
								view={views.filaments}
								column="price"
								label={m.filament_best_price()}
								class="w-40"
								end
							/>
							<SortableHead
								view={views.filaments}
								column="offers"
								label={m.offers()}
								class="w-28"
								end
							/>
							<Table.Head class="w-32"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.filaments.rows as filament (filamentName(filament))}
							<Table.Row
								class="cursor-pointer"
								onclick={() => (detail = { kind: 'filament', filament })}
							>
								<Table.Cell>{filament.brand}</Table.Cell>
								<Table.Cell>{filament.type}</Table.Cell>
								<Table.Cell class="font-medium">
									<span class="flex items-center gap-2">
										<span
											class="size-3 shrink-0 rounded-full border"
											style:background-color={filament.swatch}
										></span>
										<Button
											variant="link"
											class="h-auto p-0 font-medium text-foreground hover:no-underline"
											onclick={() => (detail = { kind: 'filament', filament })}
										>
											{filament.color}
										</Button>
									</span>
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{euro.format(filament.price)}{m.per_kilogram()}
								</Table.Cell>
								<Table.Cell class="text-right tabular-nums">{filament.offers.length}</Table.Cell>
								<Table.Cell onclick={(event: MouseEvent) => event.stopPropagation()}>
									<RowActions
										onedit={() => edit('filaments')}
										ondelete={() =>
											askDeletion({
												title: m.delete_title({ name: filamentName(filament) }),
												description: m.filament_delete_description(),
												done: m.filament_deleted()
											})}
									/>
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
				<TablePagination view={views.filaments} />
			</div>
		</Tabs.Content>

		<Tabs.Content value="suppliers" class="mt-4">
			<div class="rounded-lg border">
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<SortableHead view={views.suppliers} column="name" label={m.supplier_name()} />
							<SortableHead view={views.suppliers} column="site" label={m.supplier_site()} />
							<SortableHead view={views.suppliers} column="email" label={m.supplier_email()} />
							<SortableHead view={views.suppliers} column="phone" label={m.supplier_phone()} />
							<SortableHead view={views.suppliers} column="note" label={m.supplier_note()} />
							<Table.Head class="w-32"><span class="sr-only">{m.row_actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each views.suppliers.rows as supplier (supplier.name)}
							<Table.Row>
								<Table.Cell class="font-medium">{supplier.name}</Table.Cell>
								<Table.Cell class="max-w-48 truncate">{supplier.site || '—'}</Table.Cell>
								<Table.Cell class="max-w-56 truncate">{supplier.email || '—'}</Table.Cell>
								<Table.Cell class="tabular-nums">{supplier.phone || '—'}</Table.Cell>
								<Table.Cell class="max-w-64 truncate">{supplier.note || '—'}</Table.Cell>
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
				<TablePagination view={views.suppliers} />
			</div>
		</Tabs.Content>
	</Tabs.Root>

	<p class="text-xs text-muted-foreground">{m.example_data()}</p>
</main>

{#snippet describe(text: string)}
	{#if text}
		<section class="flex flex-col gap-1">
			<h2 class="text-sm font-medium">{m.description()}</h2>
			<p class="text-sm whitespace-pre-line text-muted-foreground">{text}</p>
		</section>
	{/if}
{/snippet}

{#snippet sectionTitle(title: string, action: string, onclick: () => void)}
	<div class="flex items-center justify-between gap-4">
		<h2 class="text-sm font-medium">{title}</h2>
		<Button variant="outline" size="sm" {onclick}><PlusIcon />{action}</Button>
	</div>
{/snippet}

{#snippet offerTable(offers: Offer[], withLot: boolean)}
	{#if offers.length}
		<div class="rounded-lg border">
			<Table.Root>
				<Table.Header>
					<Table.Row>
						<Table.Head>{m.offer_supplier()}</Table.Head>
						{#if withLot}
							<Table.Head>{m.offer_brand()}</Table.Head>
							<Table.Head class="text-right">{m.offer_lot_price()}</Table.Head>
							<Table.Head class="text-right">{m.offer_per_lot()}</Table.Head>
						{:else}
							<Table.Head class="text-right">{m.filament_price()}</Table.Head>
						{/if}
						<Table.Head class="w-40"><span class="sr-only">{m.row_actions()}</span></Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each offers as offer (offer.supplier)}
						<Table.Row>
							<Table.Cell class="font-medium">{offer.supplier}</Table.Cell>
							{#if withLot}
								<Table.Cell>{offer.brand || '—'}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">{euro.format(offer.price)}</Table.Cell>
								<Table.Cell class="text-right tabular-nums">
									{offer.perLot}
									{detail?.kind === 'material'
										? units[detail.material.unit].entries()[0].label
										: ''}
								</Table.Cell>
							{:else}
								<Table.Cell class="text-right tabular-nums">
									{euro.format(offer.price)}{m.per_kilogram()}
								</Table.Cell>
							{/if}
							<Table.Cell>
								<div class="flex justify-end gap-1">
									<Button
										variant="ghost"
										size="icon-sm"
										href={`https://${offer.link}`}
										target="_blank"
										rel="noreferrer"
										aria-label={m.offer_open()}
									>
										<ExternalLinkIcon />
									</Button>
									<RowActions
										onedit={() => edit('offer')}
										ondelete={() =>
											askDeletion({
												title: m.offer_delete_title({ supplier: offer.supplier }),
												description: m.offer_delete_description(),
												done: m.offer_deleted()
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
			{m.offer_none()}
		</p>
	{/if}
{/snippet}

<DetailSheet
	open={detail?.kind === 'piece'}
	title={detail?.kind === 'piece' ? detail.piece.reference : ''}
	onclose={() => (detail = null)}
>
	{#if detail?.kind === 'piece'}
		{@const piece = detail.piece}
		{@render describe(piece.description)}
		{@const shown = piece.versions.find((item) => String(item.number) === version)}
		<section class="flex flex-col gap-3">
			<div class="flex items-center gap-3">
				<h2 class="text-sm font-medium">{m.piece_version()}</h2>
				<Select.Root
					type="single"
					value={version}
					onValueChange={(chosen: string) => {
						version = chosen;
						piece.current = Number(chosen);
						toast.success(m.piece_version_made_current({ version: `v${chosen}` }));
					}}
				>
					<Select.Trigger class="w-32">v{version}</Select.Trigger>
					<Select.Content>
						{#each piece.versions.toReversed() as item (item.number)}
							<Select.Item value={String(item.number)} label={`v${item.number}`} />
						{/each}
					</Select.Content>
				</Select.Root>
				<Button variant="outline" size="sm" class="ml-auto" onclick={() => add('version')}>
					<PlusIcon />{m.piece_version_add()}
				</Button>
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
			{/if}
		</section>

		<section class="flex flex-col gap-3">
			{@render sectionTitle(m.piece_profiles(), m.profile_add(), () => addProfile(piece.current))}
			{#if piece.profiles.length}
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
								<Table.Head class="w-32"><span class="sr-only">{m.row_actions()}</span></Table.Head>
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each piece.profiles as profile (`${profile.model}${profile.nozzle}`)}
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
											onedit={() => {
												profileVersion = piece.current;
												edit('profile');
											}}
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
				<p class="rounded-lg border border-dashed p-6 text-center text-sm text-muted-foreground">
					{m.piece_no_profile()}
				</p>
			{/if}
		</section>
	{/if}
</DetailSheet>

<DetailSheet
	open={detail?.kind === 'material'}
	title={detail?.kind === 'material' ? detail.material.name : ''}
	badge={detail?.kind === 'material' ? detail.material.category : undefined}
	onclose={() => (detail = null)}
>
	{#if detail?.kind === 'material'}
		{@render describe(detail.material.description)}
		<section class="flex flex-col gap-3">
			{@render sectionTitle(m.offers(), m.offer_add(), () => add('offer'))}
			{@render offerTable(detail.material.offers, true)}
		</section>
	{/if}
</DetailSheet>

<DetailSheet
	open={detail?.kind === 'filament'}
	title={detail?.kind === 'filament' ? filamentName(detail.filament) : ''}
	swatch={detail?.kind === 'filament' ? detail.filament.swatch : undefined}
	onclose={() => (detail = null)}
>
	{#if detail?.kind === 'filament'}
		{@render describe(detail.filament.description)}
		<section class="flex flex-col gap-3">
			{@render sectionTitle(m.offers(), m.offer_add(), () => add('offer'))}
			{@render offerTable(detail.filament.offers, false)}
		</section>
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

<Dialog.Root open={editor?.kind === 'pieces'} onOpenChange={(isOpen) => !isOpen && (editor = null)}>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{editor?.editing ? m.piece_edit() : m.piece_add()}</Dialog.Title>
			<Dialog.Description>{m.piece_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<Field.Field>
				<HintedLabel
					for="piece-reference"
					required
					label={m.piece_reference()}
					hint={m.piece_reference_hint()}
				/>
				<Input id="piece-reference" required value="ONDRA-SOCLE-M" />
			</Field.Field>
			<Field.Field>
				<HintedLabel
					for="piece-file"
					required={!editor?.editing}
					label={m.piece_file()}
					hint={editor?.editing ? m.piece_file_replace_hint() : m.piece_file_hint()}
				/>
				<Input id="piece-file" required={!editor?.editing} type="file" accept=".3mf" />
			</Field.Field>
			<Field.Field>
				<Field.Label for="piece-description">{m.description()}</Field.Label>
				<Textarea
					id="piece-description"
					value="Base lestée de la lampe Ondra, qui cache le câble."
				/>
			</Field.Field>
		</Field.Group>
		{@render footer(m.piece_saved())}
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root
	open={editor?.kind === 'version'}
	onOpenChange={(isOpen) => !isOpen && (editor = null)}
>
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
				<Input id="version-file" required type="file" accept=".3mf" />
			</Field.Field>
			<Field.Field orientation="horizontal">
				<Checkbox id="version-profiles" checked />
				<Field.Label for="version-profiles">{m.piece_version_copy_profiles()}</Field.Label>
			</Field.Field>
		</Field.Group>
		{@render footer(m.piece_version_saved())}
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root
	open={editor?.kind === 'profile'}
	onOpenChange={(isOpen) => !isOpen && (editor = null)}
>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title class="flex items-center gap-2">
				{editor?.editing ? m.profile_edit() : m.profile_add()}
				<Badge variant="secondary">v{profileVersion}</Badge>
			</Dialog.Title>
			<Dialog.Description>{m.profile_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<div class="grid grid-cols-2 gap-4">
				<Field.Field>
					<Field.Label for="profile-model" required>{m.profile_model()}</Field.Label>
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
					<Field.Label for="profile-nozzle" required>{m.machine_nozzle()}</Field.Label>
					<QuantityInput
						id="profile-nozzle"
						required
						value="0.4"
						units={[{ label: 'mm', factor: 1 }]}
					/>
				</Field.Field>
			</div>
			<div class="grid grid-cols-2 gap-4">
				<Field.Field>
					<Field.Label for="profile-time" required>{m.profile_time()}</Field.Label>
					<QuantityInput
						id="profile-time"
						required
						value="84"
						units={[
							{ label: m.unit_minute(), factor: 1 },
							{ label: m.unit_hour(), factor: 60 }
						]}
					/>
				</Field.Field>
				<Field.Field>
					<Field.Label for="profile-grams" required>{m.piece_filament()}</Field.Label>
					<QuantityInput
						id="profile-grams"
						required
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
						required
						label={m.profile_per_plate()}
						hint={m.profile_per_plate_hint()}
					/>
					<QuantityInput
						id="profile-per-plate"
						required
						value="1"
						units={[{ label: m.unit_piece(), factor: 1 }]}
					/>
				</Field.Field>
				<Field.Field>
					<HintedLabel
						for="profile-quality"
						required
						label={m.profile_quality()}
						hint={m.profile_quality_hint()}
					/>
					<QualityRating id="profile-quality" editable bind:value={draft.quality} />
				</Field.Field>
			</div>
		</Field.Group>
		{@render footer(m.profile_saved())}
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root
	open={editor?.kind === 'materials'}
	onOpenChange={(isOpen) => !isOpen && (editor = null)}
>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{editor?.editing ? m.material_edit() : m.material_add()}</Dialog.Title>
			<Dialog.Description>{m.material_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<Field.Field>
				<Field.Label for="material-name" required>{m.material_name()}</Field.Label>
				<Input id="material-name" required value="Douille E14" />
			</Field.Field>
			<Field.Field>
				<Field.Label for="material-category" required>{m.material_category()}</Field.Label>
				<CreatableCombobox
					id="material-category"
					bind:value={draft.category}
					options={categories}
					placeholder={m.material_category_choose()}
					oncreate={(name: string) => categories.push(name)}
				/>
			</Field.Field>
			<Field.Field>
				<HintedLabel
					for="material-unit"
					required
					label={m.material_unit()}
					hint={m.material_unit_hint()}
				/>
				<Select.Root type="single" bind:value={draft.unit}>
					<Select.Trigger id="material-unit" class="w-full">
						{units[draft.unit as Unit].label()}
					</Select.Trigger>
					<Select.Content>
						{#each Object.entries(units) as [key, unit] (key)}
							<Select.Item value={key} label={unit.label()} />
						{/each}
					</Select.Content>
				</Select.Root>
			</Field.Field>
			<Field.Field>
				<Field.Label for="material-description">{m.description()}</Field.Label>
				<Textarea
					id="material-description"
					value="Douille à vis en thermoplastique blanc, pour les ampoules LED E14 des lampes Ondra."
				/>
			</Field.Field>
		</Field.Group>
		{@render footer(m.material_saved())}
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root
	open={editor?.kind === 'filaments'}
	onOpenChange={(isOpen) => !isOpen && (editor = null)}
>
	<Dialog.Content class="sm:max-w-md">
		<Dialog.Header>
			<Dialog.Title>{editor?.editing ? m.filament_edit() : m.filament_add()}</Dialog.Title>
			<Dialog.Description>{m.filament_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<Field.Field>
				<Field.Label for="filament-brand" required>{m.filament_brand()}</Field.Label>
				<Input id="filament-brand" required value="Elegoo" />
			</Field.Field>
			<Field.Field>
				<Field.Label for="filament-type" required>{m.filament_type()}</Field.Label>
				<Input id="filament-type" required value="PLA Matte" />
			</Field.Field>
			<Field.Field>
				<Field.Label for="filament-color" required>{m.filament_color()}</Field.Label>
				<div class="flex gap-2">
					<Input id="filament-color" required value="Café" />
					<Input
						type="color"
						class="w-12 shrink-0 cursor-pointer p-1"
						aria-label={m.filament_swatch()}
						bind:value={draft.swatch}
					/>
				</div>
			</Field.Field>
			<Field.Field>
				<Field.Label for="filament-description">{m.description()}</Field.Label>
				<Textarea id="filament-description" value="" />
			</Field.Field>
		</Field.Group>
		{@render footer(m.filament_saved())}
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root open={editor?.kind === 'offer'} onOpenChange={(isOpen) => !isOpen && (editor = null)}>
	<Dialog.Content class="sm:max-w-md">
		{@const withLot = detail?.kind === 'material'}
		<Dialog.Header>
			<Dialog.Title>{editor?.editing ? m.offer_edit() : m.offer_add()}</Dialog.Title>
			<Dialog.Description>{m.offer_add_description()}</Dialog.Description>
		</Dialog.Header>
		<Field.Group>
			<div class="grid grid-cols-2 gap-4">
				<Field.Field>
					<Field.Label for="offer-supplier" required>{m.offer_supplier()}</Field.Label>
					<CreatableCombobox
						id="offer-supplier"
						bind:value={draft.supplier}
						options={suppliers.map((supplier) => supplier.name)}
						placeholder={m.offer_supplier_choose()}
						oncreate={(name: string) =>
							suppliers.push({ name, site: '', email: '', phone: '', note: '' })}
					/>
				</Field.Field>
				{#if withLot}
					<Field.Field>
						<Field.Label for="offer-brand">{m.offer_brand()}</Field.Label>
						<Input id="offer-brand" value="Lexman" />
					</Field.Field>
				{/if}
			</div>
			<div class="grid grid-cols-2 gap-4">
				<Field.Field>
					<Field.Label for="offer-price" required>
						{withLot ? m.offer_lot_price() : m.filament_price()}
					</Field.Label>
					<QuantityInput
						id="offer-price"
						required
						value={withLot ? '1.99' : '14.39'}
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
						<Field.Label for="offer-lot" required>{m.offer_per_lot()}</Field.Label>
						<QuantityInput
							id="offer-lot"
							required
							value="1"
							units={units[detail?.kind === 'material' ? detail.material.unit : 'piece'].entries()}
						/>
					</Field.Field>
				{/if}
			</div>
			<Field.Field>
				<Field.Label for="offer-link">{m.offer_link()}</Field.Label>
				<Input id="offer-link" type="url" value="https://www.leroymerlin.fr/produits/douille-e14" />
			</Field.Field>
		</Field.Group>
		{@render footer(m.offer_saved())}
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
			<Field.Field>
				<Field.Label for="supplier-name" required>{m.supplier_name()}</Field.Label>
				<Input id="supplier-name" required value="Leroy Merlin" />
			</Field.Field>
			<Field.Field>
				<Field.Label for="supplier-site">{m.supplier_site()}</Field.Label>
				<Input id="supplier-site" type="url" value="https://www.leroymerlin.fr" />
			</Field.Field>
			<Field.Field>
				<Field.Label for="supplier-email">{m.supplier_email()}</Field.Label>
				<ContactInput id="supplier-email" kind="email" bind:value={draft.email} />
			</Field.Field>
			<Field.Field>
				<Field.Label for="supplier-phone">{m.supplier_phone()}</Field.Label>
				<ContactInput id="supplier-phone" kind="phone" bind:value={draft.phone} />
			</Field.Field>
			<Field.Field>
				<Field.Label for="supplier-note">{m.supplier_note()}</Field.Label>
				<Textarea id="supplier-note" value="Magasin de Lanester" />
			</Field.Field>
		</Field.Group>
		{@render footer(m.supplier_saved())}
	</Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={previewing}>
	<Dialog.Content class="sm:max-w-3xl">
		<Dialog.Header>
			<Dialog.Title>
				{detail?.kind === 'piece' ? `${detail.piece.reference} · v${version}` : ''}
			</Dialog.Title>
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
	alsoDeleted={deletion?.alsoDeleted}
	action={remove}
/>
