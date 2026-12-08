// Example settings to validate the style; the real screen reads and saves them through the API, which applies them.

/** The parts a SKU pattern can use, in braces. */
export const skuParts = ['collection', 'category', 'name', 'options'] as const;

export type SkuPart = (typeof skuParts)[number];

/** The pattern SKUs follow unless another is set. */
export const DEFAULT_SKU_PATTERN = '{collection}-{category}-{name}-{options}';

export type ShownCost = 'lowest' | 'median' | 'average' | 'highest';

export const settings = $state<{
	skuPattern: string;
	shownCost: ShownCost;
	targetMargins: { direct: string; reseller: string };
	lossFactor: string;
	overheadFactor: string;
	lifetimeWarning: string;
	pageSize: string;
	nestedPageSize: string;
	units: { length: string; mass: string; power: string; duration: string };
}>({
	/** How every SKU is made: each part in braces becomes its code, and the text around it stays. */
	skuPattern: DEFAULT_SKU_PATTERN,
	shownCost: 'median',
	/** In percent, under which a margin turns to a warning. */
	targetMargins: { direct: '70', reseller: '45' },
	lossFactor: '1.05',
	overheadFactor: '1.3',
	/** In percent of a model's lifetime. */
	lifetimeWarning: '80',
	pageSize: '15',
	nestedPageSize: '10',
	/** The unit a field opens in; another one can still be picked in the field. */
	units: { length: 'cm', mass: 'g', power: 'W', duration: 'min' }
});
