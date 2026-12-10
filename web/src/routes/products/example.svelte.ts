// Example data to validate the style; the real screens read it from the API, which also calculates every cost, margin
// and SKU. Quantities are exact decimal strings in their smallest unit, as the API exchanges them.

import { SHOWN_COST, type CostRange } from '#lib/cost.js';

import {
	bestProfile,
	filamentName,
	filaments,
	materials,
	pieces,
	units
} from '../components/example.svelte.js';
import { settings, type SkuPart } from '../settings/example.svelte.js';

/** The labour rate, in €/h, of the environment the example variants are made in. */
const EXAMPLE_LABOUR_RATE = 20;

/** What a variant is made of, by section; the API calculates each line's cost. */
export type RecipeLine =
	| { kind: 'piece'; reference: string; version: number; filament: string; quantity: string }
	| { kind: 'material' | 'packaging'; name: string; quantity: string };

/** A name with the short code that stands for it in SKUs. */
export type Coded = { name: string; code: string };

export type Variant = {
	/** Made from the SKU pattern when the variant is created, then kept: sales channels, labels and stock use it. */
	sku: string;
	options: Record<string, string>;
	/** A small picture of the variant, empty until one is chosen. */
	photo: string;
	/** Set only when it differs from the version's price. */
	price: string;
	/** Of the product itself, in grams. */
	weight: string;
	/** Length, width and height of the product itself, in millimetres. */
	size: [string, string, string];
	labourMinutes: string;
	recipe: RecipeLine[];
};

/** A value of a library option; a colour value shows its colour wherever it is picked. */
export type OptionValue = Coded & { color?: string };

/** An option of the library, defined once for every product, with its values and their SKU codes. */
export type LibraryOption = { name: string; kind: 'text' | 'color'; values: OptionValue[] };

/**
 * An option of a product: the values it takes from a library option, under a name of its own, so a lamp can have a
 * base colour and a shade colour, both from the colours.
 */
export type ProductOption = { name: string; source: string; values: string[] };

export type ProductFile = { name: string; kind: string; size: string; added: string };

/** What changes from one version of a product to the next: its price, description, files, options and variants. */
export type ProductVersion = {
	number: number;
	added: string;
	price: string;
	divider: string;
	description: string;
	/** The assembled product in 3D, the same for every size and colour. */
	model: { file: string; size: string; added: string } | null;
	files: ProductFile[];
	options: ProductOption[];
	variants: Variant[];
};

/** A product is named after its category and collection, and a name of its own when they are not enough. */
export type Product = {
	slug: string;
	category: string;
	collection: string;
	/** Optional, to tell apart products of the same category and collection. */
	name: string;
	/** The code of its own name in SKUs, set when the product is created; empty without a name. */
	code: string;
	current: number;
	versions: ProductVersion[];
};

export const collections = $state<Coded[]>([
	{ name: 'Ondra', code: 'OND' },
	{ name: 'Vela', code: 'VEL' }
]);
export const productCategories = $state<Coded[]>([
	{ name: 'Lampe', code: 'LAM' },
	{ name: 'Suspension', code: 'SUS' },
	{ name: 'Applique', code: 'APP' }
]);

export const optionLibrary = $state<LibraryOption[]>([
	{
		name: 'Couleur',
		kind: 'color',
		values: [
			{ name: 'Café', code: 'CA', color: 'rgb(111 78 55)' },
			{ name: 'Blé', code: 'BL', color: 'rgb(222 196 140)' },
			{ name: 'Lin', code: 'LI', color: 'rgb(238 228 208)' },
			{ name: 'Or', code: 'OR', color: 'rgb(212 175 55)' },
			{ name: 'Blanc', code: 'BA', color: 'rgb(248 248 246)' },
			{ name: 'Noir', code: 'NO', color: 'rgb(31 31 31)' }
		]
	},
	{
		name: 'Taille',
		kind: 'text',
		values: ['S', 'M', 'L', 'XL'].map((size) => ({ name: size, code: size }))
	},
	{
		name: 'Finition',
		kind: 'text',
		values: [
			{ name: 'Mat', code: 'MA' },
			{ name: 'Brillant', code: 'BR' }
		]
	}
]);

export const fileKinds = $state(['Notice', 'Visuel', 'Étiquette']);

const lampSizes = {
	M: {
		weight: '750',
		size: ['200', '200', '350'] as [string, string, string],
		labour: '30'
	},
	L: {
		weight: '1100',
		size: ['240', '240', '420'] as [string, string, string],
		labour: '35'
	}
};

/** The version of a printed piece a new recipe line takes: its current one. */
export function currentVersionOf(reference: string) {
	return pieces.find((item) => item.reference === reference)?.current ?? 1;
}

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
				version: currentVersionOf(`ONDRA-SOCLE-${size}`),
				filament,
				quantity: '1'
			},
			{
				kind: 'piece',
				reference: 'ONDRA-ABAT-JOUR-M',
				version: currentVersionOf('ONDRA-ABAT-JOUR-M'),
				filament,
				quantity: '1'
			},
			{
				kind: 'piece',
				reference: 'ONDRA-CACHE-DOUILLE',
				version: currentVersionOf('ONDRA-CACHE-DOUILLE'),
				filament,
				quantity: '1'
			},
			{ kind: 'material', name: 'Câble textile 2×0,75 mm²', quantity: '1500' },
			{ kind: 'material', name: 'Douille E14', quantity: '1' },
			{ kind: 'material', name: 'Vis tête fraisée M2.5×10', quantity: '3' },
			{ kind: 'packaging', name: 'Carton simple 30×20×20', quantity: '1' }
		]
	};
}

const suspensionSizes = {
	S: {
		price: '200',
		weight: '1100',
		length: '360'
	},
	M: {
		price: '241.67',
		weight: '1400',
		length: '450'
	},
	L: {
		price: '300',
		weight: '1800',
		length: '580'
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
				version: currentVersionOf('ONDRA-ABAT-JOUR-M'),
				filament: 'Francofil PLA Eco Lin',
				quantity: '3'
			},
			{ kind: 'material', name: 'Câble textile 2×0,75 mm²', quantity: '6000' },
			{ kind: 'material', name: 'Douille E14', quantity: '3' },
			{ kind: 'packaging', name: 'Carton simple 30×20×20', quantity: '1' }
		]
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
		category: 'Lampe',
		collection: 'Ondra',
		name: '',
		code: '',
		current: 2,
		versions: [
			{
				number: 1,
				added: '10/12/2024',
				price: '149',
				divider: '2.2',
				description: 'Lampe à poser aux ondulations imprimées en 3D.',
				model: null,
				files: lampFiles.slice(0, 1),
				options: [{ name: 'Couleur', source: 'Couleur', values: ['Café'] }],
				variants: [lamp('M', 'Café')]
			},
			{
				number: 2,
				added: '17/06/2026',
				price: '157.5',
				divider: '2.2',
				description:
					'Lampe à poser aux ondulations imprimées en 3D, livrée avec son ampoule LED E14.',
				model: { file: 'lampe-ondra-v2.3mf', size: '8,4 Mo', added: '17/06/2026' },
				files: lampFiles,
				options: [
					{ name: 'Taille', source: 'Taille', values: ['M', 'L'] },
					{ name: 'Couleur', source: 'Couleur', values: ['Café', 'Blé', 'Lin'] }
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
		category: 'Suspension',
		collection: 'Ondra',
		name: '',
		code: '',
		current: 1,
		versions: [
			{
				number: 1,
				added: '10/12/2024',
				price: '241.67',
				divider: '2.2',
				description: 'Suspension à trois abat-jour, en trois tailles.',
				model: null,
				files: [],
				options: [{ name: 'Taille', source: 'Taille', values: ['S', 'M', 'L'] }],
				variants: [suspension('S'), suspension('M'), suspension('L')]
			}
		]
	},
	{
		slug: 'applique-vela',
		category: 'Applique',
		collection: 'Vela',
		name: '',
		code: '',
		current: 1,
		versions: [
			{
				number: 1,
				added: '02/11/2026',
				price: '129',
				divider: '2.2',
				description: '',
				model: null,
				files: [],
				options: [],
				variants: []
			}
		]
	}
]);

// The example's SKUs follow the same formula as the API's.
for (const product of products) makeSkus(product);

/** The version on sale, whose variants are listed and costed. */
export function currentVersion(product: Product) {
	return (
		product.versions.find((version) => version.number === product.current) ?? product.versions[0]
	);
}

/** A product's name: its category and collection, then its own name if it has one. */
/** Whether a deletion left the variant without one of its options' values. */
export function variantIncomplete(version: ProductVersion, variant: Variant) {
	return version.options.some((option) => !variant.options[option.name]);
}

/** Whether a deletion left the product, or its current version, with a field to fill in again. */
export function productIncomplete(product: Product) {
	const version = currentVersion(product);

	return (
		!product.collection ||
		!product.category ||
		version.options.some((option) => !option.source) ||
		version.files.some((file) => !file.kind) ||
		version.variants.some((variant) => variantIncomplete(version, variant))
	);
}

export function productName(product: Product) {
	return [product.category, product.collection, product.name].filter(Boolean).join(' ');
}

/** Capitals without accents, words joined by dashes, as codes and SKUs are written. */
function capitals(text: string) {
	return text
		.normalize('NFD')
		.replace(/\p{Diacritic}/gu, '')
		.toUpperCase()
		.replace(/[^A-Z0-9.]+/g, '-')
		.replace(/^-|-$/g, '');
}

/** A slug for the address of a product, from its name. */
export function slugOf(product: Product) {
	return capitals(productName(product)).toLowerCase();
}

/** The code first suggested for a collection, category or name: its first three letters. */
export function suggestedCode(name: string) {
	return capitals(name).replace(/-/g, '').slice(0, 3);
}

/**
 * The code of a product's name: its first three letters, with a number after them when another product of the same
 * category and collection already has them.
 */
export function nameCode(product: Product) {
	const base = suggestedCode(product.name);
	const taken = (code: string) =>
		products.some(
			(other) =>
				other !== product &&
				other.category === product.category &&
				other.collection === product.collection &&
				other.code === code
		);
	let code = base;

	for (let number = 2; base && taken(code); number += 1) code = `${base}${number}`;

	return code;
}

/** A code not yet taken in the list: the suggested one, with a number after it when needed. */
export function uniqueCode(list: Coded[], base: string) {
	let code = base;

	for (let number = 2; list.some((item) => item.code === code); number += 1)
		code = `${base}${number}`;

	return code;
}

/** The code first suggested for an option value: two letters of each word, so Bleu ciel is BLCI. */
export function suggestedValueCode(value: string) {
	return capitals(value)
		.split('-')
		.map((word) => word.slice(0, 2))
		.join('');
}

/** A SKU from the pattern: the codes of the collection, category, name and option values, without empty parts. */
export function skuOf(product: Product, version: ProductVersion, options: Record<string, string>) {
	const codeIn = (list: Coded[], name: string) =>
		list.find((item) => item.name === name)?.code ?? '';
	const parts: Record<SkuPart, string> = {
		collection: codeIn(collections, product.collection),
		category: codeIn(productCategories, product.category),
		name: product.code,
		options: version.options
			.map((option) =>
				codeIn(
					optionLibrary.find((item) => item.name === option.source)?.values ?? [],
					options[option.name] ?? ''
				)
			)
			.filter(Boolean)
			.join('-')
	};

	// An empty part leaves no doubled or dangling separator.
	return settings.skuPattern
		.replace(/\{(\w+)\}/g, (_, part: SkuPart) => parts[part] ?? '')
		.replace(/([^\p{L}\p{N}])[^\p{L}\p{N}]+/gu, '$1')
		.replace(/^[^\p{L}\p{N}]+|[^\p{L}\p{N}]+$/gu, '');
}

/** The SKU, numbered when another variant of the version has it already, as happens without the options. */
export function distinctSku(sku: string, taken: string[]) {
	let distinct = sku;

	for (let number = 2; taken.includes(distinct); number += 1) distinct = `${sku}-${number}`;

	return distinct;
}

/** Makes every SKU of the product again, as for a new product. */
export function makeSkus(product: Product) {
	for (const version of product.versions) {
		const taken: string[] = [];

		for (const variant of version.variants) {
			variant.sku = distinctSku(skuOf(product, version, variant.options), taken);
			taken.push(variant.sku);
		}
	}
}

/** An empty variant of the version, with the first value of each option. */
export function blankVariant(product: Product, version: ProductVersion): Variant {
	const options = Object.fromEntries(
		version.options.map((option) => [option.name, option.values[0] ?? ''])
	);

	return {
		sku: distinctSku(
			skuOf(product, version, options),
			version.variants.map((variant) => variant.sku)
		),
		options,
		photo: '',
		price: '',
		weight: '',
		size: ['', '', ''],
		labourMinutes: '',
		recipe: []
	};
}

/** Stands in for the API's calculation of a recipe line's cost, so a line shows one as soon as it is complete. */
export function estimatedCost(line: RecipeLine): CostRange | undefined {
	if (!line.quantity) return undefined;

	if (line.kind !== 'piece') {
		const material = materials.find((item) => item.name === line.name);

		if (!material) return undefined;

		const cost =
			(material.unitPrice * Number(line.quantity)) / units[material.unit].entries()[0].factor;

		return { lowest: cost, median: cost, highest: cost };
	}

	const piece = pieces.find((item) => item.reference === line.reference);
	const profile = piece && bestProfile(piece, line.version);
	const filament = filaments.find((item) => filamentName(item) === line.filament);

	if (!profile || !filament) return undefined;

	const median =
		((Number(profile.grams) / 1000) * filament.price + Number(profile.minutes) * 0.05) *
		Number(line.quantity);

	return { lowest: median * 0.9, median, highest: median * 1.25 };
}

/** Stands in for the API's split of a variant's whole cost of making one, with the shown cost of each line. */
export function costBreakdown(variant: Variant) {
	const sum = (kind: RecipeLine['kind']) =>
		variant.recipe
			.filter((line) => line.kind === kind)
			.reduce((total, line) => total + (estimatedCost(line)?.[SHOWN_COST] ?? 0), 0);

	return {
		printing: sum('piece'),
		materials: sum('material'),
		packaging: sum('packaging'),
		labour: (Number(variant.labourMinutes) / 60) * EXAMPLE_LABOUR_RATE
	};
}

/** Stands in for the API's whole cost of making one: printed pieces, materials, packaging and labour. */
export function manufacturingOf(variant: Variant): CostRange {
	const labour = costBreakdown(variant).labour;
	const total = (bound: keyof CostRange) =>
		variant.recipe.reduce((sum, line) => sum + (estimatedCost(line)?.[bound] ?? 0), labour);

	return { lowest: total('lowest'), median: total('median'), highest: total('highest') };
}

/** Stands in for the API's margins with the shown cost, for direct sales and for resellers. */
export function marginsOf(version: ProductVersion, variant: Variant) {
	const cost = manufacturingOf(variant)[SHOWN_COST];
	const margin = (price: number) => (price ? (price - cost) / price : 0);

	return {
		direct: margin(Number(variant.price || version.price)),
		reseller: margin(resellerPrice(version, variant))
	};
}

/** Stands in for the API's reseller price: the selling price divided by the version's divider. */
export function resellerPrice(version: ProductVersion, variant?: Variant) {
	return Number(variant?.price || version.price) / Number(version.divider || 1);
}
