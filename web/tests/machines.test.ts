import type { Page } from '@playwright/test';

import type { components } from '../src/lib/api/schema.js';
import { created, type Client } from './seed.js';
import { expect, test } from './services.js';

type NewMachine = components['schemas']['Machine'];

const LIST = '/machines?tab=machines';

const environment = {
	name: 'Local Lodge',
	electricity_price: '0.21',
	usage: '0.35',
	fixed_costs: '5400',
	labour_rate: '20'
};

const model = {
	brand: 'Bolt Lab',
	name: 'P200',
	power_consumption: '110',
	average_lifetime: '78840000',
	maintenance_cost: '55'
};

/** A machine nicknamed `nickname`, of the first model in the first environment unless `fields` say otherwise. */
function machine(nickname: string, fields: Partial<NewMachine> = {}): NewMachine {
	return {
		nickname,
		machine_model_id: 1,
		environment_id: 1,
		purchase_price: '549',
		additional_parts: '45',
		nozzle_diameter: '400',
		purchase_date: null,
		printed_time: '0',
		state: 'available',
		...fields
	};
}

/** Seeds two environments, two models, `list` of machines, and optional products. */
async function seedMachines(
	api: Client,
	list: NewMachine[] = [],
	products: { category: string; collection: string; name?: string }[] = []
) {
	created(await api.POST('/api/environments', { body: environment }));
	created(
		await api.POST('/api/environments', {
			body: { ...environment, name: 'Atelier maison', fixed_costs: '0' }
		})
	);
	created(await api.POST('/api/machine-models', { body: model }));
	created(
		await api.POST('/api/machine-models', {
			body: { ...model, name: 'H500', power_consumption: '200' }
		})
	);
	for (const body of list) created(await api.POST('/api/machines', { body }));
	for (const item of products) {
		const product = created(
			await api.POST('/api/products', {
				body: {
					category: { name: item.category },
					collection: { name: item.collection },
					...(item.name ? { name: item.name } : {})
				}
			})
		);

		created(
			await api.POST('/api/products/{product_id}/versions', {
				params: { path: { product_id: product.id } },
				body: {
					reseller_divider: '2.2',
					labour_time: '1800',
					environment_id: 1
				}
			})
		);
	}
}

async function readMachine(api: Client, id: number) {
	return created(
		await api.GET('/api/machines/{machine_id}', { params: { path: { machine_id: id } } })
	);
}

async function allMachines(api: Client) {
	return created(await api.GET('/api/machines'));
}

async function allEnvironments(api: Client) {
	return created(await api.GET('/api/environments')).records;
}

/** The bodies the page sends from now on to create or change a machine, in order. */
function savedMachines(page: Page) {
	const bodies: unknown[] = [];

	page.on('request', (request) => {
		if (
			['POST', 'PATCH'].includes(request.method()) &&
			/^\/api\/machines(\/\d+)?$/.test(new URL(request.url()).pathname)
		) {
			bodies.push(request.postDataJSON());
		}
	});

	return bodies;
}

function rows(page: Page) {
	return page
		.getByRole('tabpanel')
		.getByRole('row')
		.filter({ hasNot: page.getByRole('columnheader') });
}

/** The page's own content, inside the app's frame. */
function content(page: Page) {
	return page.getByRole('main').last();
}

/** Picks `state` from the state badge within `scope`. */
async function changeState(page: Page, scope: ReturnType<Page['locator']>, state: string) {
	await scope.getByRole('button', { name: "Changer l'état" }).click();
	await page.getByRole('menuitemradio', { name: state }).click();
}

test('compares hourly cost and lifetime used in Parc › Machines', async ({ page, api }) => {
	const examples = [
		{ name: 'Basil', hours: 17_301, percentage: '79', tone: '' },
		{ name: 'Kestrel', hours: 17_520, percentage: '80', tone: 'text-warning' },
		{ name: 'Rowan', hours: 24_090, percentage: '110', tone: 'text-destructive' }
	];
	await seedMachines(
		api,
		examples.map(({ name, hours }, index) =>
			machine(name, {
				printed_time: String(hours * 3600),
				purchase_price: String(500 + 250 * index)
			})
		)
	);

	await page.goto(LIST);
	const trail = page.getByRole('navigation', { name: "Fil d'Ariane" });
	await expect(trail.getByRole('link', { name: 'Parc' })).toBeVisible();
	await expect(trail.getByText('Machines', { exact: true })).toBeVisible();
	await expect(page.getByRole('tab')).toHaveText(['Machines', 'Modèles', 'Environnements']);

	await expect(page.getByRole('columnheader', { name: 'Durée de vie', exact: true })).toBeVisible();

	for (const { name, percentage, tone } of examples) {
		const row = rows(page).filter({ has: page.getByRole('link', { name, exact: true }) });
		const cost = row.getByRole('cell', { name: /€\/h$/ });
		const value = row.getByRole('button', { name: new RegExp(`^${percentage}\\s%$`) });

		await expect(cost).toBeVisible();
		await expect(value).toBeVisible();
		await expect(row.getByRole('progressbar')).toHaveCount(0);
		await expect(value.locator('svg')).toHaveCount(0);
		await expect(value).toHaveClass(tone ? new RegExp(tone) : /^(?!.*text-(warning|destructive))/);

		if (percentage === '80') {
			await value.hover();
			await expect(page.getByRole('tooltip')).toHaveText(
				/17\s520 h imprimées sur 21\s900 h de durée de vie moyenne · 4\s380 h restantes/
			);
		}

		const costText = await cost.innerText();
		await row.getByRole('link', { name, exact: true }).click();
		await expect(page.getByRole('heading', { name, exact: true })).toBeVisible();
		await expect(page.getByText(costText, { exact: true })).toBeVisible();
		await expect(page.getByText(new RegExp(`^${percentage}\\s%$`))).toBeVisible();
		await page.goBack();
	}

	const rowan = rows(page).filter({ hasText: 'Rowan' });
	const overrun = rowan.getByRole('button', { name: /^110\s%$/ });
	await rowan.getByRole('button', { name: "Changer l'état" }).press('Tab');
	await expect(overrun).toBeFocused();
	await expect(page.getByRole('tooltip')).toHaveText(
		/24\s090 h imprimées sur 21\s900 h de durée de vie moyenne · Dépassement de 2\s190 h/
	);
});

test('marks the configured lifetime warning and caps only the gauge at the rated lifetime', async ({
	page,
	api
}) => {
	await seedMachines(api, [machine('Rowan', { printed_time: String(24_090 * 3600) })]);
	created(await api.PATCH('/api/settings', { body: { lifetime_warning: '0.65' } }));
	await page.goto('/machines/machines/1');
	const gauge = page.getByRole('progressbar', { name: 'Durée de vie utilisée' });
	await expect(page.getByText('Durée de vie', { exact: true })).toBeVisible();
	await expect(page.getByText(/2\s190 h de dépassement/)).toBeVisible();
	await expect(gauge).toHaveAttribute('aria-valuenow', '100');
	await expect(gauge).toHaveAttribute('aria-valuetext', /^110\s%$/);
	await expect(page.getByTitle(/Seuil d'alerte de durée de vie/)).toHaveAttribute(
		'style',
		/left: 65%/
	);
});

test('lists machines with their model and environment, sorting, search and pages of 15 rows', async ({
	page,
	api
}) => {
	await seedMachines(api, [
		machine('Basil'),
		machine('Kestrel', { machine_model_id: 2, environment_id: 2, nozzle_diameter: '600' }),
		...Array.from({ length: 14 }, (_, index) =>
			machine(`Ferme ${String(index + 1).padStart(2, '0')}`, { nozzle_diameter: '200' })
		)
	]);

	await page.goto(LIST);

	await expect(rows(page)).toHaveCount(15);
	await expect(rows(page).first()).toHaveText(
		/Basil\s*Bolt Lab P200\s*Disponible\s*0,4\smm\s*Local Lodge/
	);
	await expect(page.getByText(/Données d'exemple/)).toHaveCount(0);
	await page.getByRole('button', { name: 'Colonnes' }).click();
	const column = page.getByRole('menuitemcheckbox', { name: 'Environnement' });
	await expect(column).toBeVisible();
	expect(await column.evaluate((item) => item.scrollWidth <= item.clientWidth)).toBe(true);
	await page.keyboard.press('Escape');

	await page.getByRole('button', { name: 'Buse' }).click();
	await page.getByRole('button', { name: 'Buse' }).click();
	await expect(rows(page).first()).toContainText('Kestrel');

	for (const shown of ['0,6 mm', '0.6', 'H500', 'atelier']) {
		await page.getByPlaceholder('Rechercher…').fill(shown);
		await expect(rows(page)).toHaveCount(1);
		await expect(rows(page).first()).toContainText('Kestrel');
	}

	await page.getByPlaceholder('Rechercher…').fill('600');
	await expect(rows(page)).toHaveText(['Aucun résultat Effacer la recherche']);
});

test('adds a machine, then shows its figures and saves its fields on its page', async ({
	page,
	api
}) => {
	await seedMachines(api);

	const saved = savedMachines(page);

	await page.goto(LIST);
	await expect(rows(page)).toContainText(["Aucune machine pour l'instant"]);
	await page.getByRole('button', { name: 'Nouvelle machine' }).click();

	const dialog = page.getByRole('dialog');
	const create = dialog.getByRole('button', { name: 'Créer' });

	await expect(create).toBeDisabled();
	await dialog.locator('#machine-name').fill('Basil');
	await dialog.locator('#machine-model').click();
	await page.getByRole('option', { name: 'Bolt Lab P200' }).click();
	await dialog.locator('#machine-environment').click();
	await page.getByRole('option', { name: 'Atelier maison' }).click();
	await dialog.locator('#machine-nozzle').fill('0.6');
	await dialog.locator('#machine-printed-hours').fill('1.5');
	const price = dialog.locator('#machine-price');
	await expect(price).toHaveAttribute('required', '');
	await price.fill('549');
	await expect(create).toBeEnabled();
	await price.clear();
	await expect(create).toBeDisabled();
	await price.press('Enter');
	expect(saved).toEqual([]);
	await price.fill('549');
	await create.press('Enter');

	await expect(page).toHaveURL(/\/machines\/machines\/1$/);
	expect(saved[0]).toMatchObject({
		nickname: 'Basil',
		machine_model_id: 1,
		environment_id: 2,
		nozzle_diameter: '600',
		purchase_price: '549',
		printed_time: '5400'
	});
	await expect(page.getByRole('heading', { name: 'Basil' })).toBeVisible();
	await expect(content(page).getByText('Disponible')).toBeVisible();
	await expect(page.getByText(/0,09\s€\/h/)).toBeVisible();
	await expect(page.getByText(/^0\s%$/)).toBeVisible();

	await page.locator('#machine-parts').fill('45');
	await page.locator('#machine-parts').press('Tab');
	await page.locator('#machine-date').fill('2025-03-14');
	await page.locator('#machine-date').press('Tab');
	await expect.poll(async () => (await readMachine(api, 1)).purchase_date).toBe('2025-03-14');
	expect(await readMachine(api, 1)).toMatchObject({ additional_parts: '45', state: 'available' });
	expect(saved.slice(1)).toEqual([{ additional_parts: '45' }, { purchase_date: '2025-03-14' }]);

	await page.reload();
	await expect(page.locator('#machine-parts')).toHaveValue('45');
	await expect(page.locator('#machine-nozzle')).toHaveValue('0.6');
	await expect(page.locator('#machine-printed-hours')).toHaveValue('1.5');
	await expect(page.locator('#machine-environment')).toHaveText('Atelier maison');
});

test('requires an environment to create a machine even when the other fields are filled', async ({
	page,
	api
}) => {
	created(await api.POST('/api/machine-models', { body: model }));
	await page.goto(LIST);
	await page.getByRole('button', { name: 'Nouvelle machine' }).click();

	const dialog = page.getByRole('dialog');
	await dialog.locator('#machine-model').click();
	await page.getByRole('option', { name: 'Bolt Lab P200' }).click();
	await expect(dialog.locator('#machine-model')).toHaveText('Bolt Lab P200');
	await expect(dialog.locator('#machine-environment')).toHaveText('');
	await dialog.locator('#machine-name').fill('Basil');
	await dialog.locator('#machine-price').fill('549');
	await expect(dialog.getByRole('button', { name: 'Créer' })).toBeDisabled();
});

test('shows the lifetime used with the tone the API rates it', async ({ page, api }) => {
	await seedMachines(api, [
		machine('Vieille', { printed_time: '67014000' }),
		machine('Origine', { printed_time: '98550000' })
	]);

	await page.goto('/machines/machines/1');
	await expect(page.getByText(/^85\s%$/)).toBeVisible();
	await expect(page.locator('[data-slot="progress"] > div')).toHaveClass(/bg-warning/);

	await page.goto('/machines/machines/2');
	await expect(page.getByText(/^125\s%$/)).toBeVisible();
	await expect(page.locator('[data-slot="progress"] > div')).toHaveClass(/bg-destructive/);
});

test('changes a state from the list and from the page, through the machine patch', async ({
	page,
	api
}) => {
	await seedMachines(api, [machine('Basil'), machine('Kestrel')]);

	const saved = savedMachines(page);

	await page.goto(LIST);
	await expect(page.getByRole('columnheader').nth(1)).toHaveText('Modèle');
	await expect(page.getByRole('columnheader').nth(2)).toHaveText('État');
	await changeState(page, rows(page).filter({ hasText: 'Basil' }), 'En panne');

	await expect.poll(async () => (await readMachine(api, 1)).state).toBe('broken');
	expect(saved).toEqual([{ state: 'broken' }]);
	await expect(rows(page).filter({ hasText: 'Basil' })).toContainText('En panne');

	await page.reload();
	await expect(rows(page).filter({ hasText: 'Basil' })).toContainText('En panne');

	await rows(page).filter({ hasText: 'Kestrel' }).getByRole('link').click();
	await expect(page).toHaveURL(/\/machines\/machines\/2$/);
	await changeState(page, content(page), 'En maintenance');

	await expect.poll(async () => (await readMachine(api, 2)).state).toBe('maintenance');
	expect(saved.at(-1)).toEqual({ state: 'maintenance' });
	await page.reload();
	await expect(content(page)).toContainText('En maintenance');
});

test('model and environment pages list their machines, and their lists count them', async ({
	page,
	api
}) => {
	await seedMachines(api, [
		machine('Basil'),
		machine('Kestrel', { environment_id: 2 }),
		machine('Vieille', { machine_model_id: 2 })
	]);

	await page.goto('/machines?tab=models');
	await expect(rows(page).filter({ hasText: 'P200' }).getByRole('cell').nth(4)).toHaveText('2');
	await expect(rows(page).filter({ hasText: 'H500' }).getByRole('cell').nth(4)).toHaveText('1');

	await page.goto('/machines?tab=environments');
	await expect(rows(page).filter({ hasText: 'Local Lodge' }).getByRole('cell').nth(5)).toHaveText(
		'2'
	);

	await page.goto('/machines/models/1');

	const attached = page
		.getByRole('main')
		.getByRole('row')
		.filter({ hasNot: page.getByRole('columnheader') });

	await expect(page.getByRole('columnheader', { name: 'Environnement' })).toBeVisible();
	await expect(attached).toHaveCount(2);
	await expect(attached.first()).toHaveText(/Basil\s*Local Lodge\s*0,4\smm\s*Disponible/);
	await page.getByPlaceholder('Rechercher…').fill('atelier');
	await expect(attached).toHaveCount(1);
	await expect(attached.first()).toContainText('Kestrel');

	await page.goto('/machines/environments/1');
	await expect(page.getByRole('columnheader', { name: 'Modèle' })).toBeVisible();
	await expect(attached).toHaveCount(2);
	await expect(attached.last()).toHaveText(/Vieille\s*Bolt Lab H500/);
	await changeState(page, attached.last(), 'En panne');
	await expect.poll(async () => (await readMachine(api, 3)).state).toBe('broken');

	await attached.last().getByRole('link').click();
	await expect(page).toHaveURL(/\/machines\/machines\/3$/);
	await expect(content(page)).toContainText('En panne');
});

test('deleting an environment without a replacement deletes its machines and product versions', async ({
	page,
	api
}) => {
	await seedMachines(
		api,
		[machine('Basil'), machine('Kestrel'), machine('Ailleurs', { environment_id: 2 })],
		[{ category: 'Lampe', collection: 'Orbit', name: 'Mono' }]
	);

	await page.goto('/machines?tab=environments');
	await rows(page)
		.filter({ hasText: 'Local Lodge' })
		.getByRole('button', { name: 'Supprimer' })
		.click();

	const confirmation = page.getByRole('alertdialog');
	const listed = confirmation.getByRole('row').filter({ hasNot: page.getByRole('columnheader') });

	await expect(listed).toHaveText([
		'Machine Basil',
		'Machine Kestrel',
		'Version de produit Lampe Orbit Mono v1 1 élément lié'
	]);
	await expect(confirmation.getByRole('link', { name: 'Basil' })).toHaveAttribute(
		'href',
		'/machines/machines/1'
	);
	await expect(confirmation.getByRole('link', { name: 'Basil' })).toHaveAttribute(
		'target',
		'_blank'
	);
	await expect(confirmation.getByRole('link', { name: 'Lampe Orbit Mono v1' })).toHaveAttribute(
		'href',
		'/products/1?version=1'
	);
	await expect(confirmation.getByRole('link', { name: 'Basil' })).toHaveCSS(
		'text-decoration-line',
		'line-through'
	);

	await confirmation
		.getByRole('button', { name: 'Voir ce que Lampe Orbit Mono v1 emporte' })
		.click();
	await expect(listed.nth(3)).toHaveText('Produit Lampe Orbit Mono');

	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(rows(page).filter({ hasText: 'Local Lodge' })).toHaveCount(0);
	expect(created(await api.GET('/api/products')).records).toHaveLength(0);
	await page.getByRole('tab', { name: 'Machines' }).click();
	await expect(rows(page)).toHaveCount(1);
	await expect(rows(page).first()).toContainText('Ailleurs');
});

test('deleting an environment with a replacement moves its machines and product versions there', async ({
	page,
	api
}) => {
	await seedMachines(
		api,
		[machine('Basil')],
		[{ category: 'Lampe', collection: 'Orbit', name: 'Mono' }]
	);

	const replacementName = 'Atelier de montage des grandes pièces et des séries de production';
	created(
		await api.PATCH('/api/environments/{environment_id}', {
			params: { path: { environment_id: 2 } },
			body: { name: replacementName }
		})
	);

	await page.goto('/machines?tab=environments');
	await rows(page)
		.filter({ hasText: 'Local Lodge' })
		.getByRole('button', { name: 'Supprimer' })
		.click();

	const confirmation = page.getByRole('alertdialog');
	const listed = confirmation.getByRole('row').filter({ hasNot: page.getByRole('columnheader') });

	await expect(listed).toHaveCount(2);
	await page.setViewportSize({ width: 360, height: 800 });

	const replacement = confirmation.getByLabel('Remplacer par');
	const label = confirmation.locator('label[for="deletion-replacement"]');
	const section = label.locator('..');

	await replacement.click();
	await page.getByRole('option', { name: replacementName }).click();
	await expect(replacement).toHaveText(replacementName);
	await expect
		.poll(async () => {
			const field = (await replacement.boundingBox())!;
			const bounds = (await section.boundingBox())!;
			const labelBounds = (await label.boundingBox())!;

			return (
				Math.abs(field.x - bounds.x) < 1 &&
				Math.abs(field.width - bounds.width) < 1 &&
				field.y >= labelBounds.y + labelBounds.height
			);
		})
		.toBe(true);

	await expect(listed).toHaveText(['Machine Basil', 'Version de produit Lampe Orbit Mono v1']);
	await expect(confirmation.getByRole('link', { name: 'Basil' })).not.toHaveCSS(
		'text-decoration-line',
		'line-through'
	);

	const deletion = page.waitForRequest((request) => request.method() === 'DELETE');

	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	expect(new URL((await deletion).url()).searchParams.get('replacement_id')).toBe('2');

	await expect(rows(page).filter({ hasText: 'Local Lodge' })).toHaveCount(0);
	expect((await allEnvironments(api)).map((item) => item.name)).toEqual([replacementName]);
	expect((await allMachines(api)).map((item) => item.environment_id)).toEqual([2]);
	expect(
		created(
			await api.GET('/api/products/{product_id}/versions', { params: { path: { product_id: 1 } } })
		).map((version) => version.environment_id)
	).toEqual([2]);
});

test('a replacement deleted meanwhile changes nothing and the confirmation reads its lists again', async ({
	page,
	api
}) => {
	await seedMachines(api, [machine('Basil')]);

	await page.goto('/machines?tab=environments');
	await rows(page)
		.filter({ hasText: 'Local Lodge' })
		.getByRole('button', { name: 'Supprimer' })
		.click();

	const confirmation = page.getByRole('alertdialog');
	const replacement = confirmation.getByLabel('Remplacer par');

	await replacement.click();
	await page.getByRole('option', { name: 'Atelier maison' }).click();
	await expect(confirmation.getByRole('link', { name: 'Basil' })).not.toHaveCSS(
		'text-decoration-line',
		'line-through'
	);
	// Another tab deletes the replacement while the confirmation is open.
	await api.DELETE('/api/environments/{environment_id}', {
		params: { path: { environment_id: 2 } }
	});
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(confirmation).toContainText("Ce remplacement n'existe plus");
	await expect(replacement).toHaveCount(0);
	await expect(confirmation.getByRole('link', { name: 'Basil' })).toHaveCSS(
		'text-decoration-line',
		'line-through'
	);
	expect((await allEnvironments(api)).map((item) => item.name)).toEqual(['Local Lodge']);
	expect((await allMachines(api)).map((item) => item.nickname)).toEqual(['Basil']);

	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(confirmation).toBeHidden();
	expect(await allEnvironments(api)).toHaveLength(0);
	expect(await allMachines(api)).toHaveLength(0);
});

test('deleting a model lists the machines and print profiles deleted with it', async ({
	page,
	api
}) => {
	await seedMachines(api, [machine('Basil'), machine('Ailleurs', { machine_model_id: 2 })]);

	const piece1 = created(
		await api.POST('/api/printed-pieces', { body: { reference: 'ORBIT-SOCLE-M' } })
	);
	const v2 = created(
		await api.POST('/api/printed-pieces/{printed_piece_id}/versions', {
			params: { path: { printed_piece_id: piece1.id } },
			body: {}
		})
	);
	const piece2 = created(
		await api.POST('/api/printed-pieces', { body: { reference: 'AUTRE-PIECE' } })
	);
	const profile = {
		nozzle_diameter: '400',
		printing_time: '5040',
		filament_mass: '70',
		pieces_per_plate: 1,
		quality: 5
	};

	created(
		await api.POST(
			'/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}/profiles',
			{
				params: { path: { printed_piece_id: piece1.id, printed_piece_version_id: v2.id } },
				body: { ...profile, machine_model_id: 1 }
			}
		)
	);
	created(
		await api.POST(
			'/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}/profiles',
			{
				params: {
					path: {
						printed_piece_id: piece2.id,
						printed_piece_version_id: piece2.current_version.id
					}
				},
				body: { ...profile, machine_model_id: 2 }
			}
		)
	);

	await page.goto('/machines?tab=models');
	await rows(page).filter({ hasText: 'P200' }).getByRole('button', { name: 'Supprimer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(
		confirmation.getByRole('row').filter({ hasNot: page.getByRole('columnheader') })
	).toHaveText(['Machine Basil', "Profil d'impression ORBIT-SOCLE-M v2 · Bolt Lab P200 · 0.4 mm"]);
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(rows(page).filter({ hasText: 'P200' })).toHaveCount(0);
	expect(
		created(
			await api.GET(
				'/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}/profiles',
				{ params: { path: { printed_piece_id: piece1.id, printed_piece_version_id: v2.id } } }
			)
		)
	).toHaveLength(0);
	expect(
		created(
			await api.GET(
				'/api/printed-pieces/{printed_piece_id}/versions/{printed_piece_version_id}/profiles',
				{
					params: {
						path: {
							printed_piece_id: piece2.id,
							printed_piece_version_id: piece2.current_version.id
						}
					}
				}
			)
		).map((item) => item.id)
	).toEqual([2]);
});

test('deletes a machine from the list', async ({ page, api }) => {
	await seedMachines(api, [machine('Basil'), machine('Kestrel')]);

	await page.goto(LIST);
	await rows(page).filter({ hasText: 'Basil' }).getByRole('button', { name: 'Supprimer' }).click();
	await page.getByRole('alertdialog').getByRole('button', { name: 'Supprimer' }).click();

	await expect(rows(page)).toHaveCount(1);
	expect((await allMachines(api)).map((item) => item.nickname)).toEqual(['Kestrel']);
});

test('says why a machine request failed from its error code', async ({ page, api }) => {
	await seedMachines(api, [machine('Basil'), machine('Kestrel')]);

	await page.goto(LIST);
	await rows(page)
		.filter({ hasText: 'Kestrel' })
		.getByRole('button', { name: 'Dupliquer' })
		.click();

	const dialog = page.getByRole('dialog');

	await expect(dialog.locator('#machine-name')).toHaveValue('Kestrel (copie)');
	await expect(dialog.locator('#machine-parts')).toHaveValue('45');
	await dialog.locator('#machine-name').fill('Basil');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	await expect(dialog).toBeVisible();
	expect(await allMachines(api)).toHaveLength(2);

	await page.goto('/machines/machines/2');
	await page.locator('#machine-name').fill('Basil');
	await page.locator('#machine-name').press('Tab');
	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	await expect(page.getByRole('heading', { name: 'Kestrel' })).toBeVisible();

	await page.goto('/machines/machines/9');
	await expect(page.getByText("Cet élément n'existe plus.")).toBeVisible();
});

/** Holds the requests `matches` keeps until `release` is called, then lets the API answer them. */
async function hold(page: Page, url: string, matches: (method: string) => boolean) {
	let release!: () => void;
	let started!: () => void;
	const released = new Promise<void>((resolve) => (release = resolve));
	const held = new Promise<void>((resolve) => (started = resolve));

	await page.route(url, async (route) => {
		if (!matches(route.request().method())) return route.fallback();

		started();
		await released;

		return route.fallback();
	});

	return { held, release };
}

test('a machine opened while its environment saves shows the figures of the saved environment', async ({
	page,
	api
}) => {
	await seedMachines(api, [machine('Basil')]);

	await page.goto('/machines/environments/1');

	const save = await hold(page, '**/api/environments/1', (method) => method === 'PATCH');

	await page.locator('#environment-fixed-costs').fill('900');
	await page.getByRole('main').getByRole('link', { name: 'Basil' }).click();
	await save.held;
	await expect(page).toHaveURL(/\/machines\/machines\/1$/);
	save.release();

	await expect(page.getByText(/3,61\s€\/h/)).toBeVisible();
	await expect(page.getByText(/1,85\s€\/h/)).toHaveCount(0);
});

test('a machine read while its environment save ends shows the figures of the saved environment', async ({
	page,
	api
}) => {
	await seedMachines(api, [machine('Basil')]);
	let answer!: () => void;
	const answered = new Promise<void>((resolve) => (answer = resolve));

	await page.goto('/machines/environments/1');

	const save = await hold(page, '**/api/environments/1', (method) => method === 'PATCH');

	// The first read of the machine answers what the API had before the environment was saved.
	await page.route('**/api/machines/1', async (route) => {
		if (route.request().method() !== 'GET') return route.fallback();

		const response = await route.fetch();
		const before: unknown = await response.json();

		await page.unroute('**/api/machines/1');
		await answered;

		return route.fulfill({ response, json: before });
	});
	await page.locator('#environment-fixed-costs').fill('900');
	await page.getByRole('main').getByRole('link', { name: 'Basil' }).click();
	await save.held;
	await expect(page).toHaveURL(/\/machines\/machines\/1$/);

	const saved = page.waitForResponse(
		(response) =>
			response.url().endsWith('/api/environments/1') && response.request().method() === 'PATCH'
	);

	save.release();
	await saved;
	answer();

	await expect(page.getByText(/3,61\s€\/h/)).toBeVisible();
	await expect(page.getByText(/1,85\s€\/h/)).toHaveCount(0);
});

test('the list opened while a state saves shows the saved state', async ({ page, api }) => {
	await seedMachines(api, [machine('Basil')]);

	await page.goto('/machines/machines/1');
	await expect(page.getByRole('heading', { name: 'Basil' })).toBeVisible();

	const save = await hold(page, '**/api/machines/1', (method) => method === 'PATCH');

	await changeState(page, content(page), 'En panne');
	await save.held;
	await page.getByRole('link', { name: 'Parc', exact: true }).first().click();
	await expect(page).toHaveURL(/\/machines$/);
	save.release();

	await expect(rows(page).filter({ hasText: 'Basil' })).toContainText('En panne');
});

test('a failed state save is sent again with the next save, like any field', async ({
	page,
	api
}) => {
	await seedMachines(api, [machine('Basil')]);

	const saved = savedMachines(page);
	let failures = 1;

	await page.goto('/machines/machines/1');
	await page.route('**/api/machines/1', (route) =>
		route.request().method() === 'PATCH' && failures-- > 0
			? route.fulfill({ status: 503, json: { code: 'unavailable' } })
			: route.fallback()
	);

	const badge = content(page).getByRole('button', { name: "Changer l'état" });

	await changeState(page, content(page), 'En panne');
	await expect(
		page.getByText("L'API ne peut pas répondre pour l'instant ; réessayez plus tard.")
	).toBeVisible();
	await expect(badge).toHaveText('En panne');
	expect((await readMachine(api, 1)).state).toBe('available');

	await page.locator('#machine-name').fill('Bambino');
	await page.locator('#machine-name').press('Tab');
	await expect(page.getByRole('heading', { name: 'Bambino' })).toBeVisible();
	await expect.poll(async () => (await readMachine(api, 1)).state).toBe('broken');
	expect(saved.at(-1)).toEqual({ nickname: 'Bambino', state: 'broken' });
	await expect(badge).toHaveText('En panne');
});

test('shows exact amounts rounded only for display', async ({ page, api }) => {
	created(await api.PATCH('/api/settings', { body: { overhead_rate: '0' } }));
	created(
		await api.POST('/api/environments', {
			body: {
				...environment,
				electricity_price: '0.064999999999999999987',
				fixed_costs: '0',
				labour_rate: '20.005'
			}
		})
	);
	created(
		await api.POST('/api/machine-models', {
			body: { ...model, power_consumption: '1000', maintenance_cost: '0' }
		})
	);
	created(
		await api.POST('/api/machines', {
			body: machine('Basil', { purchase_price: '0', additional_parts: '0' })
		})
	);

	await page.goto('/machines/machines/1');
	await expect(page.getByText(/^0,06\s€\/h$/)).toBeVisible();

	await page.goto('/machines?tab=environments');
	await expect(rows(page).first()).toContainText(/0,06\s€\/kWh/);
	await expect(rows(page).first()).toContainText(/20,01\s€\/h/);
});

test('a late list of what a deletion touches never shows in a deletion asked after it', async ({
	page,
	api
}) => {
	await seedMachines(api, [machine('Basil', { environment_id: 2 })]);
	let release!: () => void;
	let started!: () => void;
	const released = new Promise<void>((resolve) => (release = resolve));
	const held = new Promise<void>((resolve) => (started = resolve));

	await page.goto('/machines?tab=environments');
	await page.route('**/api/environments/2/deletion-impact', async (route) => {
		started();
		await released;

		return route.fallback();
	});
	await rows(page)
		.filter({ hasText: 'Atelier maison' })
		.getByRole('button', { name: 'Supprimer' })
		.click();
	await held;

	const confirmation = page.getByRole('alertdialog');

	await confirmation.getByRole('button', { name: 'Annuler' }).click();
	await rows(page)
		.filter({ hasText: 'Local Lodge' })
		.getByRole('button', { name: 'Supprimer' })
		.click();
	await expect(confirmation).toContainText('Supprimer Local Lodge ?');
	await expect(confirmation.getByRole('button', { name: 'Supprimer' })).toBeEnabled();

	const listed = page.waitForResponse((response) =>
		response.url().endsWith('/environments/2/deletion-impact')
	);

	release();
	await listed;
	await expect(confirmation).toContainText('Supprimer Local Lodge ?');
	await expect(confirmation).not.toContainText('Basil');

	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(rows(page).filter({ hasText: 'Local Lodge' })).toHaveCount(0);
	expect((await allEnvironments(api)).map((item) => item.name)).toEqual(['Atelier maison']);
	expect((await allMachines(api)).map((item) => item.nickname)).toEqual(['Basil']);
});

test('a save in flight never delays the lists it does not change', async ({ page, api }) => {
	await seedMachines(api, [machine('Basil')]);

	await page.goto('/machines/machines/1');
	await expect(page.getByRole('heading', { name: 'Basil' })).toBeVisible();

	const save = await hold(page, '**/api/machines/1', (method) => method === 'PATCH');

	await page.locator('#machine-name').fill('Bambino');
	await page.locator('#machine-name').press('Tab');
	await save.held;
	await page.getByRole('link', { name: 'Parc', exact: true }).first().click();
	await page.getByRole('tab', { name: 'Environnements' }).click();

	await expect(rows(page).filter({ hasText: 'Local Lodge' })).toBeVisible();
	await expect(rows(page).filter({ hasText: 'Atelier maison' })).toBeVisible();

	save.release();
	await page.getByRole('tab', { name: 'Machines' }).click();
	await expect(rows(page).first()).toContainText('Bambino');
});

test('a save ending never discards a field still being typed', async ({ page, api }) => {
	await seedMachines(api, [machine('Basil')]);

	const saved = savedMachines(page);

	await page.goto('/machines/machines/1');
	await expect(page.locator('#machine-parts')).toHaveValue('45');

	const save = await hold(page, '**/api/machines/1', (method) => method === 'PATCH');

	await page.locator('#machine-name').fill('Bambino');
	await page.locator('#machine-name').press('Tab');
	await save.held;
	await page.locator('#machine-parts').fill('99');

	const finished = page.waitForResponse(
		(response) => response.request().method() === 'PATCH' && response.ok()
	);

	save.release();
	await finished;
	await expect(page.getByRole('heading', { name: 'Bambino' })).toBeVisible();
	await expect(page.locator('#machine-parts')).toHaveValue('99');
	await expect(page.locator('#machine-parts')).toBeFocused();

	await page.locator('#machine-parts').press('Tab');
	await expect.poll(async () => (await readMachine(api, 1)).additional_parts).toBe('99');
	expect(saved).toEqual([{ nickname: 'Bambino' }, { additional_parts: '99' }]);
	expect((await readMachine(api, 1)).nickname).toBe('Bambino');
});

test('saves cleared additional parts and purchase date as null', async ({ page, api }) => {
	await seedMachines(api, [machine('Basil', { purchase_date: '2025-03-14' })]);

	const saved = savedMachines(page);

	await page.goto('/machines/machines/1');
	await expect(page.locator('#machine-date')).toHaveValue('2025-03-14');

	await page.locator('#machine-parts').fill('');
	await page.locator('#machine-parts').press('Tab');
	await expect.poll(async () => (await readMachine(api, 1)).additional_parts).toBeNull();

	await page.locator('#machine-date').fill('');
	await page.locator('#machine-date').press('Tab');
	await expect.poll(async () => (await readMachine(api, 1)).purchase_date).toBeNull();
	expect(saved).toEqual([{ additional_parts: null }, { purchase_date: null }]);
	await expect(page.getByText("Échec de l'enregistrement")).toHaveCount(0);
});

test('a held machine save never blocks another machine, its counts or the machines of an environment', async ({
	page,
	api
}) => {
	await seedMachines(api, [machine('Basil'), machine('Kestrel', { environment_id: 2 })]);

	await page.goto('/machines/machines/2');
	await expect(page.getByRole('heading', { name: 'Kestrel' })).toBeVisible();
	await page.getByRole('link', { name: 'Parc', exact: true }).first().click();
	await rows(page).filter({ hasText: 'Basil' }).getByRole('link').click();
	await expect(page.getByRole('heading', { name: 'Basil' })).toBeVisible();

	const save = await hold(page, '**/api/machines/1', (method) => method === 'PATCH');

	await page.locator('#machine-name').fill('Bambino');
	await page.locator('#machine-name').press('Tab');
	await save.held;

	// Back to the other machine, in another environment, while the save is held.
	await page.goBack();
	await page.goBack();
	await expect(page).toHaveURL(/\/machines\/machines\/2$/);
	await expect(page.getByRole('heading', { name: 'Kestrel' })).toBeVisible();
	await expect(page.locator('#machine-name')).toHaveValue('Kestrel');
	await expect(page.getByText(/0,09\s€\/h/)).toBeVisible();

	await page.getByRole('link', { name: 'Parc', exact: true }).first().click();
	await page.getByRole('tab', { name: 'Environnements' }).click();

	const count = (name: string) => rows(page).filter({ hasText: name }).getByRole('cell').nth(5);

	// A nickname changes no count, so the counts never wait for it.
	await expect(count('Atelier maison')).toHaveText('1');
	await expect(count('Local Lodge')).toHaveText('1');

	await rows(page).filter({ hasText: 'Atelier maison' }).getByRole('link').click();
	await expect(page.getByRole('main').getByRole('link', { name: 'Kestrel' })).toBeVisible();

	save.release();
	await page.getByRole('link', { name: 'Parc', exact: true }).first().click();
	await expect(rows(page).first()).toContainText('Bambino');
});

test('moving a machine updates the counts and the costs of the machines it leaves', async ({
	page,
	api
}) => {
	await seedMachines(api, [machine('Basil'), machine('Kestrel')]);

	await page.goto('/machines/machines/2');
	await expect(page.getByRole('heading', { name: 'Kestrel' })).toBeVisible();
	await expect(page.getByText(/0,97\s€\/h/)).toBeVisible();
	await page.getByRole('link', { name: 'Parc', exact: true }).first().click();
	await rows(page).filter({ hasText: 'Basil' }).getByRole('link').click();
	await expect(page.getByRole('heading', { name: 'Basil' })).toBeVisible();

	const save = await hold(page, '**/api/machines/1', (method) => method === 'PATCH');

	await page.locator('#machine-environment').click();
	await page.getByRole('option', { name: 'Atelier maison' }).click();
	await save.held;

	// Back to the machine left behind while the move is held.
	await page.goBack();
	await page.goBack();
	await expect(page).toHaveURL(/\/machines\/machines\/2$/);
	await expect(page.getByText(/0,97\s€\/h/)).toBeVisible();
	save.release();

	await expect(page.getByText(/1,85\s€\/h/)).toBeVisible();
	await expect(page.getByText(/0,97\s€\/h/)).toHaveCount(0);
});

test('a deletion reads its list again when the window regains focus, keeping a machine that moved away', async ({
	page,
	api
}) => {
	await seedMachines(api, [machine('Basil'), machine('Kestrel')]);

	await page.goto('/machines?tab=environments');

	const count = (name: string) => rows(page).filter({ hasText: name }).getByRole('cell').nth(5);

	await expect(count('Local Lodge')).toHaveText('2');
	await rows(page)
		.filter({ hasText: 'Local Lodge' })
		.getByRole('button', { name: 'Supprimer' })
		.click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('Basil');
	// Another tab moves Basil away while the confirmation is open, then the user comes back.
	created(
		await api.PATCH('/api/machines/{machine_id}', {
			params: { path: { machine_id: 1 } },
			body: { environment_id: 2 }
		})
	);
	await page.evaluate(() => window.dispatchEvent(new Event('focus')));
	await expect(confirmation).not.toContainText('Basil');
	await expect(confirmation).toContainText('Kestrel');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(rows(page).filter({ hasText: 'Local Lodge' })).toHaveCount(0);
	await expect(count('Atelier maison')).toHaveText('1');
	await page.getByRole('tab', { name: 'Machines' }).click();
	await expect(rows(page)).toHaveCount(1);
	await expect(rows(page).first()).toContainText('Basil');
	expect((await allMachines(api)).map((item) => item.nickname)).toEqual(['Basil']);
});

test('keeps machine actions within the viewport on mobile', async ({ page, api }) => {
	await seedMachines(api, [machine('Imprimante de la grande salle de prototypage')]);
	await page.setViewportSize({ width: 390, height: 844 });
	await page.goto(LIST);
	const actions = page.getByRole('button', { name: 'Actions', exact: true }).first();
	await expect(actions).toBeVisible();
	await expect(page.locator('html')).toHaveJSProperty('scrollWidth', 390);
	await expect(page.getByRole('button', { name: 'Nouvelle machine' })).toBeInViewport({ ratio: 1 });
	await actions.click();
	await expect(page.getByRole('menu')).toBeVisible();
	await page.keyboard.press('Escape');
	expect(await page.evaluate(() => window.scrollX)).toBe(0);
});
