import { expect, test } from './services.js';

test('downloads use the current language unless the caller chooses another one', async ({
	page,
	api
}) => {
	const initial = page.waitForRequest('**/api/settings');
	await page.goto('/settings?tab=display');
	const french = (await initial).headers()['accept-language'];
	expect(french).toBe('fr');

	const options = { headers: { 'Accept-Language': french }, parseAs: 'blob' } as const;
	const receipts = await api.GET('/api/receipts/export', options);
	const evidence = await api.GET('/api/purchases/evidence', options);

	expect(receipts.response.headers.get('content-disposition')).toContain('filename=recettes.xlsx');
	expect(evidence.response.headers.get('content-disposition')).toContain(
		'filename=justificatifs.zip'
	);

	await page.locator('#language').click();
	await page.getByRole('option', { name: 'English' }).click();
	await expect(page.getByRole('tab', { name: 'Display' })).toBeVisible();

	const changed = page.waitForRequest(
		(request) => request.method() === 'PATCH' && request.url().endsWith('/api/settings')
	);
	await page.locator('#page-size').fill('25');
	await page.locator('#page-size').blur();
	const english = (await changed).headers()['accept-language'];
	expect(english).toBe('en');

	const headers = { 'Accept-Language': english };
	const purchases = await api.GET('/api/purchases/export', { headers, parseAs: 'blob' });
	const override = await api.GET('/api/purchases/export', {
		headers,
		parseAs: 'blob',
		params: { query: { language: 'fr' } }
	});

	expect(purchases.response.headers.get('content-disposition')).toContain(
		'filename=purchases.xlsx'
	);
	expect(override.response.headers.get('content-disposition')).toContain('filename=depenses.xlsx');
});
