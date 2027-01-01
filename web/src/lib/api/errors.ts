import { m } from '#lib/paraglide/messages.js';

import type { components } from './schema';

type ErrorCode = components['schemas']['ErrorCode'];

/** What each error code tells the user; a new code fails the type check until it has a message. */
const messages: Record<ErrorCode, () => string> = {
	invalid_input: m.error_invalid_input,
	unknown_reference: m.error_unknown_reference,
	name_taken: m.error_name_taken,
	code_taken: m.error_code_taken,
	unit_in_use: m.error_unit_in_use,
	stock_uncounted: m.error_stock_uncounted,
	stock_unavailable: m.error_stock_unavailable,
	stock_not_reserved: m.error_stock_not_reserved,
	stock_protected: m.error_stock_protected,
	stock_changed: m.error_stock_changed,
	profile_taken: m.error_profile_taken,
	variant_taken: m.error_variant_taken,
	sku_taken: m.error_sku_taken,
	recipe_line_kind_mismatch: m.error_recipe_line_kind_mismatch,
	recipe_element_taken: m.error_recipe_element_taken,
	replacement_required: m.error_replacement_required,
	replacement_unit_mismatch: m.error_replacement_unit_mismatch,
	replacement_duplicates: m.error_replacement_duplicates,
	conflict_retry: m.error_conflict_retry,
	not_found: m.error_not_found,
	method_not_allowed: m.error_method_not_allowed,
	unavailable: m.error_unavailable,
	protected_file: m.error_protected_file,
	file_too_large: m.error_file_too_large,
	cross_origin_request: m.error_cross_origin_request
};

/** A failed API request, with the error code the API answered, if it answered at all, and the items it names. */
export class ApiError extends Error {
	readonly code: ErrorCode | undefined;
	readonly items: components['schemas']['Item'][];

	constructor(code: ErrorCode | undefined, items: components['schemas']['Item'][] = []) {
		super(code ?? 'unreachable');
		this.code = code;
		this.items = items;
	}

	/** Waits for a request made with the typed client: its data, or an `ApiError` when it failed. */
	static async unwrap<Data>(
		request: Promise<{ data?: Data; error?: unknown; response: Response }>
	): Promise<Data> {
		let result;

		try {
			result = await request;
		} catch {
			throw new ApiError(undefined);
		}

		if (!result.response.ok)
			throw new ApiError(ApiError.#codeOf(result.error), ApiError.#itemsOf(result.error));

		return result.data as Data;
	}

	/** The translated reason of a failure, from its error code, followed by the labels of the items it names. */
	static message(error: unknown) {
		if (!(error instanceof ApiError) || !error.code) return m.error_unreachable();

		const labels = error.items.map((item) => item.label).join(', ');

		return `${messages[error.code]()} ${labels}`.trim();
	}

	static #itemsOf(body: unknown) {
		const items =
			typeof body === 'object' && body !== null && 'items' in body ? body.items : undefined;

		return Array.isArray(items) ? (items as components['schemas']['Item'][]) : [];
	}

	static #codeOf(body: unknown) {
		const code =
			typeof body === 'object' && body !== null && 'code' in body ? body.code : undefined;

		return typeof code === 'string' && code in messages ? (code as ErrorCode) : undefined;
	}
}
