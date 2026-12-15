// Example data to validate the style; the real screens read it from the API, which also calculates every cost and
// price. Quantities are exact decimal strings in their smallest unit, as the API exchanges them.

import type { CostRange } from '#lib/cost.js';

import {
	bestProfile,
	filamentName,
	filaments,
	materials,
	pieces,
	units
} from '../components/example.svelte.js';

/** What a variant is made of, by section; the API calculates each line's cost. */
export type RecipeLine =
	| { kind: 'piece'; reference: string; version: number; filament: string; quantity: string }
	| { kind: 'material' | 'packaging'; name: string; quantity: string };

/** The version of a printed piece a new recipe line takes: its current one. */
export function currentVersionOf(reference: string) {
	return pieces.find((item) => item.reference === reference)?.current ?? 1;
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

/** Stands in for the API's reseller price: the selling price divided by the version's divider. */
export function resellerPrice(version: { price: string; divider: string }) {
	return Number(version.price) / Number(version.divider || 1);
}
