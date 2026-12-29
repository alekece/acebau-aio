import type { components } from '#lib/api/schema.js';
import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import { m } from '#lib/paraglide/messages.js';
import { periodLabel } from '../declarations.js';

export type Ca3 = components['schemas']['Ca3'];
export type Calculation = Ca3['current'];
export type Sale = components['schemas']['SaleSource'];
export type Facts = components['schemas']['SaleFacts'];
export type Source =
	| Sale
	| Pick<components['schemas']['Ca3PurchaseLine'], 'purchase_id' | 'evidence_id'>
	| Pick<components['schemas']['UnresolvedPurchase'], 'purchase_id'>;

export const boxes = {
	A1: m.ca3_sales,
	F2: m.ca3_intra,
	E2: m.ca3_other,
	'08': m.ca3_rate,
	'19': m.ca3_equipment,
	'20': m.ca3_goods,
	'21': m.ca3_omitted,
	'22': m.ca3_applied,
	'26': m.ca3_refund,
	'27': m.ca3_carry
};
export const order = ['A1', 'F2', 'E2', '08', '19', '20', '21', '22', '26', '27'] as const;
export const warnings = {
	unsupported_period: m.ca3_unsupported_period,
	unconfirmed_liability: m.ca3_unconfirmed_liability,
	missing_previous_return: m.ca3_missing_previous_return,
	uncertain_allocation: m.ca3_uncertain_allocation,
	unresolved_sales: m.ca3_unresolved_sales,
	unresolved_purchases: m.ca3_unresolved_purchases,
	missing_calculation: m.ca3_missing_calculation,
	unconfirmed_credit_use: m.ca3_unconfirmed_credit_use
};
const issues = {
	...warnings,
	pending: m.ca3_pending,
	missing_evidence: m.ca3_missing_evidence,
	unconfirmed_omission: m.ca3_unconfirmed_omission,
	expired_omission: m.ca3_expired_omission,
	late_invoice: m.ca3_late_invoice,
	credit_note: m.ca3_credit_note,
	prior_filing: m.ca3_prior_filing,
	unconfirmed_rate: m.ca3_unconfirmed_rate,
	conflicting_date: m.ca3_conflicting_date,
	missing_invoice_date: m.ca3_missing_invoice_date,
	before_liability: m.ca3_before_liability,
	outside_liability: m.ca3_before_liability,
	missing_liability: m.ca3_unconfirmed_liability,
	missing_sale_date: m.ca3_missing_sale_date,
	missing_supply: m.ca3_missing_supply,
	missing_timing: m.ca3_missing_timing,
	missing_reason: m.ca3_missing_reason,
	inconsistent: m.ca3_inconsistent,
	unsupported: m.ca3_unsupported,
	documented: m.ca3_documented
};

export function reason(
	issue: components['schemas']['Ca3PurchaseIssue'] | components['schemas']['Ca3SalesIssue']
) {
	if (typeof issue === 'string') return issues[issue]();
	if ('facts' in issue) return issues[issue.facts]();
	return 'already_claimed' in issue
		? m.ca3_already_claimed() + ' · ' + periodLabel(issue.already_claimed)
		: m.ca3_uncertain_claim() + ' · ' + periodLabel(issue.uncertain_claim);
}
export function sourceName(source: Source, reference?: string | null) {
	if ('purchase_id' in source) return m.bank_purchase() + ' ' + source.purchase_id;
	return source.invoice_id
		? m.receipt_reference() + ' ' + (reference ?? source.invoice_id)
		: m.bank_receipt() + ' ' + source.receipt_id;
}

export function saleInput(calculation: Calculation, source: Sale) {
	return calculation.sale_inputs.find(({ source: s }) =>
		source.invoice_id ? s.invoice_id === source.invoice_id : s.receipt_id === source.receipt_id
	);
}

export async function readSource(source: Source) {
	if ('purchase_id' in source) {
		const row = await ApiError.unwrap(
			api.GET('/api/purchases/{purchase_id}', {
				params: { path: { purchase_id: source.purchase_id } }
			})
		);
		return {
			purchase: row,
			party: row.payment.supplier,
			reference: row.payment.reference,
			vat: row.payment.vat,
			original: 'evidence_id' in source ? source.evidence_id : row.evidence_ids[0]
		};
	}
	if (source.invoice_id) {
		const invoice = await ApiError.unwrap(
			api.GET('/api/invoices/{invoice_id}', { params: { path: { invoice_id: source.invoice_id } } })
		);
		return {
			invoice,
			party: invoice.issued.customer,
			reference: invoice.issued.reference,
			vat: invoice.issued.vat,
			original: invoice.original_ids[0]
		};
	}
	const receipt = await ApiError.unwrap(
		api.GET('/api/receipts/{receipt_id}', { params: { path: { receipt_id: source.receipt_id! } } })
	);
	return { receipt, party: receipt.customer, reference: receipt.reference, vat: receipt.vat };
}

export function displayBoxes(calculation: Calculation) {
	return calculation.fields
		.toSorted((a, b) => order.indexOf(a.field) - order.indexOf(b.field))
		.flatMap((box) => {
			const field = box.field;
			const label =
				field === 'A1'
					? m.ca3_sales_net()
					: field === '08'
						? m.ca3_base()
						: field === '22'
							? m.ca3_prior_credit()
							: box.source === 'purchases'
								? m.ca3_deductible() + ' · ' + boxes[field]()
								: boxes[field]();
			const base = { box, label, amount: box.amount, key: field as string };
			if (box.source === 'sales' && field === '08' && box.vat != null)
				return [base, { box, label: m.ca3_charged(), amount: box.vat, key: 'vat' }];
			return [base];
		});
}
