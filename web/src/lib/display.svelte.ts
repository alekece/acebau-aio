import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';

type Settings = components['schemas']['Settings'];

/** The shared settings that say how lists, tables and quantity fields show. */
export type Display = Pick<
	Settings,
	| 'lifetime_warning'
	| 'list_rows_per_page'
	| 'table_rows_per_page'
	| 'length_unit'
	| 'mass_unit'
	| 'power_unit'
	| 'duration_unit'
> &
	Partial<
		Pick<Settings, 'direct_target_margin' | 'reseller_target_margin' | 'shown_cost' | 'vat_rate'>
	>;

/** How lists, tables and quantity fields show, as the API stores it; the API's defaults until it is read. */
export const display = $state<Display>({
	lifetime_warning: '0.8',
	list_rows_per_page: 15,
	table_rows_per_page: 10,
	length_unit: 'cm',
	mass_unit: 'g',
	power_unit: 'W',
	duration_unit: 'min'
});

/** Keeps the display settings among `settings`. */
function keep(settings: Settings) {
	display.lifetime_warning = settings.lifetime_warning;
	display.list_rows_per_page = settings.list_rows_per_page;
	display.table_rows_per_page = settings.table_rows_per_page;
	display.length_unit = settings.length_unit;
	display.mass_unit = settings.mass_unit;
	display.power_unit = settings.power_unit;
	display.duration_unit = settings.duration_unit;
	display.direct_target_margin = settings.direct_target_margin;
	display.reseller_target_margin = settings.reseller_target_margin;
	display.shown_cost = settings.shown_cost;
	display.vat_rate = settings.vat_rate;
}

/** Reads the display settings from the API. */
export async function loadDisplay() {
	keep(await ApiError.unwrap(api.GET('/api/settings')));
}

/** Saves `patch` through the API, then shows what it saved. */
export async function changeSettings(patch: components['schemas']['SettingsPatch']) {
	keep(await ApiError.unwrap(api.PATCH('/api/settings', { body: patch })));
}
