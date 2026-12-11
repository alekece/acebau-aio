import { parsePhoneNumberFromString } from 'libphonenumber-js';

import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';

export type Supplier = components['schemas']['SupplierRecord'];
export type NewSupplier = components['schemas']['Supplier'];
export type SupplierPatch = components['schemas']['SupplierPatch'];

/** A supplier's fields as its form edits them, an empty text standing for a field left blank. */
export type SupplierForm = { [Field in keyof NewSupplier]-?: string };

export const SUPPLIER_FIELDS = [
	'name',
	'website',
	'email',
	'phone',
	'note'
] as const satisfies ReadonlyArray<keyof NewSupplier>;

/** Every supplier, ordered by name. */
export function listSuppliers() {
	return ApiError.unwrap(api.GET('/api/suppliers')).then((page) => page.records);
}

/** A phone number as people write it: grouped without its prefix when French, such as « 02 97 00 00 00 ». */
export function phoneText(phone: string | null | undefined) {
	if (!phone) return '';

	const number = parsePhoneNumberFromString(phone);

	if (!number) return phone;

	return number.country === 'FR' ? number.formatNational() : number.formatInternational();
}

/** The fields of a supplier as its form shows them. */
export function supplierForm(supplier: NewSupplier): SupplierForm {
	return {
		name: supplier.name,
		website: supplier.website ?? '',
		email: supplier.email ?? '',
		phone: phoneText(supplier.phone),
		note: supplier.note ?? ''
	};
}

/** The fields of a form as the API takes them, a blank optional field cleared. */
export function supplierBody(form: SupplierForm): NewSupplier {
	const optional = (text: string) => (text.trim() === '' ? null : text);

	return {
		name: form.name,
		website: optional(form.website),
		email: optional(form.email),
		phone: optional(form.phone),
		note: optional(form.note)
	};
}
