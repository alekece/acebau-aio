import { api } from '../src/lib/api/client.js';
import { getLocale, overwriteGetLocale } from '../src/lib/paraglide/runtime.js';
import { expect, test } from './services.js';

test('downloads use the current language unless the caller chooses another one', async ({
	services
}) => {
	const current = getLocale;
	const options = { baseUrl: services.apiUrl, parseAs: 'blob' } as const;

	try {
		overwriteGetLocale(() => 'fr');
		const receipts = await api.GET('/api/receipts/export', options);
		const evidence = await api.GET('/api/purchases/evidence', options);

		expect(receipts.response.headers.get('content-disposition')).toContain(
			'filename=recettes.xlsx'
		);
		expect(evidence.response.headers.get('content-disposition')).toContain(
			'filename=justificatifs.zip'
		);

		overwriteGetLocale(() => 'en');
		const purchases = await api.GET('/api/purchases/export', options);
		const french = await api.GET('/api/purchases/export', {
			...options,
			params: { query: { language: 'fr' } }
		});

		expect(purchases.response.headers.get('content-disposition')).toContain(
			'filename=purchases.xlsx'
		);
		expect(french.response.headers.get('content-disposition')).toContain('filename=depenses.xlsx');
	} finally {
		overwriteGetLocale(current);
	}
});
