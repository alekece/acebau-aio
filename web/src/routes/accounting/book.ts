import { euros, exactly } from '#lib/format.js';
import { getLocale } from '#lib/paraglide/runtime.js';

export function money(value: string) {
	return exactly(euros(), value);
}

export function bookDate(value: string) {
	return new Intl.DateTimeFormat(getLocale(), { timeZone: 'UTC' }).format(new Date(value));
}
