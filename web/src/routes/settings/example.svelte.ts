// Example settings to validate the style; the real screen reads and saves them through the API, which applies them.

export type ShownCost = 'lowest' | 'median' | 'average' | 'highest';

export const settings = $state<{
	shownCost: ShownCost;
	targetMargins: { direct: string; reseller: string };
	lossFactor: string;
	overheadFactor: string;
	lifetimeWarning: string;
	pageSize: string;
	nestedPageSize: string;
	units: { length: string; mass: string; power: string; duration: string };
}>({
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
