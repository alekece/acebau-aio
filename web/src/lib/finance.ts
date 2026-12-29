import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import {
	addEntry,
	builtinReferential,
	listBuiltinEntries
} from '../routes/settings/referentials.js';

type FinanceVocabulary = 'sales_channel' | 'payment_method';
type AccountingPeriod = 'month' | 'all';
const periodKey = 'accounting-period';

export function accountingPeriod(): AccountingPeriod {
	return localStorage.getItem(periodKey) === 'all' ? 'all' : 'month';
}

export function setAccountingPeriod(period: AccountingPeriod) {
	localStorage.setItem(periodKey, period);
}

export async function financeTerms(kind: FinanceVocabulary) {
	return (await listBuiltinEntries(kind)).map(({ name }) => name);
}

export async function addFinanceTerm(kind: FinanceVocabulary, name: string) {
	const referential = await builtinReferential(kind);
	const created = await addEntry(referential.id, { name: name.trim() });
	return created.name;
}

export async function financeActivities() {
	const { activities } = await ApiError.unwrap(api.GET('/api/settings/business'));
	return activities.filter(({ category }) => category !== null).map(({ activity }) => activity);
}
