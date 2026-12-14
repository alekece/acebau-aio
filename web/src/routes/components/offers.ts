import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';

export type Offer = components['schemas']['OfferResponse'];
export type NewOffer = components['schemas']['NewOffer'];
export type NewFilamentOffer = components['schemas']['NewFilamentOffer'];
export type OfferPatch = components['schemas']['OfferPatch'];

/** An item offers sell: a material or a filament, by its identifier. */
export type OfferedItem = { kind: 'materials'; id: number } | { kind: 'filaments'; id: number };

/** The item's offers, from the oldest. */
export function listOffers({ kind, id }: OfferedItem): Promise<Offer[]> {
	const params = { params: { path: { id } } };

	return kind === 'materials'
		? ApiError.unwrap(api.GET('/api/materials/{id}/offers', params))
		: ApiError.unwrap(api.GET('/api/filaments/{id}/offers', params));
}

/** Adds an offer to the item: a material's gives its brand and quantity per lot, a filament's is a spool of 1 kg. */
export function addOffer(item: OfferedItem, body: NewOffer | NewFilamentOffer): Promise<Offer> {
	const params = { path: { id: item.id } };

	return item.kind === 'materials'
		? ApiError.unwrap(api.POST('/api/materials/{id}/offers', { params, body: body as NewOffer }))
		: ApiError.unwrap(api.POST('/api/filaments/{id}/offers', { params, body }));
}

/** Changes the fields of the item's offer `offerId` that `body` holds. */
export function changeOffer(item: OfferedItem, offerId: number, body: OfferPatch): Promise<Offer> {
	const params = { path: { id: item.id, offer_id: offerId } };

	return item.kind === 'materials'
		? ApiError.unwrap(api.PATCH('/api/materials/{id}/offers/{offer_id}', { params, body }))
		: ApiError.unwrap(api.PATCH('/api/filaments/{id}/offers/{offer_id}', { params, body }));
}

/** Deletes the item's offer `offerId` for good. */
export function deleteOffer(item: OfferedItem, offerId: number) {
	const params = { params: { path: { id: item.id, offer_id: offerId } } };

	return item.kind === 'materials'
		? ApiError.unwrap(api.DELETE('/api/materials/{id}/offers/{offer_id}', params))
		: ApiError.unwrap(api.DELETE('/api/filaments/{id}/offers/{offer_id}', params));
}
