import Big from 'big.js';
import type { components } from '#lib/api/schema.js';
import { m } from '#lib/paraglide/messages.js';
import { bookDate, money } from '../accounting/book.js';

export type Invoice = components['schemas']['InvoiceRecord'];

export type InvoiceReview = {
	file: File | components['schemas']['JsonFile'];
	preview: components['schemas']['InvoicePreview'];
};

export function encodeOriginal(file: File) {
	return new Promise<components['schemas']['JsonFile']>((resolve, reject) => {
		const reader = new FileReader();
		reader.onload = () =>
			resolve({ name: file.name, content: (reader.result as string).split(',')[1] });
		reader.onerror = reject;
		reader.readAsDataURL(file);
	});
}

export const columnHeadings = {
	issue_date: m.invoice_issue,
	reference: m.receipt_reference,
	customer: m.receipt_customer,
	activity: m.receipt_activity,
	net: m.receipt_net,
	vat: m.settings_vat,
	gross: m.receipt_gross,
	due_date: m.invoice_due,
	collection_date: m.receipt_collection,
	status: m.invoice_status
};
export const columns = Object.keys(columnHeadings) as (keyof typeof columnHeadings)[];
export const headings = {
	...columnHeadings,
	reference: m.purchase_reference,
	issue_date: m.receipt_issue,
	source: m.invoice_source,
	outstanding: m.invoice_balance
};

export function settled(row: Invoice) {
	return new Big(row.outstanding).eq(0);
}
export function status(row: Invoice) {
	if (row.overdue) return { label: m.invoice_overdue(), variant: 'destructive' } as const;
	if (settled(row)) {
		if (row.credit_notes.length)
			return { label: m.invoice_credited(), variant: 'secondary' } as const;
		if (row.receipt_ids.length) return { label: m.invoice_paid(), variant: 'success' } as const;
		return { label: m.invoice_settled(), variant: 'secondary' } as const;
	}
	if (row.receipt_ids.length) return { label: m.invoice_partial(), variant: 'warning' } as const;
	return { label: m.invoice_open(), variant: 'warning' } as const;
}
export function shown(row: Invoice, key: keyof typeof headings) {
	switch (key) {
		case 'status':
			return status(row).label;
		case 'outstanding':
			return money(row.outstanding);
		case 'net':
		case 'vat':
		case 'gross':
			return money(row.issued[key]);
		case 'issue_date':
		case 'due_date':
			return bookDate(row.issued[key]);
		case 'collection_date':
			return row.receipts.map((receipt) => bookDate(receipt.collection_date)).join(', ') || '—';
		default:
			return row.issued[key];
	}
}
