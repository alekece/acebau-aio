// Example data to validate the style; the real screens read it from the API, which also calculates every cost, margin
// and SKU. Quantities are exact decimal strings in their smallest unit, as the API exchanges them.

import { SHOWN_COST, type CostRange } from '#lib/cost.js';

import { filamentName, filaments, materials, pieces, units } from '../components/example.svelte.js';

/** What a variant is made of, by section; the API returns each line's cost. */
export type RecipeLine =
	| { kind: 'piece'; reference: string; filament: string; quantity: string; cost?: CostRange }
	| { kind: 'material' | 'packaging'; name: string; quantity: string; cost?: number };

export type Variant = {
	/** The product's code followed by the variant's option values. */
	sku: string;
	options: Record<string, string>;
	/** A small picture of the variant, empty until one is chosen. */
	photo: string;
	/** Set only when it differs from the version's price. */
	price: string;
	/** In grams. */
	weight: string;
	/** Length, width and height of the packed product, in millimetres. */
	size: [string, string, string];
	labourMinutes: string;
	recipe: RecipeLine[];
	/** The whole cost of making one: printed pieces, materials, packaging and labour. */
	manufacturing: CostRange;
	/** Margins with the shown cost, for direct sales and for resellers. */
	margins: { direct: number; reseller: number };
};

export type ProductFile = { name: string; kind: string; size: string; added: string };

/** What changes from one version of a product to the next: its price, description, files, options and variants. */
export type ProductVersion = {
	number: number;
	added: string;
	price: string;
	divider: string;
	description: string;
	files: ProductFile[];
	options: { name: string; values: string }[];
	variants: Variant[];
};

export type Product = {
	slug: string;
	name: string;
	/** The start of its variants' SKUs. */
	code: string;
	collection: string;
	category: string;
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

/** A placeholder picture in the colour of the filament, as the example has no photos. */
function photoOf(filament: string) {
	const color =
		filaments.find((item) => filamentName(item) === filament)?.swatch ?? 'rgb(200 200 200)';
	const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><rect width="40" height="40" fill="rgb(244 242 238)"/><path d="M11 25 Q20 6 29 25 Z" fill="${color}"/><rect x="19" y="25" width="2" height="8" fill="rgb(90 90 90)"/><rect x="14" y="33" width="12" height="2" fill="rgb(90 90 90)"/></svg>`;

	return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

const lampFilaments: Record<string, string> = {
	Café: 'Elegoo PLA Matte Café',
	Blé: 'Elegoo PLA Matte Blé',
	Lin: 'Francofil PLA Eco Lin'
};

function lamp(size: 'M' | 'L', color: string): Variant {
	const facts = lampSizes[size];
	const filament = lampFilaments[color];

	return {
		sku: '',
		options: { Taille: size, Couleur: color },
		photo: photoOf(filament),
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
		sku: '',
		options: { Taille: size },
		photo: photoOf('Francofil PLA Eco Lin'),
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
		margins: { direct: facts.margins[0], reseller: facts.margins[1] }
	};
}

const lampFiles: ProductFile[] = [
	{ name: 'notice-lampe-ondra.pdf', kind: 'Notice', size: '1,2 Mo', added: '17/06/2026' },
	{ name: 'lampe-ondra-cafe.jpg', kind: 'Visuel', size: '3,4 Mo', added: '20/06/2026' },
	{ name: 'etiquette-ondra.pdf', kind: 'Étiquette', size: '0,2 Mo', added: '17/06/2026' }
];

export const products = $state<Product[]>([
	{
		slug: 'lampe-ondra',
		name: 'Lampe Ondra',
		code: 'ONDRA-LAMPE',
		collection: 'Ondra',
		category: 'Luminaire',
		current: 2,
		versions: [
			{
				number: 1,
				added: '10/12/2024',
				price: '149',
				divider: '2.2',
				description: 'Lampe à poser aux ondulations imprimées en 3D.',
				files: lampFiles.slice(0, 1),
				options: [{ name: 'Couleur', values: 'Café' }],
				variants: [lamp('M', 'Café')]
			},
			{
				number: 2,
				added: '17/06/2026',
				price: '157.5',
				divider: '2.2',
				description:
					'Lampe à poser aux ondulations imprimées en 3D, livrée avec son ampoule LED E14.',
				files: lampFiles,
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
		code: 'ONDRA-SUSPENSION',
		collection: 'Ondra',
		category: 'Luminaire',
		current: 1,
		versions: [
			{
				number: 1,
				added: '10/12/2024',
				price: '241.67',
				divider: '2.2',
				description: 'Suspension à trois abat-jour, en trois tailles.',
				files: [],
				options: [{ name: 'Taille', values: 'S, M, L' }],
				variants: [suspension('S'), suspension('M'), suspension('L')]
			}
		]
	},
	{
		slug: 'applique-vela',
		name: 'Applique Vela',
		code: 'VELA-APPLIQUE',
		collection: 'Vela',
		category: 'Luminaire',
		current: 1,
		versions: [
			{
				number: 1,
				added: '02/11/2026',
				price: '129',
				divider: '2.2',
				description: '',
				files: [],
				options: [],
				variants: []
			}
		]
	}
]);

// The example's SKUs follow the same formula as the API's.
for (const product of products) {
	for (const version of product.versions) {
		for (const variant of version.variants) {
			variant.sku = skuOf(product.code, version, variant.options);
		}
	}
}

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

/** Capitals without accents, words joined by dashes, as codes and SKUs are written. */
function codeOf(text: string) {
	return text
		.normalize('NFD')
		.replace(/\p{Diacritic}/gu, '')
		.toUpperCase()
		.replace(/[^A-Z0-9.]+/g, '-')
		.replace(/^-|-$/g, '');
}

/** A slug for the address of a product, from its name. */
export function slugOf(name: string) {
	return codeOf(name).toLowerCase();
}

/** A product's code as first suggested, from its name. */
export function suggestedCode(name: string) {
	return codeOf(name);
}

/** A variant's SKU: the product's code, then its option values in the order of the options. */
export function skuOf(code: string, version: ProductVersion, options: Record<string, string>) {
	return [code, ...version.options.map((option) => codeOf(options[option.name] ?? ''))]
		.filter(Boolean)
		.join('-');
}

/** An empty variant of the version, with the first value of each option. */
export function blankVariant(code: string, version: ProductVersion): Variant {
	const options = Object.fromEntries(
		version.options.map((option) => [option.name, valuesOf(option)[0] ?? ''])
	);

	return {
		sku: skuOf(code, version, options),
		options,
		photo: '',
		price: '',
		weight: '',
		size: ['', '', ''],
		labourMinutes: '',
		recipe: [],
		manufacturing: { lowest: 0, median: 0, highest: 0 },
		margins: { direct: 0, reseller: 0 }
	};
}

/** Stands in for the API's calculation of a recipe line's cost, so a line shows one as soon as it is complete. */
export function estimatedCost(line: RecipeLine): CostRange | number | undefined {
	if (!line.quantity) return undefined;

	if (line.kind !== 'piece') {
		const material = materials.find((item) => item.name === line.name);

		if (!material) return undefined;

		return (material.unitPrice * Number(line.quantity)) / units[material.unit].entries()[0].factor;
	}

	const profile = pieces.find((item) => item.reference === line.reference)?.profiles[0];
	const filament = filaments.find((item) => filamentName(item) === line.filament);

	if (!profile || !filament) return undefined;

	const median =
		((Number(profile.grams) / 1000) * filament.price + Number(profile.minutes) * 0.05) *
		Number(line.quantity);

	return { lowest: median * 0.9, median, highest: median * 1.25 };
}

/** Stands in for the API's split of a variant's whole cost; labour is what the recipe leaves. */
export function costBreakdown(variant: Variant) {
	const sum = (kind: RecipeLine['kind']) =>
		variant.recipe
			.filter((line) => line.kind === kind)
			.reduce((total, line) => {
				const cost = line.cost ?? estimatedCost(line);

				return (
					total + (cost === undefined ? 0 : typeof cost === 'number' ? cost : cost[SHOWN_COST])
				);
			}, 0);
	const printing = sum('piece');
	const materials = sum('material');
	const packaging = sum('packaging');

	return {
		printing,
		materials,
		packaging,
		labour: Math.max(variant.manufacturing[SHOWN_COST] - printing - materials - packaging, 0)
	};
}

/** Stands in for the API's reseller price: the selling price divided by the version's divider. */
export function resellerPrice(version: ProductVersion, variant?: Variant) {
	return Number(variant?.price || version.price) / Number(version.divider || 1);
}
