import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';
import { exactly } from '#lib/format.js';
import { m } from '#lib/paraglide/messages.js';
import { getLocale } from '#lib/paraglide/runtime.js';
import { authorities, periodLabel } from '../declarations/declarations.js';

type Movement = components['schemas']['BankMovementRecord'];
type Account = components['schemas']['BankAccountSummary'];

export function account({ iban, currency }: Pick<Account, 'iban' | 'currency'>) {
	return iban + ' · ' + currency;
}

export function amount(row: Movement) {
	return exactly(
		new Intl.NumberFormat(getLocale(), {
			style: 'currency',
			currency: row.currency,
			signDisplay: 'exceptZero'
		}),
		row.amount
	);
}

export const statuses = {
	unclassified: { label: m.bank_unclassified, variant: 'secondary' },
	classified: { label: m.bank_classified, variant: 'success' },
	ignored: { label: m.bank_ignored, variant: 'muted' }
} as const;

const categories = {
	reserve_transfer: m.bank_reserve,
	owner_withdrawal: m.bank_withdrawal,
	owner_contribution: m.bank_contribution
};

export async function loadBank(signal: AbortSignal) {
	const [accounts, movements] = await Promise.all([
		ApiError.unwrap(api.GET('/api/bank-accounts', { signal })),
		ApiError.unwrap(api.GET('/api/bank-movements', { signal }))
	]);
	const links = movements
		.map((row) => row.classification)
		.filter((link) => link !== 'unclassified');
	const hasReceipts = links.some((link) => 'receipt' in link);
	const [receipts, invoices, purchases, declarations] = await Promise.all([
		hasReceipts ? ApiError.unwrap(api.GET('/api/receipts', { signal })) : undefined,
		hasReceipts ? ApiError.unwrap(api.GET('/api/invoices', { signal })) : [],
		links.some((link) => 'purchase' in link)
			? ApiError.unwrap(api.GET('/api/purchases', { signal }))
			: undefined,
		links.some((link) => 'settlement' in link)
			? ApiError.unwrap(api.GET('/api/declarations', { signal }))
			: []
	]);
	const invoiceByReceipt = new Map(
		invoices.flatMap((invoice) => invoice.receipt_ids.map((id) => [id, invoice] as const))
	);
	const reference = new Map(receipts?.page.records.map((row) => [row.id, row.reference]));
	const purchaseById = new Map(purchases?.page.records.map((row) => [row.id, row]));
	const declarationById = new Map(declarations.map((row) => [row.id, row]));

	function match(link: Movement['classification']) {
		if (link === 'unclassified') return { status: 'unclassified', label: '' } as const;
		if ('category' in link) {
			if (link.category === 'ignored') return { status: 'ignored', label: '' } as const;
			return { status: 'classified', label: categories[link.category]() } as const;
		}
		if ('receipt' in link) {
			const invoice = invoiceByReceipt.get(link.receipt);
			const ref = reference.get(link.receipt);
			return {
				status: 'classified',
				label: [m.bank_receipt(), ref ?? invoice?.issued.reference].filter(Boolean).join(' · '),
				invoice
			} as const;
		}
		if ('purchase' in link) {
			const purchase = purchaseById.get(link.purchase);
			return {
				status: 'classified',
				label: [m.bank_purchase(), purchase?.payment.reference].filter(Boolean).join(' · '),
				purchase
			} as const;
		}
		const declaration = declarationById.get(link.settlement);
		return {
			status: 'classified',
			label: declaration
				? authorities[declaration.authority]() + ' · ' + periodLabel(declaration.period)
				: m.declarations(),
			declaration
		} as const;
	}
	return { accounts, rows: movements.map((row) => ({ ...row, match: match(row.classification) })) };
}

export type Bank = Awaited<ReturnType<typeof loadBank>>;
export type Transaction = Bank['rows'][number];
