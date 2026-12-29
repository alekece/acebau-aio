import type { components } from '#lib/api/schema.js';
import { m } from '#lib/paraglide/messages.js';

export type Detail = components['schemas']['DeclarationDetail'];
export type Lines = components['schemas']['SupportingLines'];
export type Charges = components['schemas']['UrssafCharges'];

export const categories = [
	{ field: 'bic_goods', code: 'BIC', label: m.urssaf_goods },
	{ field: 'bic_services', code: 'BIC', label: m.urssaf_bic_services },
	{ field: 'bnc_services', code: 'BNC', label: m.urssaf_professional }
] as const satisfies readonly {
	field: components['schemas']['FiscalCategory'];
	code: string;
	label: () => string;
}[];

export const charges = [
	{ field: 'social_contributions', label: m.urssaf_contributions },
	{ field: 'training', label: m.urssaf_training },
	{ field: 'versement_liberatoire', label: m.urssaf_tax }
] as const;

export function reportedCategories(lines: Lines) {
	const active = categories.filter(({ field }) => lines.fiscal_categories.includes(field));
	return active.length ? active : categories;
}
