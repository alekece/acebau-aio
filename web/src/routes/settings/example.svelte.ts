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
	lossRate: string;
	overheadRate: string;
	lifetimeWarning: string;
}>({
	/** How every SKU is made: each part in braces becomes its code, and the text around it stays. */
	skuPattern: DEFAULT_SKU_PATTERN,
	shownCost: 'median',
	/** In percent, under which a margin turns to a warning. */
	targetMargins: { direct: '70', reseller: '45' },
	/** In percent added to the filament mass. */
	lossRate: '5',
	/** In percent added to the machines' electricity and amortization. */
	overheadRate: '30',
	/** In percent of a model's lifetime. */
	lifetimeWarning: '80'
});
