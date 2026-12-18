import type Big from 'big.js';

import { getLocale } from '#lib/paraglide/runtime.js';

/** Formats amounts in euros in the interface's language; made when a page is drawn, as the language may change. */
export function euros() {
	return new Intl.NumberFormat(getLocale(), { style: 'currency', currency: 'EUR' });
}

/** Formats an exact decimal with `format`, rounding it only there and never through a floating-point number. */
export function exactly(format: Intl.NumberFormat, value: string | Big) {
	return format.format(String(value) as Intl.StringNumericLiteral);
}

/** A price followed by what it is for, `per`, such as « 1,25 €/m », or a dash without a price. */
export function pricePerText(price: string | null, per: string) {
	if (price === null) return '—';

	const euro = new Intl.NumberFormat(getLocale(), {
		style: 'currency',
		currency: 'EUR',
		maximumFractionDigits: 3
	});

	return `${exactly(euro, price)}${per}`;
}

/** A file's size in megabytes, in the interface's language, such as « 1,2 Mo ». */
export function fileSize(bytes: number) {
	return new Intl.NumberFormat(getLocale(), {
		style: 'unit',
		unit: 'megabyte',
		maximumFractionDigits: 1
	}).format(bytes / 1_000_000);
}
