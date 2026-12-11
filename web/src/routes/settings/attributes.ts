import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';

export type Attribute = components['schemas']['AttributeResponse'];
export type AttributeKind = components['schemas']['AttributeKind'];
export type NewAttribute = components['schemas']['Attribute'];
export type AttributeValue = components['schemas']['AttributeValueResponse'];
export type NewAttributeValue = components['schemas']['NewAttributeValueRequest'];
export type AttributeValuePatch = components['schemas']['AttributeValuePatch'];

/** Every attribute. */
export function listAttributes() {
	return ApiError.unwrap(api.GET('/api/attributes')).then((page) => page.records);
}

export function addAttribute(body: NewAttribute) {
	return ApiError.unwrap(api.POST('/api/attributes', { body }));
}

export function renameAttribute(id: number, name: string) {
	const request = api.PATCH('/api/attributes/{id}', { params: { path: { id } }, body: { name } });

	return ApiError.unwrap(request);
}

export function deleteAttribute(id: number) {
	return ApiError.unwrap(api.DELETE('/api/attributes/{id}', { params: { path: { id } } }));
}

/** The values of an attribute, in their order. */
export function listAttributeValues(id: number) {
	return ApiError.unwrap(api.GET('/api/attributes/{id}/values', { params: { path: { id } } }));
}

export function addAttributeValue(id: number, body: NewAttributeValue) {
	const request = api.POST('/api/attributes/{id}/values', { params: { path: { id } }, body });

	return ApiError.unwrap(request);
}

export function changeAttributeValue(id: number, valueId: number, body: AttributeValuePatch) {
	const request = api.PATCH('/api/attributes/{id}/values/{value_id}', {
		params: { path: { id, value_id: valueId } },
		body
	});

	return ApiError.unwrap(request);
}

export function deleteAttributeValue(id: number, valueId: number) {
	const request = api.DELETE('/api/attributes/{id}/values/{value_id}', {
		params: { path: { id, value_id: valueId } }
	});

	return ApiError.unwrap(request);
}

/** A shade, `#rrggbb`, as the colour input shows it: `rgb(r g b)`. */
export function shadeToRgb(shade: string) {
	const [red, green, blue] = [1, 3, 5].map((at) => parseInt(shade.slice(at, at + 2), 16));

	return `rgb(${red} ${green} ${blue})`;
}

/** A colour as the colour input gives it, `rgb(r g b)`, as the shade the API stores: `#rrggbb`. */
export function rgbToShade(rgb: string) {
	const channels = rgb.match(/\d+/g)?.slice(0, 3).map(Number) ?? [0, 0, 0];

	return `#${channels.map((channel) => channel.toString(16).padStart(2, '0')).join('')}`;
}
