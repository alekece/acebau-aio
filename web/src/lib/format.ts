import { getLocale } from '#lib/paraglide/runtime.js';

/** Formats amounts in euros in the interface's language; made when a page is drawn, as the language may change. */
export function euros() {
	return new Intl.NumberFormat(getLocale(), { style: 'currency', currency: 'EUR' });
}

/** A file's size in megabytes, in the interface's language, such as « 1,2 Mo ». */
export function fileSize(bytes: number) {
	return new Intl.NumberFormat(getLocale(), {
		style: 'unit',
		unit: 'megabyte',
		maximumFractionDigits: 1
	}).format(bytes / 1_000_000);
}
