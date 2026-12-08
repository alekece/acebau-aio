import { getLocale, setLocale, type Locale } from '#lib/paraglide/runtime.js';

/** The interface's language, held as state so changing it redraws the interface instead of reloading the page. */
export const language = $state({ current: getLocale() });

export function changeLanguage(locale: Locale) {
	void setLocale(locale, { reload: false });
	language.current = locale;
}
