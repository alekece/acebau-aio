import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import { toast } from 'svelte-sonner';
import type { components } from '#lib/api/schema.js';
import { euros, exactly } from '#lib/format.js';
import { m } from '#lib/paraglide/messages.js';
import { getLocale } from '#lib/paraglide/runtime.js';

export type Declaration = components['schemas']['DeclarationRecord'];

export const authorities = {
	tva: m.declaration_tva,
	urssaf: m.declaration_urssaf
};

export const statuses = {
	preparing: { label: m.declaration_preparing, variant: 'info' },
	payment_due: { label: m.declaration_payment_due, variant: 'warning' },
	paid: { label: m.declaration_paid, variant: 'success' },
	zero_due: { label: m.declaration_zero_due, variant: 'outline' },
	credit_pending: { label: m.declaration_credit_pending, variant: 'warning' },
	credit_received: { label: m.declaration_credit_received, variant: 'success' }
} as const;

export const headings = {
	period: m.declaration_period,
	authority: m.declaration_authority,
	status: m.declaration_status,
	filing_date: m.declaration_filing_date,
	payment_date: m.declaration_payment_date,
	amount: m.declaration_amount
};
export const columns = Object.keys(headings) as (keyof typeof headings)[];

export function periodLabel(period: string, monthOnly = false) {
	return new Intl.DateTimeFormat(getLocale(), {
		month: 'long',
		year: monthOnly ? undefined : 'numeric',
		timeZone: 'UTC'
	}).format(new Date(period));
}

export function shown(declaration: Declaration, column: keyof typeof headings): string {
	switch (column) {
		case 'period':
			return periodLabel(declaration.period);
		case 'authority':
			return authorities[declaration.authority]();
		case 'status':
			return statuses[declaration.status].label();
		case 'filing_date':
		case 'payment_date': {
			const date = declaration[column];
			return date
				? new Intl.DateTimeFormat(getLocale(), { timeZone: 'UTC' }).format(new Date(date))
				: '—';
		}
		case 'amount':
			return declaration.amount == null ? '—' : exactly(euros(), declaration.amount);
	}
}

export async function copyAmount(amount: string) {
	try {
		await navigator.clipboard.writeText(amount);
		toast.success(m.declaration_copied());
	} catch {
		toast.error(m.declaration_copy_failed());
	}
}

export async function prepareReturn(
	period: string,
	authority: Declaration['authority'],
	signal: AbortSignal
) {
	const result = await ApiError.unwrap(api.POST('/api/declarations', { body: { period }, signal }));
	return result.declarations.find((row) => row.period === period && row.authority === authority);
}

export async function readReturn(id: number, signal?: AbortSignal) {
	const params = { path: { id } };
	const detail = await ApiError.unwrap(api.GET('/api/declarations/{id}', { params, signal }));
	const ca3 =
		detail.declaration.authority === 'tva'
			? await ApiError.unwrap(api.GET('/api/declarations/{id}/ca3', { params, signal }))
			: undefined;
	return { detail, ca3 };
}

export type ReturnData = Awaited<ReturnType<typeof readReturn>>;
