import Big from 'big.js';
import type { components } from '#lib/api/schema.js';
import { m } from '#lib/paraglide/messages.js';
import { bookDate, money } from '../accounting/book.js';

export type Invoice = components['schemas']['InvoiceRecord'];

export const headings = {
	reference: m.purchase_reference,
	customer: m.receipt_customer,
	status: m.invoice_status,
	due_date: m.invoice_due,
	outstanding: m.invoice_balance,
	gross: m.receipt_gross,
	issue_date: m.receipt_issue,
	activity: m.receipt_activity,
	source: m.invoice_source
};
export const columns = Object.keys(headings) as (keyof typeof headings)[];
export function settled(row: Invoice) {
	return new Big(row.outstanding).eq(0);
}
export function status(row: Invoice) {
	if (row.overdue) return { label: m.invoice_overdue(), variant: 'destructive' } as const;
	if (settled(row)) return { label: m.invoice_settled(), variant: 'success' } as const;
	if (row.receipt_ids.length) return { label: m.invoice_partial(), variant: 'warning' } as const;
	return { label: m.invoice_open(), variant: 'secondary' } as const;
}
export function shown(row: Invoice, key: keyof typeof headings) {
	switch (key) {
		case 'status':
			return status(row).label;
		case 'outstanding':
			return money(row.outstanding);
		case 'gross':
			return money(row.issued.gross);
		case 'issue_date':
		case 'due_date':
			return bookDate(row.issued[key]);
		default:
			return row.issued[key];
	}
}
