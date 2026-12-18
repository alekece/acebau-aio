// Example data to validate the style; the real screens read it from the API, which also calculates every cost and
// price. Quantities are exact decimal strings in their smallest unit, as the API exchanges them.

/** Stands in for the API's reseller price: the selling price divided by the version's divider. */
export function resellerPrice(version: { price: string; divider: string }) {
	return Number(version.price) / Number(version.divider || 1);
}
