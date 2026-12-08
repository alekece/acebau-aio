import { m } from '#lib/paraglide/messages.js';

// Example data to validate the style; the real screen reads it from the API, which also calculates every price and
// picks each piece's best profile. Quantities are exact decimal strings, as the API sends them.

export type Kind = 'pieces' | 'materials' | 'filaments' | 'suppliers';

export type Profile = {
	model: string;
	nozzle: string;
	minutes: string;
	grams: string;
	perPlate: string;
	quality: number;
};

/** A version of a piece's 3D model, with the profiles it prints with. */
export type PieceVersion = {
	number: number;
	file: string;
	size: string;
	added: string;
	profiles: Profile[];
};

export type Piece = {
	reference: string;
	description: string;
	versions: PieceVersion[];
	current: number;
};

export type Offer = {
	supplier: string;
	brand: string;
	price: string;
	perLot: string;
	link: string;
};

export type Unit = 'piece' | 'metre' | 'gram';

export type Material = {
	name: string;
	category: string;
	unit: Unit;
	description: string;
	unitPrice: number;
	offers: Offer[];
};

export type Filament = {
	brand: string;
	type: string;
	color: string;
	/** The filament's own colour, stored with it, not a colour of the interface. */
	swatch: string;
	description: string;
	price: number;
	offers: Offer[];
};

export type Supplier = { name: string; site: string; email: string; phone: string; note: string };

export type Item = Piece | Material | Filament | Supplier;

export const models = ['Bambu Lab P1S', 'Creality K2 Plus', 'Prusa MK3S+'];

export const categories = $state([
	'Électrique',
	'Quincaillerie',
	'Emballage produit',
	'Emballage expédition'
]);

function profile(
	model: string,
	nozzle: string,
	minutes: string,
	grams: string,
	perPlate: string,
	quality: number
): Profile {
	return { model, nozzle, minutes, grams, perPlate, quality };
}

export const pieces = $state<Piece[]>([
	{
		reference: 'ONDRA-SOCLE-L',
		description: '',
		versions: [
			{
				number: 1,
				file: 'socle-l.3mf',
				size: '3,2 Mo',
				added: '20/01/2026',
				profiles: [profile('Bambu Lab P1S', '0.4', '131', '118', '1', 5)]
			}
		],
		current: 1
	},
	{
		reference: 'ONDRA-SOCLE-M',
		description: 'Base lestée de la lampe Ondra, qui cache le câble.',
		versions: [
			{
				number: 1,
				file: 'socle-v1.3mf',
				size: '2,1 Mo',
				added: '15/08/2025',
				profiles: [profile('Bambu Lab P1S', '0.4', '92', '76', '1', 4)]
			},
			{
				number: 2,
				file: 'socle-v2.3mf',
				size: '2,4 Mo',
				added: '02/11/2026',
				profiles: [
					profile('Bambu Lab P1S', '0.4', '84', '70', '1', 5),
					profile('Creality K2 Plus', '0.6', '62', '74', '2', 4),
					profile('Prusa MK3S+', '0.4', '110', '72', '1', 3)
				]
			}
		],
		current: 2
	},
	{
		reference: 'ONDRA-COUVERCLE-M',
		description: '',
		versions: [
			{
				number: 1,
				file: 'couvercle.3mf',
				size: '0,8 Mo',
				added: '15/08/2025',
				profiles: [profile('Bambu Lab P1S', '0.4', '24', '10', '6', 4)]
			}
		],
		current: 1
	},
	{
		reference: 'ONDRA-ABAT-JOUR-M',
		description: '',
		versions: [
			{
				number: 1,
				file: 'abat-jour-v1.3mf',
				size: '5,2 Mo',
				added: '15/08/2025',
				profiles: [profile('Bambu Lab P1S', '0.4', '320', '236', '1', 4)]
			},
			{
				number: 2,
				file: 'abat-jour-v2.3mf',
				size: '5,6 Mo',
				added: '20/01/2026',
				profiles: [profile('Bambu Lab P1S', '0.4', '305', '228', '1', 4)]
			},
			{
				number: 3,
				file: 'abat-jour-v3.3mf',
				size: '5,9 Mo',
				added: '17/06/2026',
				profiles: [profile('Bambu Lab P1S', '0.4', '294', '220', '1', 5)]
			}
		],
		current: 3
	},
	{
		reference: 'ONDRA-CACHE-DOUILLE',
		description: '',
		versions: [
			{
				number: 1,
				file: 'cache-douille.3mf',
				size: '0,6 Mo',
				added: '15/08/2025',
				profiles: []
			}
		],
		current: 1
	}
]);

export const suppliers = $state<Supplier[]>([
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

function offer(supplier: string, price: string, perLot = '1', brand = ''): Offer {
	const site = suppliers.find((item) => item.name === supplier)?.site;

	return { supplier, brand, price, perLot, link: site ? `https://www.${site}` : '' };
}

export const materials = $state<Material[]>([
	{
		name: 'Monture électrique Strala',
		category: 'Électrique',
		unit: 'piece',
		description: '',
		unitPrice: 5,
		offers: [offer('Ikea', '5', '1', 'Ikea')]
	},
	{
		name: 'Douille E14',
		category: 'Électrique',
		unit: 'piece',
		description:
			'Douille à vis en thermoplastique blanc, pour les ampoules LED E14 des lampes Ondra.',
		unitPrice: 1.99,
		offers: [offer('Leroy Merlin', '1.99', '1', 'Lexman'), offer('Weldom', '2.19', '1', 'Tibelec')]
	},
	{
		name: 'Domino Wago 4 entrées',
		category: 'Électrique',
		unit: 'piece',
		description: '',
		unitPrice: 0.199,
		offers: [offer('Leroy Merlin', '19.9', '100', 'Wago'), offer('Amazon', '24.38', '100', 'Wago')]
	},
	{
		name: 'Carton simple 30×20×20',
		category: 'Emballage expédition',
		unit: 'piece',
		description: '',
		unitPrice: 0.45,
		offers: [offer('Packhelp', '45', '100')]
	},
	{
		name: 'Câble textile 2×0,75 mm²',
		category: 'Électrique',
		unit: 'metre',
		description: 'Câble rond gainé de tissu, coloris lin.',
		unitPrice: 1.29,
		offers: [offer('Amazon', '12.9', '10000', 'Girard Sudron')]
	},
	// Enough screws to fill several pages.
	...[6, 8, 10, 12, 16, 20].flatMap((length) =>
		['M2', 'M2.5', 'M3', 'M4', 'M5', 'M6'].map((size, index) => ({
			name: `Vis tête fraisée ${size}×${length}`,
			category: 'Quincaillerie',
			unit: 'piece' as const,
			description: '',
			unitPrice: 0.04 + index * 0.01 + length / 1000,
			offers: [offer('Amazon', String((4 + index + length / 10).toFixed(2)), '100', 'Bossard')]
		}))
	)
]);

export const filaments = $state<Filament[]>([
	{
		brand: 'Elegoo',
		type: 'PLA Matte',
		color: 'Café',
		swatch: 'rgb(111 78 55)',
		description: '',
		price: 14.39,
		offers: [offer('Elegoo', '14.39'), offer('Amazon', '16.99')]
	},
	{
		brand: 'Elegoo',
		type: 'PLA Matte',
		color: 'Blé',
		swatch: 'rgb(222 196 140)',
		description: '',
		price: 14.39,
		offers: [offer('Elegoo', '14.39')]
	},
	{
		brand: 'Sunlu',
		type: 'PLA Silk',
		color: 'Or',
		swatch: 'rgb(212 175 55)',
		description: '',
		price: 21.99,
		offers: [offer('Amazon', '21.99')]
	},
	{
		brand: 'Francofil',
		type: 'PLA Eco',
		color: 'Lin',
		swatch: 'rgb(238 228 208)',
		description: '',
		price: 39.99,
		offers: [offer('Amazon', '39.99')]
	},
	{
		brand: 'Elegoo',
		type: 'PLA Matte',
		color: 'Blanc',
		swatch: 'rgb(250 250 248)',
		description: '',
		price: 14.39,
		offers: [offer('Elegoo', '14.39')]
	}
]);

/** How a material is counted, and the units a quantity of it can be entered in, from its smallest one. */
export const units: Record<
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

export function filamentName(filament: Filament) {
	return `${filament.brand} ${filament.type} ${filament.color}`;
}

/** The names of what a supplier sells, which its deletion would take along. */
export function suppliedBy(supplier: Supplier) {
	const sells = (offers: Offer[]) => offers.some((offer) => offer.supplier === supplier.name);

	return [
		...materials.filter((material) => sells(material.offers)).map((material) => material.name),
		...filaments.filter((filament) => sells(filament.offers)).map(filamentName)
	];
}

/** The profiles of a version of the piece, its current one unless another is asked. */
export function profilesOf(piece: Piece, number = piece.current) {
	return piece.versions.find((version) => version.number === number)?.profiles ?? [];
}

/** Stands in for the API's choice of a piece's best profile: the finest quality, then the fastest. */
export function bestProfile(piece: Piece, number = piece.current): Profile | undefined {
	return profilesOf(piece, number).toSorted(
		(left, right) => right.quality - left.quality || Number(left.minutes) - Number(right.minutes)
	)[0];
}

export function duration(minutes: number) {
	const hours = Math.floor(minutes / 60);
	const rest = String(minutes % 60).padStart(2, '0');

	return hours ? `${hours} h ${rest}` : `${minutes} min`;
}

/** An empty item of the kind, as the creation dialog starts from. */
export function blank(kind: Kind): Item {
	return {
		pieces: {
			reference: '',
			description: '',
			versions: [{ number: 1, file: '', size: '', added: '', profiles: [] }],
			current: 1
		} satisfies Piece,
		materials: {
			name: '',
			category: 'Électrique',
			unit: 'piece',
			description: '',
			unitPrice: 0,
			offers: []
		} satisfies Material,
		filaments: {
			brand: '',
			type: '',
			color: '',
			swatch: '',
			description: '',
			price: 0,
			offers: []
		} satisfies Filament,
		suppliers: { name: '', site: '', email: '', phone: '', note: '' } satisfies Supplier
	}[kind];
}
