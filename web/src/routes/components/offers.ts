import { api } from '#lib/api/client.js';
import { ApiError } from '#lib/api/errors.js';
import type { components } from '#lib/api/schema.js';

export type Offer = components['schemas']['OfferResponse'];
export type NewOffer = components['schemas']['NewOffer'];
export type NewFilamentOffer = components['schemas']['NewFilamentOffer'];
export type OfferPatch = components['schemas']['OfferPatch'];
export type SupplierOffer = components['schemas']['SupplierOfferResponse'];

/** An item offers sell: a material or a filament, by its identifier. */
export type OfferedItem = { kind: 'materials'; id: number } | { kind: 'filaments'; id: number };

/** The item's offers, from the oldest. */
export function listOffers({ kind, id }: OfferedItem): Promise<Offer[]> {
	return kind === 'materials'
		? ApiError.unwrap(
				api.GET('/api/materials/{material_id}/offers', { params: { path: { material_id: id } } })
			)
		: ApiError.unwrap(
				api.GET('/api/filaments/{filament_id}/offers', { params: { path: { filament_id: id } } })
			);
}

/** The item `offer` sells. */
export function offeredItem(offer: Offer): OfferedItem {
	return offer.material_id === null
		? { kind: 'filaments', id: offer.filament_id! }
		: { kind: 'materials', id: offer.material_id };
}

/** The offers of the supplier `supplierId`, materials and filaments together, by item name. */
export function listSupplierOffers(supplierId: number): Promise<SupplierOffer[]> {
	const params = { params: { path: { supplier_id: supplierId } } };

	return ApiError.unwrap(api.GET('/api/suppliers/{supplier_id}/offers', params));
}

/** Adds an offer to the item: a material's gives its brand and quantity per lot, a filament's gives a price per kg and optional pack size. */
export function addOffer(item: OfferedItem, body: NewOffer | NewFilamentOffer): Promise<Offer> {
	return item.kind === 'materials'
		? ApiError.unwrap(
				api.POST('/api/materials/{material_id}/offers', {
					params: { path: { material_id: item.id } },
					body: body as NewOffer
				})
			)
		: ApiError.unwrap(
				api.POST('/api/filaments/{filament_id}/offers', {
					params: { path: { filament_id: item.id } },
					body
				})
			);
}

/** Changes the fields of the item's offer `offerId` that `body` holds. */
export function changeOffer(item: OfferedItem, offerId: number, body: OfferPatch): Promise<Offer> {
	return item.kind === 'materials'
		? ApiError.unwrap(
				api.PATCH('/api/materials/{material_id}/offers/{offer_id}', {
					params: { path: { material_id: item.id, offer_id: offerId } },
					body
				})
			)
		: ApiError.unwrap(
				api.PATCH('/api/filaments/{filament_id}/offers/{offer_id}', {
					params: { path: { filament_id: item.id, offer_id: offerId } },
					body
				})
			);
}

/** Deletes the item's offer `offerId` for good. */
export function deleteOffer(item: OfferedItem, offerId: number) {
	return item.kind === 'materials'
		? ApiError.unwrap(
				api.DELETE('/api/materials/{material_id}/offers/{offer_id}', {
					params: { path: { material_id: item.id, offer_id: offerId } }
				})
			)
		: ApiError.unwrap(
				api.DELETE('/api/filaments/{filament_id}/offers/{offer_id}', {
					params: { path: { filament_id: item.id, offer_id: offerId } }
				})
			);
}
