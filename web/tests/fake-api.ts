import type { Page } from '@playwright/test';

import type { components } from '../src/lib/api/schema.js';

type DeletionImpact = components['schemas']['DeletionImpact'];

/** Answers one product deletion-impact read without changing the other API requests. */
export async function fakeProductDeletionImpact(
	page: Page,
	productId: number,
	impact: DeletionImpact[]
) {
	await page.route(`**/api/products/${productId}/deletion-impact`, (route) =>
		route.fulfill({ json: impact })
	);
}

/** Answers one printed piece deletion-impact read without changing the other API requests. */
export async function fakePieceDeletionImpact(
	page: Page,
	pieceId: number,
	impact: DeletionImpact[]
) {
	await page.route(`**/api/printed-pieces/${pieceId}/deletion-impact`, (route) =>
		route.fulfill({ json: impact })
	);
}
