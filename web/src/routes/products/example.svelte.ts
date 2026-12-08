// Example data to validate the style; the real screens read it from the API, which also calculates every cost and
// margin. Quantities are exact decimal strings in their smallest unit, as the API exchanges them.

/** A cost calculated on each machine able to print the variant: the cheapest, the median and the dearest. */
export type CostRange = { lowest: number; median: number; highest: number };

/** What a variant is made of, by section; the API returns each line's cost, absent until it is saved. */
export type RecipeLine =
	| { kind: 'piece'; reference: string; filament: string; quantity: string; cost?: CostRange }
	| { kind: 'material' | 'packaging'; name: string; quantity: string; cost?: number };

export type Variant = {
	sku: string;
	options: Record<string, string>;
	/** Set only when it differs from the product's price. */
	price: string;
	/** In grams. */
	weight: string;
	/** Length, width and height of the packed product, in millimetres. */
	size: [string, string, string];
	labourMinutes: string;
	recipe: RecipeLine[];
	manufacturing: CostRange;
	packaging: number;
	/** Margins with the median cost, for direct sales and for resellers. */
	margins: { direct: number; reseller: number };
};

export type ProductVersion = {
	number: number;
	added: string;
	options: { name: string; values: string }[];
	variants: Variant[];
};

export type ProductFile = { name: string; kind: string; size: string; added: string };

export type Product = {
	slug: string;
	name: string;
	collection: string;
	category: string;
	description: string;
	files: ProductFile[];
	price: string;
	divider: string;
	resellerPrice: number;
	current: number;
	versions: ProductVersion[];
};

export const collections = $state(['Ondra', 'Vela']);
export const productCategories = $state(['Luminaire', 'Décoration']);
export const fileKinds = $state(['Notice', 'Visuel', 'Étiquette']);

const range = (median: number, spread: number) => ({
	lowest: median - spread,
	median,
	highest: median + spread * 2
});

const lampSizes = {
	M: {
		weight: '750',
		size: ['200', '200', '350'] as [string, string, string],
		labour: '30',
		socle: range(3.9, 0.4),
		shade: range(10.6, 1.1),
		manufacturing: range(33.8, 2.4),
		margins: { direct: 0.774, reseller: 0.503 }
	},
	L: {
		weight: '1100',
		size: ['240', '240', '420'] as [string, string, string],
		labour: '35',
		socle: range(5.2, 0.5),
		shade: range(13.4, 1.3),
		manufacturing: range(41.6, 2.7),
		margins: { direct: 0.771, reseller: 0.497 }
	}
};

const lampFilaments: Record<string, string> = {
	Café: 'Elegoo PLA Matte Café',
	Blé: 'Elegoo PLA Matte Blé',
	Lin: 'Francofil PLA Eco Lin'
};

function lamp(size: 'M' | 'L', color: string): Variant {
	const facts = lampSizes[size];
	const filament = lampFilaments[color];

	return {
		sku: `ONDRA-LAMPE-${size}-${color
			.normalize('NFD')
			.replace(/\p{Diacritic}/gu, '')
			.toUpperCase()}`,
		options: { Taille: size, Couleur: color },
		price: size === 'L' ? '189' : '',
		weight: facts.weight,
		size: facts.size,
		labourMinutes: facts.labour,
		recipe: [
			{
				kind: 'piece',
				reference: `ONDRA-SOCLE-${size}`,
				filament,
				quantity: '1',
				cost: facts.socle
			},
			{
				kind: 'piece',
				reference: 'ONDRA-ABAT-JOUR-M',
				filament,
				quantity: '1',
				cost: facts.shade
			},
			{
				kind: 'piece',
				reference: 'ONDRA-CACHE-DOUILLE',
				filament,
				quantity: '1',
				cost: range(0.6, 0.1)
			},
			{ kind: 'material', name: 'Câble textile 2×0,75 mm²', quantity: '1500', cost: 1.94 },
			{ kind: 'material', name: 'Douille E14', quantity: '1', cost: 1.99 },
			{ kind: 'material', name: 'Vis tête fraisée M2.5×10', quantity: '3', cost: 0.18 },
			{ kind: 'packaging', name: 'Carton simple 30×20×20', quantity: '1', cost: 0.45 }
		],
		manufacturing: facts.manufacturing,
		packaging: 0.45,
		margins: facts.margins
	};
}

const suspensionSizes = {
	S: {
		price: '200',
		weight: '1100',
		length: '360',
		shades: 12.8,
		cost: 46.3,
		margins: [0.768, 0.491]
	},
	M: {
		price: '241.67',
		weight: '1400',
		length: '450',
		shades: 17.8,
		cost: 57.9,
		margins: [0.76, 0.473]
	},
	L: {
		price: '300',
		weight: '1800',
		length: '580',
		shades: 23.1,
		cost: 75.3,
		margins: [0.749, 0.448]
	}
};

function suspension(size: 'S' | 'M' | 'L'): Variant {
	const facts = suspensionSizes[size];

	return {
		sku: `ONDRA-SUSPENSION-${size}`,
		options: { Taille: size },
		price: facts.price,
		weight: facts.weight,
		size: [facts.length, '200', '300'],
		labourMinutes: '40',
		recipe: [
			{
				kind: 'piece',
				reference: 'ONDRA-ABAT-JOUR-M',
				filament: 'Francofil PLA Eco Lin',
				quantity: '3',
				cost: range(facts.shades, 1.6)
			},
			{ kind: 'material', name: 'Câble textile 2×0,75 mm²', quantity: '6000', cost: 7.74 },
			{ kind: 'material', name: 'Douille E14', quantity: '3', cost: 5.97 },
			{ kind: 'packaging', name: 'Carton simple 30×20×20', quantity: '1', cost: 0.45 }
		],
		manufacturing: range(facts.cost, 3),
		packaging: 0.45,
		margins: { direct: facts.margins[0], reseller: facts.margins[1] }
	};
}

export const products = $state<Product[]>([
	{
		slug: 'lampe-ondra',
		name: 'Lampe Ondra',
		collection: 'Ondra',
		category: 'Luminaire',
		description: 'Lampe à poser aux ondulations imprimées en 3D, livrée avec son ampoule LED E14.',
		files: [
			{ name: 'notice-lampe-ondra.pdf', kind: 'Notice', size: '1,2 Mo', added: '17/06/2026' },
			{ name: 'lampe-ondra-cafe.jpg', kind: 'Visuel', size: '3,4 Mo', added: '20/06/2026' },
			{ name: 'etiquette-ondra.pdf', kind: 'Étiquette', size: '0,2 Mo', added: '17/06/2026' }
		],
		price: '157.5',
		divider: '2.2',
		resellerPrice: 71.59,
		current: 2,
		versions: [
			{
				number: 1,
				added: '10/12/2024',
				options: [{ name: 'Couleur', values: 'Café' }],
				variants: [lamp('M', 'Café')]
			},
			{
				number: 2,
				added: '17/06/2026',
				options: [
					{ name: 'Taille', values: 'M, L' },
					{ name: 'Couleur', values: 'Café, Blé, Lin' }
				],
				variants: [
					lamp('M', 'Café'),
					lamp('M', 'Blé'),
					lamp('M', 'Lin'),
					lamp('L', 'Café'),
					lamp('L', 'Lin')
				]
			}
		]
	},
	{
		slug: 'suspension-ondra',
		name: 'Suspension Ondra',
		collection: 'Ondra',
		category: 'Luminaire',
		description: 'Suspension à trois abat-jour, en trois tailles.',
		files: [],
		price: '241.67',
		divider: '2.2',
		resellerPrice: 109.85,
		current: 1,
		versions: [
			{
				number: 1,
				added: '10/12/2024',
				options: [{ name: 'Taille', values: 'S, M, L' }],
				variants: [suspension('S'), suspension('M'), suspension('L')]
			}
		]
	},
	{
		slug: 'applique-vela',
		name: 'Applique Vela',
		collection: 'Vela',
		category: 'Luminaire',
		description: '',
		files: [],
		price: '129',
		divider: '2.2',
		resellerPrice: 58.64,
		current: 1,
		versions: [{ number: 1, added: '02/11/2026', options: [], variants: [] }]
	}
]);

/** The version on sale, whose variants are listed and costed. */
export function currentVersion(product: Product) {
	return (
		product.versions.find((version) => version.number === product.current) ?? product.versions[0]
	);
}

/** An option's values, as typed with commas between them. */
export function valuesOf(option: { values: string }) {
	return option.values
		.split(',')
		.map((value) => value.trim())
		.filter(Boolean);
}

/** A slug for the address of a product, from its name. */
export function slugOf(name: string) {
	return name
		.normalize('NFD')
		.replace(/\p{Diacritic}/gu, '')
		.toLowerCase()
		.replace(/[^a-z0-9]+/g, '-')
		.replace(/^-|-$/g, '');
}

/** An empty variant of the version, with the first value of each option. */
export function blankVariant(version: ProductVersion): Variant {
	return {
		sku: '',
		options: Object.fromEntries(
			version.options.map((option) => [option.name, valuesOf(option)[0] ?? ''])
		),
		price: '',
		weight: '',
		size: ['', '', ''],
		labourMinutes: '',
		recipe: [],
		manufacturing: { lowest: 0, median: 0, highest: 0 },
		packaging: 0,
		margins: { direct: 0, reseller: 0 }
	};
}
