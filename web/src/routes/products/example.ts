// Example data to validate the style; the real screens read it from the API, which also calculates every cost and
// margin. The variants of a product are built from a few literal values to keep the file short.

/** A cost calculated on each machine able to print the variant: the cheapest, the median and the dearest. */
export type CostRange = { lowest: number; median: number; highest: number };

export type RecipeLine =
	| {
			kind: 'piece';
			reference: string;
			filament: string;
			swatch: string;
			quantity: number;
			cost: CostRange;
	  }
	| { kind: 'material' | 'packaging'; name: string; quantity: number; unit: string; cost: number };

export type Variant = {
	sku: string;
	options: Record<string, string>;
	/** Set only when it differs from the product's price. */
	price?: number;
	weight: number;
	size: string;
	labourMinutes: number;
	recipe: RecipeLine[];
	manufacturing: CostRange;
	packaging: number;
	/** Margins with the median cost, for direct sales and for resellers. */
	margins: { direct: number; reseller: number };
};

export type ProductVersion = {
	number: number;
	added: string;
	options: { name: string; values: string[] }[];
	variants: Variant[];
};

export type Product = {
	slug: string;
	name: string;
	collection: string;
	category: string;
	description: string;
	files: { name: string; kind: string; size: string; added: string }[];
	price: number;
	divider: number;
	resellerPrice: number;
	current: number;
	versions: ProductVersion[];
};

const shades: Record<string, string> = {
	Café: 'rgb(111 78 55)',
	Blé: 'rgb(222 196 140)',
	Lin: 'rgb(238 228 208)'
};

const lampSizes = {
	M: {
		weight: 0.75,
		size: '20 × 20 × 35 cm',
		labourMinutes: 30,
		socle: { lowest: 3.5, median: 3.9, highest: 4.9 },
		shade: { lowest: 9.5, median: 10.6, highest: 13.3 },
		manufacturing: { lowest: 31.4, median: 33.8, highest: 38.1 },
		margins: { direct: 0.774, reseller: 0.503 }
	},
	L: {
		weight: 1.1,
		size: '24 × 24 × 42 cm',
		labourMinutes: 35,
		socle: { lowest: 4.7, median: 5.2, highest: 6.5 },
		shade: { lowest: 12.1, median: 13.4, highest: 16.8 },
		manufacturing: { lowest: 38.9, median: 41.6, highest: 47.2 },
		margins: { direct: 0.771, reseller: 0.497 }
	}
};

function lamp(size: 'M' | 'L', color: string): Variant {
	const facts = lampSizes[size];
	const filament = `Francofil PLA Eco ${color}`;
	const swatch = shades[color];

	return {
		sku: `ONDRA-LAMPE-${size}-${color.toUpperCase()}`,
		options: { Taille: size, Couleur: color },
		price: size === 'L' ? 189 : undefined,
		weight: facts.weight,
		size: facts.size,
		labourMinutes: facts.labourMinutes,
		recipe: [
			{
				kind: 'piece',
				reference: `ONDRA-SOCLE-${size}`,
				filament,
				swatch,
				quantity: 1,
				cost: facts.socle
			},
			{
				kind: 'piece',
				reference: `ONDRA-ABAT-JOUR-${size}`,
				filament,
				swatch,
				quantity: 1,
				cost: facts.shade
			},
			{
				kind: 'piece',
				reference: `ONDRA-COUVERCLE-${size}`,
				filament,
				swatch,
				quantity: 1,
				cost: { lowest: 0.5, median: 0.6, highest: 0.7 }
			},
			{ kind: 'material', name: 'Câble textile 2×0,75 mm²', quantity: 1.5, unit: 'm', cost: 1.94 },
			{ kind: 'material', name: 'Douille E14', quantity: 1, unit: 'pièce', cost: 1.99 },
			{ kind: 'material', name: 'Interrupteur bipolaire', quantity: 1, unit: 'pièce', cost: 1.3 },
			{
				kind: 'material',
				name: 'Vis tête fraisée M2.5×10',
				quantity: 3,
				unit: 'pièces',
				cost: 0.18
			},
			{ kind: 'packaging', name: 'Carton simple 30×20×20', quantity: 1, unit: 'pièce', cost: 0.45 },
			{ kind: 'packaging', name: "Papier en nid d'abeille", quantity: 3, unit: 'm', cost: 1.31 }
		],
		manufacturing: facts.manufacturing,
		packaging: 1.76,
		margins: facts.margins
	};
}

const suspensionSizes = {
	S: {
		price: 200,
		weight: 1.1,
		size: '36 × 20 × 30 cm',
		shades: 12.8,
		cost: 46.3,
		margins: [0.768, 0.491]
	},
	M: {
		price: 241.67,
		weight: 1.4,
		size: '45 × 20 × 30 cm',
		shades: 17.8,
		cost: 57.9,
		margins: [0.76, 0.473]
	},
	L: {
		price: 300,
		weight: 1.8,
		size: '58 × 20 × 30 cm',
		shades: 23.1,
		cost: 75.3,
		margins: [0.749, 0.448]
	}
};

function suspension(size: 'S' | 'M' | 'L'): Variant {
	const facts = suspensionSizes[size];
	const swatch = shades.Lin;

	return {
		sku: `ONDRA-SUSPENSION-${size}`,
		options: { Taille: size },
		price: facts.price,
		weight: facts.weight,
		size: facts.size,
		labourMinutes: 40,
		recipe: [
			{
				kind: 'piece',
				reference: `SUSPENSION-ABAT-JOUR-${size}`,
				filament: 'Francofil PLA Eco Lin',
				swatch,
				quantity: 3,
				cost: { lowest: facts.shades - 1.6, median: facts.shades, highest: facts.shades + 3.2 }
			},
			{
				kind: 'piece',
				reference: 'SUSPENSION-PAVILLON',
				filament: 'Francofil PLA Eco Lin',
				swatch,
				quantity: 1,
				cost: { lowest: 2.6, median: 2.9, highest: 3.4 }
			},
			{ kind: 'material', name: 'Câble textile 2×0,75 mm²', quantity: 6, unit: 'm', cost: 7.74 },
			{ kind: 'material', name: 'Douille E14', quantity: 3, unit: 'pièces', cost: 5.97 },
			{ kind: 'packaging', name: 'Carton double 25×25×25', quantity: 1, unit: 'pièce', cost: 1.24 }
		],
		manufacturing: { lowest: facts.cost - 5.9, median: facts.cost, highest: facts.cost + 8.5 },
		packaging: 1.24,
		margins: { direct: facts.margins[0], reseller: facts.margins[1] }
	};
}

export const products: Product[] = [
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
		price: 157.5,
		divider: 2.2,
		resellerPrice: 71.59,
		current: 2,
		versions: [
			{
				number: 1,
				added: '10/12/2024',
				options: [{ name: 'Couleur', values: ['Café'] }],
				variants: [lamp('M', 'Café')]
			},
			{
				number: 2,
				added: '17/06/2026',
				options: [
					{ name: 'Taille', values: ['M', 'L'] },
					{ name: 'Couleur', values: ['Café', 'Blé', 'Lin'] }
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
		price: 241.67,
		divider: 2.2,
		resellerPrice: 109.85,
		current: 1,
		versions: [
			{
				number: 1,
				added: '10/12/2024',
				options: [{ name: 'Taille', values: ['S', 'M', 'L'] }],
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
		price: 129,
		divider: 2.2,
		resellerPrice: 58.64,
		current: 1,
		versions: [{ number: 1, added: '02/11/2026', options: [], variants: [] }]
	}
];

/** The version used for costs. */
export function currentVersion(product: Product) {
	return (
		product.versions.find((version) => version.number === product.current) ?? product.versions[0]
	);
}
