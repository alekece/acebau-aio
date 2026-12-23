import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { PageLoad } from './$types';

export const load: PageLoad = async ({ params }) => {
	const id = Number(params.id);
	if (!Number.isSafeInteger(id) || id < 1) return { error: new ApiError('not_found') };
	try {
		const [entries, invoices] = await Promise.all([
			ApiError.unwrap(
				api.GET('/api/receipts/{receipt_id}/history', { params: { path: { receipt_id: id } } })
			),
			ApiError.unwrap(api.GET('/api/invoices'))
		]);
		const invoice = invoices.find((invoice) => invoice.receipt_ids.includes(id));
		return { row: { id, ...entries[entries.length - 1].receipt }, entries, invoice };
	} catch (error) {
		return { error };
	}
};
