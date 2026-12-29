import Big from 'big.js';
import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import { encodeOriginal } from '#lib/files.js';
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
export const totals = ['net', 'vat', 'other_taxes', 'gross', 'retained_vat'] as const;
export function isAmount(key: string) {
	return totals.some((amount) => amount === key);
}
export function valueOfPurchase(row: Purchase, key: keyof Purchase) {
	const value = row[key];
	if (key === 'activity') return value ?? m.purchase_all_activities();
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

export type Amounts = components['schemas']['PurchaseAmounts'];

export function matchesPaid(values: Purchase, amounts: Amounts) {
	const paid = values.gross.trim().replace(',', '.');
	return !paid || (/^\d+(?:\.\d+)?$/.test(paid) && new Big(paid).eq(amounts.gross));
}

export function estimateVat(values: Purchase) {
	if (!values.net || values.vat || !values.gross || !new Big(values.other_taxes).eq(0)) return;
	return ApiError.unwrap(
		api.POST('/api/purchases/amounts', {
			body: {
				net: values.net.replace(',', '.'),
				gross: values.gross.trim().replace(',', '.'),
				professional_share: values.professional_share
			}
		})
	);
}

export function purchaseAmounts(values: Purchase) {
	const { net, vat, professional_share, other_taxes } = values;
	if (!net || !vat || !professional_share) return;
	return ApiError.unwrap(
		api.POST('/api/purchases/amounts', {
			body: {
				net: net.replace(',', '.'),
				vat: vat.replace(',', '.'),
				professional_share,
				other_taxes
			}
		})
	);
}

export function payment(values: Purchase, amounts?: Amounts, previous?: Purchase): Purchase {
	const result: Purchase = {
		...values,
		category: values.category || null,
		activity: values.activity || null,
		issue_date: values.issue_date || null,
		gross: amounts?.gross ?? values.gross.replace(',', '.'),
		net: amounts ? values.net?.replace(',', '.') : null,
		vat: amounts ? values.vat?.replace(',', '.') : null
	};
	if (!amounts) return result;
	// A correction can move the period without changing the decision on VAT.
	if (
		previous?.vat &&
		result.vat &&
		new Big(result.vat).eq(previous.vat) &&
		new Big(result.professional_share).eq(previous.professional_share)
	) {
		if (
			previous.original_month === previous.deduction_month &&
			previous.original_month?.slice(0, 7) === previous.payment_date.slice(0, 7) &&
			result.payment_date.slice(0, 7) !== previous.payment_date.slice(0, 7)
		) {
			result.original_month = null;
			result.deduction_month = null;
		}
		return result;
	}

	const retain = new Big(amounts.professional_vat).gt(0);
	return {
		...result,
		vat_status: retain ? 'retained' : 'excluded',
		retained_vat: amounts.professional_vat,
		vat_box: retain ? (result.vat_box ?? '20') : null,
		original_month: null,
		deduction_month: null,
		catch_up_reason: null
	};
}

export async function confirmPurchase(
	purchase: Purchase,
	file: File,
	target: { purchase_id: number } | { key: string }
) {
	return ApiError.unwrap(
		api.POST('/api/purchases/confirm', {
			body: { purchase, ...target, file: await encodeOriginal(file) }
		})
	);
}
