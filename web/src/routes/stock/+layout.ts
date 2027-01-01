import { listEnvironments } from '../products/products.js';
import type { LayoutLoad } from './$types';

export const load: LayoutLoad = async () => {
	try {
		return { environments: await listEnvironments() };
	} catch (error) {
		return { environments: [], error };
	}
};
