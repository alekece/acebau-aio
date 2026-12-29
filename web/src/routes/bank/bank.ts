import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';
import { exactly } from '#lib/format.js';
import { m } from '#lib/paraglide/messages.js';
import { getLocale } from '#lib/paraglide/runtime.js';
import { bookDate } from '../accounting/book.js';
import { authorities, periodLabel } from '../declarations/declarations.js';

export type Movement = components['schemas']['BankMovementRecord'];
export type Classification = Movement['classification'];
type Candidate = components['schemas']['BankCandidate'];
export type Collectible = Extract<Candidate, { kind: 'invoice' }>;
type Transfer = components['schemas']['BankTransfer'];
export type Match = Classification | Collectible | Transfer;
type Account = components['schemas']['BankAccountSummary'];

export function account({ iban, currency }: Pick<Account, 'iban' | 'currency'>) {
	return iban + ' · ' + currency;
}

export function canPurchase(row: Movement) {
	return (
		row.classification === 'unclassified' && row.currency === 'EUR' && row.amount.startsWith('-')
	);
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
	unclassified: { label: m.bank_unclassified, variant: 'info' },
	suggestion: { label: m.bank_suggestion, variant: 'warning' },
	classified: { label: m.bank_classified, variant: 'success' },
	ignored: { label: m.bank_ignored, variant: 'muted' }
} as const;

export const categories = {
	reserve_transfer: m.bank_reserve,
	owner_withdrawal: m.bank_withdrawal,
	owner_contribution: m.bank_contribution
};

export function classify({ id, classification }: Movement, body: Classification) {
	if (classification !== 'unclassified')
		return ApiError.unwrap(
			api.PATCH('/api/bank-movements/{movement_id}/classification', {
				params: { path: { movement_id: id } },
				body: { previous: classification, replacement: body }
			})
		);
	return ApiError.unwrap(
		api.PUT('/api/bank-movements/{movement_id}/classification', {
			params: { path: { movement_id: id } },
			body
		})
	);
}

function payment(candidate: Candidate): Classification | Collectible {
	switch (candidate.kind) {
		case 'invoice':
			return candidate;
		case 'receipt':
			return { receipt: candidate.id };
		case 'purchase':
			return { purchase: candidate.id };
		case 'settlement':
			return { settlement: candidate.id };
	}
}

export async function loadBank(signal: AbortSignal) {
	const [accounts, movements, history, matches, transfers] = await Promise.all([
		ApiError.unwrap(api.GET('/api/bank-accounts', { signal })),
		ApiError.unwrap(api.GET('/api/bank-movements', { signal })),
		ApiError.unwrap(api.GET('/api/bank-cashflow', { signal })),
		ApiError.unwrap(api.GET('/api/bank-matches', { signal })),
		ApiError.unwrap(api.GET('/api/bank-transfers', { signal }))
	]);
	const candidates = new Map<number, Candidate[]>();
	for (const group of matches)
		for (const id of group.movements) candidates.set(id, group.candidates);
	const links = [
		...movements.map((row) => row.classification),
		...matches.flatMap((group) => group.candidates.map(payment))
	].filter((link) => link !== 'unclassified');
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

	function match(link: Classification | Collectible) {
		if (link === 'unclassified') return { status: 'unclassified', label: '' } as const;
		if ('kind' in link)
			return { status: 'suggestion', label: link.reference, invoice: link } as const;
		if ('category' in link) {
			if (link.category === 'ignored') return { status: 'ignored', label: '' } as const;
			return { status: 'classified', label: categories[link.category]() } as const;
		}
		if ('receipt' in link) {
			const invoice = invoiceByReceipt.get(link.receipt);
			const ref = reference.get(link.receipt);
			return {
				status: 'classified',
				label:
					invoice?.issued.reference ?? [m.bank_receipt(), ref ?? `#${link.receipt}`].join(' · '),
				receipt: link.receipt,
				invoice
			} as const;
		}
		if ('purchase' in link) {
			const purchase = purchaseById.get(link.purchase);
			return {
				status: 'classified',
				label: purchase?.payment.supplier ?? m.bank_purchase(),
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
	const transferById = new Map(
		transfers.flatMap((pair) => [pair.credit, pair.debit].map((id) => [id, pair] as const))
	);
	const rows = movements.map((row) => {
		const booked = Date.parse(row.booked_on);
		const reference = row.description
			.split(/Référence\s*:/i)
			.at(-1)
			?.trim()
			.toUpperCase();
		const choices = (candidates.get(row.id) ?? [])
			.filter((candidate) => candidate.kind !== 'invoice' || row.classification === 'unclassified')
			.map((candidate) => {
				const link = payment(candidate);
				const details = match(link);
				const party =
					candidate.kind === 'receipt' || candidate.kind === 'invoice'
						? candidate.customer
						: candidate.kind === 'purchase'
							? candidate.supplier
							: '';
				const reason = m.bank_reason({
					amount: amount({ ...row, amount: candidate.amount }),
					date: bookDate(candidate.date)
				});
				const ref = 'reference' in candidate && candidate.reference?.toUpperCase();
				const exact = !!ref && (reference === ref || row.payout_order?.toUpperCase() === ref);
				const action =
					candidate.kind === 'invoice'
						? m.bank_collect_invoice()
						: candidate.kind === 'receipt'
							? m.bank_attach_receipt()
							: '';
				return {
					link,
					details,
					exact,
					distance: Math.abs(Date.parse(candidate.date) - booked),
					reason: [action, party, exact ? m.bank_exact_reference() : '', reason]
						.filter(Boolean)
						.join(' · ')
				};
			})
			.sort((a, b) => Number(b.exact) - Number(a.exact) || a.distance - b.distance);
		const suggestion =
			row.classification === 'unclassified' && choices.length === 1 ? choices[0] : undefined;
		return {
			...row,
			transfer: row.classification === 'unclassified' ? transferById.get(row.id) : undefined,
			choices,
			suggestion,
			match: suggestion
				? { ...suggestion.details, status: 'suggestion' as const }
				: match(row.classification)
		};
	});
	return { accounts, rows, history };
}

export type Bank = Awaited<ReturnType<typeof loadBank>>;
export type Transaction = Bank['rows'][number];
export type Classify = (row: Transaction, classification: Match) => void;

export function classifyTransfer(body: Transfer) {
	return ApiError.unwrap(api.POST('/api/bank-transfers', { body }));
}

export function collect(movement: Movement, invoice: Collectible, method: string) {
	return ApiError.unwrap(
		api.POST('/api/bank-movements/{movement_id}/collection', {
			params: { path: { movement_id: movement.id } },
			body: { invoice_id: invoice.id, payment_method: method }
		})
	);
}
