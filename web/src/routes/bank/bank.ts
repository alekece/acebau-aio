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

export function classify(id: number, body: Classification) {
	return ApiError.unwrap(
		api.PUT('/api/bank-movements/{movement_id}/classification', {
			params: { path: { movement_id: id } },
			body
		})
	);
}

function payment(candidate: Candidate): Classification {
	switch (candidate.kind) {
		case 'receipt':
			return { receipt: candidate.id };
		case 'purchase':
			return { purchase: candidate.id };
		case 'settlement':
			return { settlement: candidate.id };
	}
}

async function candidatesFor(rows: Movement[], signal: AbortSignal) {
	const pending = rows.filter((row) => row.classification === 'unclassified');
	const candidates = new Map<number, Candidate[]>();
	// Bound concurrent requests even when an entire statement is still unclassified.
	for (let i = 0; i < pending.length; i += 6) {
		await Promise.all(
			pending.slice(i, i + 6).map(async ({ id }) => {
				const choices = await ApiError.unwrap(
					api.GET('/api/bank-movements/{movement_id}/candidates', {
						params: { path: { movement_id: id } },
						signal
					})
				);
				candidates.set(id, choices);
			})
		);
	}
	return candidates;
}

export async function loadBank(signal: AbortSignal) {
	const [accounts, movements] = await Promise.all([
		ApiError.unwrap(api.GET('/api/bank-accounts', { signal })),
		ApiError.unwrap(api.GET('/api/bank-movements', { signal }))
	]);
	const candidates = await candidatesFor(movements, signal);
	const links = movements
		.flatMap((row) => candidates.get(row.id)?.map(payment) ?? [row.classification])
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

	function match(link: Classification) {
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
				label: [m.bank_receipt(), ref ?? invoice?.issued.reference ?? `#${link.receipt}`].join(
					' · '
				),
				receipt: link.receipt,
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
	const rows = movements.map((row) => {
		const choices = (candidates.get(row.id) ?? []).map((candidate) => {
			const link = payment(candidate);
			const details = match(link);
			const party =
				candidate.kind === 'receipt'
					? candidate.customer
					: candidate.kind === 'purchase'
						? candidate.supplier
						: '';
			const reason = m.bank_reason({ amount: amount(row), date: bookDate(candidate.date) });
			return { link, details, reason: [party, reason].filter(Boolean).join(' · ') };
		});
		const suggestion = choices.length === 1 ? choices[0] : undefined;
		return {
			...row,
			choices,
			suggestion,
			match: suggestion
				? { ...suggestion.details, status: 'suggestion' as const }
				: match(row.classification)
		};
	});
	return { accounts, rows };
}

export type Bank = Awaited<ReturnType<typeof loadBank>>;
export type Transaction = Bank['rows'][number];
export type Classify = (row: Transaction, classification: Classification) => void;
