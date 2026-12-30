import { redirect } from '@sveltejs/kit';
import type { PageLoad } from './$types';

export const load: PageLoad = ({ url }) => {
	const query = new URLSearchParams(url.search);
	query.set('tab', 'invoices');
	redirect(307, '/accounting?' + query.toString());
};
