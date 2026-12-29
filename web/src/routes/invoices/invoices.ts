import Big from 'big.js';
import type { components } from '#lib/api/schema.js';
import { m } from '#lib/paraglide/messages.js';
import { bookDate, money } from '../accounting/book.js';

export type Invoice = components['schemas']['InvoiceRecord'];

export type InvoiceReview = {
	file: File | components['schemas']['JsonFile'];
	preview: components['schemas']['InvoicePreview'];
};

export const headings = {
	issue_date: m.invoice_issue,
	reference: m.receipt_reference,
	customer: m.receipt_customer,
	sales_channel: m.invoice_short_channel,
	activity: m.receipt_activity,
	net: m.receipt_net,
	vat: m.settings_vat,
	gross: m.receipt_gross,
	due_date: m.invoice_due,
	collection_date: m.receipt_collected,
	status: m.invoice_status
};
export const columns = Object.keys(headings) as (keyof typeof headings)[];
export function today() {
	return new Intl.DateTimeFormat('sv-SE', {
		year: 'numeric',
		month: '2-digit',
		day: '2-digit'
	}).format(new Date());
}

export function channel(issued: Invoice['issued']) {
	return issued.sales_channel ?? issued.source;
}

export function periods(dates: string[]) {
	const months = dates.map((date) => date.slice(0, 7));
	return [...new Set([...months, ...months.map((month) => month.slice(0, 4))])].sort().reverse();
}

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
		case 'sales_channel':
			return channel(row.issued);
		case 'net':
		case 'vat':
		case 'gross':
			return money(row.issued[key]);
		case 'issue_date':
		case 'due_date':
			return row.issued[key] ? bookDate(row.issued[key]) : '—';
		case 'collection_date':
			return row.receipts.map((receipt) => bookDate(receipt.collection_date)).join(', ') || '—';
		default:
			return row.issued[key];
	}
}

export function breakdown(issued: Invoice['issued']) {
	function amounts({ net, vat }: Pick<Invoice['issued'], 'net' | 'vat'>) {
		return { net: net.trim().replace(',', '.'), vat: vat.trim().replace(',', '.') };
	}
	return {
		...amounts(issued),
		lines: issued.lines.map((line) => ({ description: line.description.trim(), ...amounts(line) }))
	};
}

export function checkedInvoice(issued: Invoice['issued'], gross?: string) {
	if (
		!issued.reference.trim() ||
		!issued.customer.trim() ||
		!issued.issue_date ||
		!issued.activity.trim() ||
		!gross
	)
		return;
	if (issued.due_date && issued.due_date < issued.issue_date) return;
	return {
		...issued,
		...breakdown(issued),
		gross: new Big(gross).toString(),
		reference: issued.reference.trim(),
		customer: issued.customer.trim(),
		due_date: issued.due_date || null
	};
}
