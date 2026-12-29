import { readFileSync } from 'node:fs';
import createClient from 'openapi-fetch';

import type { paths } from '../src/lib/api/schema.js';

export type Client = ReturnType<typeof createClient<paths>>;

/** The data of a request that succeeded; throws the API's error otherwise. */
export function created<T>(result: { data?: T; error?: unknown }): T {
	if (result.data === undefined)
		throw new Error(`The request failed: ${JSON.stringify(result.error)}`);

	return result.data;
}

/** Imports a new statement through the same preview and confirmation as the bank screen. */
export async function importStatement(
	api: Client,
	file = {
		name: 'releve.pdf',
		content: readFileSync(
			new URL('../../crates/financial/tests/fixtures/revolut_pro_fr_eur.pdf', import.meta.url)
		).toString('base64')
	}
) {
	const preview = created(await api.POST('/api/bank-statements/preview', { body: file }));
	if (preview.status !== 'parsed' || !preview.confirmation)
		throw new Error('Expected a new statement');
	created(
		await api.POST('/api/bank-statements', { body: { file, confirmation: preview.confirmation } })
	);
}

export const proof = Buffer.from(
	'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=',
	'base64'
);
export function documentUpload() {
	const form = new FormData();
	form.append('file', new Blob([Uint8Array.from(proof)]), 'original.png');
	return { body: { file: 'original.png' }, bodySerializer: () => form };
}

/** Attaches the document required before a return can be filed. */
export async function attachFiling(api: Client, id: number) {
	created(
		await api.POST('/api/declarations/{id}/proofs/{proof}', {
			params: { path: { id, proof: 'filing_receipt' } },
			...documentUpload()
		})
	);
}

/** Makes both monthly returns applicable from January 2020. */
export async function setBusinessDates(api: Client) {
	created(
		await api.PATCH('/api/settings/business', {
			body: { business_start: '2020-01-01', vat_liability: { from: '2020-01-01' } }
		})
	);
}

/** Uploads `content` as `name` through the file route and returns its stored identifier. */
export async function upload(api: Client, name: string, content: Buffer | string): Promise<number> {
	const data = typeof content === 'string' ? Buffer.from(content) : content;
	const file = new File([new Uint8Array(data)], name);

	return created(
		await api.POST('/api/files', {
			body: { file: file as unknown as string },
			bodySerializer: () => {
				const form = new FormData();

				form.append('file', file);

				return form;
			}
		})
	).id;
}

/**
 * Fills the API at `baseUrl` with a small synthetic workshop through its routes: suppliers, an environment, machines,
 * materials and a filament with their offers, and a product. Does nothing when the API already has a supplier.
 */
export async function seed(baseUrl: string): Promise<void> {
	const api: Client = createClient<paths>({ baseUrl });
	const suppliers = created(await api.GET('/api/suppliers'));
	if (suppliers.total > 0) return;

	const plastics = created(
		await api.POST('/api/suppliers', {
			body: {
				name: 'Plastiques Martin',
				email: 'contact@example.com',
				website: 'https://example.com'
			}
		})
	);
	const packaging = created(
		await api.POST('/api/suppliers', { body: { name: 'Cartonnerie du Port' } })
	);
	const workshop = created(
		await api.POST('/api/environments', {
			body: {
				name: 'Atelier',
				electricity_price: '0.25',
				labour_rate: '30',
				usage: '0.5',
				fixed_costs: '1200'
			}
		})
	);
	const model = created(
		await api.POST('/api/machine-models', {
			body: {
				brand: 'Bolt Lab',
				name: 'X300 Pro',
				power_consumption: '350',
				average_lifetime: '18000000',
				maintenance_cost: '150'
			}
		})
	);

	for (const nickname of ['Gauche', 'Droite']) {
		created(
			await api.POST('/api/machines', {
				body: {
					nickname,
					machine_model_id: model.id,
					environment_id: workshop.id,
					nozzle_diameter: '400',
					printed_time: '0',
					purchase_price: '1500',
					state: 'available'
				}
			})
		);
	}

	const socket = created(
		await api.POST('/api/materials', {
			body: { name: 'Douille E27', unit: 'piece', category: { name: 'Électricité' } }
		})
	);
	created(
		await api.POST('/api/materials/{material_id}/offers', {
			params: { path: { material_id: socket.id } },
			body: { supplier_id: plastics.id, lot_price: '12', quantity_per_lot: '10' }
		})
	);

	const box = created(
		await api.POST('/api/materials', {
			body: { name: 'Carton 30 cm', unit: 'piece', kind: 'packaging' }
		})
	);
	created(
		await api.POST('/api/materials/{material_id}/offers', {
			params: { path: { material_id: box.id } },
			body: { supplier_id: packaging.id, lot_price: '45', quantity_per_lot: '50' }
		})
	);

	const filament = created(
		await api.POST('/api/filaments', {
			body: { brand: 'Plastica', colour: 'Blanc coton', shade: '#f4f1ea', kind: { name: 'PLA' } }
		})
	);
	created(
		await api.POST('/api/filaments/{filament_id}/offers', {
			params: { path: { filament_id: filament.id } },
			body: { supplier_id: plastics.id, lot_price: '25', quantity_per_lot: '1000' }
		})
	);

	created(
		await api.POST('/api/products', {
			body: { name: 'Lampe Galet', category: { name: 'Lampe' }, collection: { name: 'Littoral' } }
		})
	);
}
