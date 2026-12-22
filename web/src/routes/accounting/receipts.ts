import type { components } from '#lib/api/schema.js';
import { euros, exactly } from '#lib/format.js';
import { m } from '#lib/paraglide/messages.js';
import { getLocale } from '#lib/paraglide/runtime.js';

export type Receipt = components['schemas']['Receipt'];
export type RecordRow = components['schemas']['ReceiptRecord'];

export const fields = {
	collection_date: m.receipt_collection,
	customer: m.receipt_customer,
	origin: m.receipt_origin,
	nature: m.receipt_nature,
	activity: m.receipt_activity,
	payment_method: m.receipt_payment,
	reference: m.receipt_reference,
	net: m.receipt_net,
	vat: m.settings_vat,
	gross: m.receipt_gross,
	issue_date: m.receipt_issue,
	vat_date: m.receipt_vat_date
};
export const keys = Object.keys(fields) as (keyof Receipt)[];
export const amounts = ['net', 'vat', 'gross'] as const;
export function isAmount(key: keyof Receipt) {
	return amounts.some((amount) => amount === key);
}

export function money(value: string) {
	return exactly(euros(), value);
}
export function valueOfReceipt(row: Receipt, key: keyof Receipt) {
	const value = row[key];
	if (!value) return '—';
	if (isAmount(key)) return money(value);
	if (key.endsWith('_date'))
		return new Intl.DateTimeFormat(getLocale(), { timeZone: 'UTC' }).format(new Date(value));
	return value;
}
