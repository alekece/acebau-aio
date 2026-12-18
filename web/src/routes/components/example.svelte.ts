import { m } from '#lib/paraglide/messages.js';

export type Kind = 'pieces' | 'materials' | 'filaments' | 'suppliers';

export type Unit = 'piece' | 'metre' | 'gram';

/** How a material is counted, and the units a quantity of it can be entered in, from its smallest one. */
export const units: Record<
	Unit,
	{ label: () => string; per: () => string; entries: () => { label: string; factor: number }[] }
> = {
	piece: {
		label: m.material_unit_piece,
		per: m.per_piece,
		entries: () => [{ label: m.unit_piece(), factor: 1 }]
	},
	metre: {
		label: m.material_unit_metre,
		per: m.per_metre,
		entries: () => [
			{ name: 'm', label: 'm', factor: 1000 },
			{ name: 'cm', label: 'cm', factor: 10 },
			{ name: 'mm', label: 'mm', factor: 1 }
		]
	},
	gram: {
		label: m.material_unit_gram,
		per: m.per_gram,
		entries: () => [
			{ name: 'g', label: 'g', factor: 1 },
			{ name: 'kg', label: 'kg', factor: 1000 }
		]
	}
};
