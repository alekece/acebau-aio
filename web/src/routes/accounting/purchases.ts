import type { components } from '#lib/api/schema.js';
import { exactly } from '#lib/format.js';
import { m } from '#lib/paraglide/messages.js';
import { getLocale } from '#lib/paraglide/runtime.js';
import { bookDate, money } from './book.js';

export type Purchase = components['schemas']['PaidPurchase'];
export type PurchaseRow = components['schemas']['PurchaseRecord'];
export const fields = {
	payment_date: m.purchase_paid,
	supplier: m.purchase_supplier,
	evidence: m.purchase_evidence,
	reference: m.purchase_reference,
	vat_status: m.purchase_status,
	deduction_month: m.purchase_deduction,
	activity: m.receipt_activity,
	category: m.purchase_category,
	payment_method: m.receipt_payment,
	issue_date: m.receipt_issue,
	net: m.receipt_net,
	vat: m.purchase_vat,
	other_taxes: m.purchase_other,
	gross: m.receipt_gross,
	retained_vat: m.purchase_retained_vat,
	professional_share: m.purchase_share,
	supporting_note: m.purchase_note,
	vat_box: m.purchase_box,
	original_month: m.purchase_original_month,
	catch_up_reason: m.purchase_catch_up
};

export const statuses = {
	pending: m.purchase_pending,
	excluded: m.purchase_excluded,
	retained: m.purchase_retained
};
export const boxes = { '19': m.purchase_equipment, '20': m.purchase_goods };
export const info = [
	'supplier',
	'reference',
	'issue_date',
	'payment_date',
	'payment_method',
	'category'
] as const;
export const information = [...info, 'activity', 'professional_share', 'supporting_note'] as const;
export const amounts = ['net', 'vat', 'other_taxes', 'gross'] as const;
export const totals = [...amounts, 'retained_vat'] as const;
export const review = [
	'vat_status',
	'retained_vat',
	'vat_box',
	'original_month',
	'deduction_month',
	'catch_up_reason'
] as const;

export function isAmount(key: string) {
	return totals.some((amount) => amount === key);
}
export function valueOfPurchase(row: Purchase, key: keyof Purchase) {
	const value = row[key];
	if (key === 'activity') return value ?? m.purchase_shared();
	if (!value) return '—';
	if (key === 'vat_status') return statuses[row.vat_status]();
	if (key === 'vat_box' && row.vat_box) return boxes[row.vat_box]();
	if (key === 'professional_share')
		return exactly(
			new Intl.NumberFormat(getLocale(), { style: 'percent', maximumFractionDigits: 6 }),
			value
		);
	if (key.endsWith('_date')) return bookDate(value);
	if (key.endsWith('_month')) return value.slice(0, 7);
	return isAmount(key) ? money(value) : value;
}
