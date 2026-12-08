/** A cost calculated on each machine able to make the item: the cheapest, the median and the dearest. */
export type CostRange = { lowest: number; median: number; highest: number };

/** The value of a cost the screens show; a display setting of the web app until a settings page exists. */
export const SHOWN_COST: keyof CostRange = 'median';

/** The lowest and highest of the values, or the only one when they are all equal; empty without any. */
export function spread(values: number[], format: Intl.NumberFormat) {
	if (!values.length) return '';

	const lowest = Math.min(...values);
	const highest = Math.max(...values);

	return lowest === highest
		? format.format(lowest)
		: `${format.format(lowest)} – ${format.format(highest)}`;
}

/** The lowest of the values, marked as a floor when the others are higher; empty without any. */
export function floor(values: number[], format: Intl.NumberFormat) {
	if (!values.length) return '';

	const lowest = Math.min(...values);

	return values.every((value) => value === lowest)
		? format.format(lowest)
		: `≥ ${format.format(lowest)}`;
}
