import { expect, test, type Page } from '@playwright/test';

import { FakeApi, type MachineSeed } from './fake-api.js';

const LIST = '/machines?tab=machines';

const environment = {
	name: 'Local Lorient',
	electricity_price: '0.21',
	usage: '0.35',
	fixed_costs: '5400',
	labour_rate: '20'
};

const model = {
	brand: 'Bambu Lab',
	name: 'P1S',
	power_consumption: '110',
	average_lifetime: '21900',
	maintenance_cost: '55'
};

/** A machine nicknamed `nickname`, of the first model in the first environment unless `fields` say otherwise. */
function machine(nickname: string, fields: Partial<MachineSeed> = {}): MachineSeed {
	return {
		nickname,
		machine_model_id: 1,
		environment_id: 1,
		purchase_price: '549',
		additional_parts: '45',
		nozzle_diameter: '400',
		purchase_date: null,
		printed_time: '0',
		...fields
	};
}

/** A fake API with two environments, two models and `machines`. */
function fakeApi(machines: MachineSeed[] = []) {
	return new FakeApi(
		[environment, { ...environment, name: 'Atelier maison', fixed_costs: '0' }],
		[model, { ...model, name: 'H2D', power_consumption: '200' }],
		machines
	);
}

async function open(page: Page, api: FakeApi, path = LIST) {
	await api.install(page);
	await page.goto(path);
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

test('lists machines with their model and environment, sorting, search and pages of 15 rows', async ({
	page
}) => {
	const api = fakeApi([
		machine('Bambi'),
		machine('Krakken', { machine_model_id: 2, environment_id: 2, nozzle_diameter: '600' }),
		...Array.from({ length: 14 }, (_, index) =>
			machine(`Ferme ${String(index + 1).padStart(2, '0')}`, { nozzle_diameter: '200' })
		)
	]);

	await open(page, api);

	await expect(rows(page)).toHaveCount(15);
	await expect(rows(page).first()).toHaveText(
		/Bambi\s*Bambu Lab P1S\s*0,4\smm\s*Local Lorient\s*Disponible/
	);
	await expect(page.getByText(/Données d'exemple/)).toHaveCount(0);

	await page.getByRole('button', { name: 'Buse' }).click();
	await page.getByRole('button', { name: 'Buse' }).click();
	await expect(rows(page).first()).toContainText('Krakken');

	for (const shown of ['0,6 mm', '0.6', 'H2D', 'atelier']) {
		await page.getByPlaceholder('Rechercher…').fill(shown);
		await expect(rows(page)).toHaveCount(1);
		await expect(rows(page).first()).toContainText('Krakken');
	}

	await page.getByPlaceholder('Rechercher…').fill('600');
	await expect(rows(page)).toHaveText(["Aucune machine pour l'instant"]);
});

test('adds a machine, then shows its figures and saves its fields on its page', async ({
	page
}) => {
	const api = fakeApi();

	await open(page, api);
	await expect(rows(page)).toContainText(["Aucune machine pour l'instant"]);
	await page.getByRole('button', { name: 'Nouvelle machine' }).click();

	const dialog = page.getByRole('dialog');

	await dialog.locator('#machine-name').fill('Bambi');
	await dialog.locator('#machine-model').click();
	await page.getByRole('option', { name: 'Bambu Lab P1S' }).click();
	await dialog.locator('#machine-environment').click();
	await page.getByRole('option', { name: 'Atelier maison' }).click();
	await dialog.locator('#machine-nozzle').fill('0.6');
	await dialog.locator('#machine-price').fill('549');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/machines\/machines\/1$/);
	expect(api.savedMachines[0]).toMatchObject({
		nickname: 'Bambi',
		machine_model_id: 1,
		environment_id: 2,
		nozzle_diameter: '600',
		purchase_price: '549',
		printed_time: '0'
	});
	await expect(page.getByRole('heading', { name: 'Bambi' })).toBeVisible();
	await expect(page.getByText('Disponible')).toBeVisible();
	await expect(page.getByText(/0,97\s€\/h/)).toBeVisible();
	await expect(page.getByText(/^0\s%$/)).toBeVisible();

	await page.locator('#machine-parts').fill('45');
	await page.locator('#machine-parts').press('Tab');
	await page.locator('#machine-date').fill('2025-03-14');
	await page.locator('#machine-date').press('Tab');
	await expect.poll(() => api.machines[0].purchase_date).toBe('2025-03-14');
	expect(api.machines[0]).toMatchObject({ additional_parts: '45', state: 'available' });
	expect(api.savedMachines.slice(1)).toEqual([
		{ additional_parts: '45' },
		{ purchase_date: '2025-03-14' }
	]);

	await page.reload();
	await expect(page.locator('#machine-parts')).toHaveValue('45');
	await expect(page.locator('#machine-nozzle')).toHaveValue('0.6');
	await expect(page.locator('#machine-environment')).toHaveText('Atelier maison');
});

test('shows the lifetime used with the tone the API rates it', async ({ page }) => {
	const api = fakeApi([
		machine('Vieille', { printed_time: '18615', lifetime_used: '0.85', lifetime: 'ageing' }),
		machine('Origine', { printed_time: '27375', lifetime_used: '1.25', lifetime: 'worn_out' })
	]);

	await open(page, api, '/machines/machines/1');
	await expect(page.getByText(/^85\s%$/)).toBeVisible();
	await expect(page.locator('[data-slot="progress"] > div')).toHaveClass(/bg-warning/);

	await page.goto('/machines/machines/2');
	await expect(page.getByText(/^125\s%$/)).toBeVisible();
	await expect(page.locator('[data-slot="progress"] > div')).toHaveClass(/bg-destructive/);
});

test('changes a state from the list and from the page, through the state route', async ({
	page
}) => {
	const api = fakeApi([machine('Bambi'), machine('Krakken')]);

	await open(page, api);
	await changeState(page, rows(page).filter({ hasText: 'Bambi' }), 'En panne');

	await expect.poll(() => api.savedStates).toEqual([{ id: 1, state: 'broken' }]);
	await expect(rows(page).filter({ hasText: 'Bambi' })).toContainText('En panne');
	expect(api.savedMachines).toHaveLength(0);

	await page.reload();
	await expect(rows(page).filter({ hasText: 'Bambi' })).toContainText('En panne');

	await rows(page).filter({ hasText: 'Krakken' }).getByRole('link').click();
	await expect(page).toHaveURL(/\/machines\/machines\/2$/);
	await changeState(page, content(page), 'En maintenance');

	await expect.poll(() => api.machines[1].state).toBe('maintenance');
	await page.reload();
	await expect(content(page)).toContainText('En maintenance');
});

test('model and environment pages list their machines, and their lists count them', async ({
	page
}) => {
	const api = fakeApi([
		machine('Bambi'),
		machine('Krakken', { environment_id: 2 }),
		machine('Vieille', { machine_model_id: 2 })
	]);

	await open(page, api, '/machines?tab=models');
	await expect(rows(page).filter({ hasText: 'P1S' }).getByRole('cell').nth(4)).toHaveText('2');
	await expect(rows(page).filter({ hasText: 'H2D' }).getByRole('cell').nth(4)).toHaveText('1');

	await page.goto('/machines?tab=environments');
	await expect(rows(page).filter({ hasText: 'Local Lorient' }).getByRole('cell').nth(5)).toHaveText(
		'2'
	);

	await page.goto('/machines/models/1');

	const attached = page
		.getByRole('main')
		.getByRole('row')
		.filter({ hasNot: page.getByRole('columnheader') });

	await expect(page.getByRole('columnheader', { name: 'Environnement' })).toBeVisible();
	await expect(attached).toHaveCount(2);
	await expect(attached.first()).toHaveText(/Bambi\s*Local Lorient\s*0,4\smm\s*Disponible/);
	await page.getByPlaceholder('Rechercher…').fill('atelier');
	await expect(attached).toHaveCount(1);
	await expect(attached.first()).toContainText('Krakken');

	await page.goto('/machines/environments/1');
	await expect(page.getByRole('columnheader', { name: 'Modèle' })).toBeVisible();
	await expect(attached).toHaveCount(2);
	await expect(attached.last()).toHaveText(/Vieille\s*Bambu Lab H2D/);
	await changeState(page, attached.last(), 'En panne');
	await expect.poll(() => api.machines[2].state).toBe('broken');

	await attached.last().getByRole('link').click();
	await expect(page).toHaveURL(/\/machines\/machines\/3$/);
	await expect(content(page)).toContainText('En panne');
});

test('deleting an environment lists the machines deleted with it', async ({ page }) => {
	const api = fakeApi([
		machine('Bambi'),
		machine('Krakken'),
		machine('Ailleurs', { environment_id: 2 })
	]);

	await open(page, api, '/machines?tab=environments');
	await rows(page)
		.filter({ hasText: 'Local Lorient' })
		.getByRole('button', { name: 'Supprimer' })
		.click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText(
		"L'environnement est supprimé définitivement, avec les machines qui s'y trouvent :"
	);
	await expect(confirmation).toContainText('Bambi');
	await expect(confirmation).toContainText('Krakken');
	await expect(confirmation).not.toContainText('Ailleurs');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(rows(page).filter({ hasText: 'Local Lorient' })).toHaveCount(0);
	await page.getByRole('tab', { name: 'Machines' }).click();
	await expect(rows(page)).toHaveCount(1);
	await expect(rows(page).first()).toContainText('Ailleurs');
});

test('deletes a machine from the list', async ({ page }) => {
	const api = fakeApi([machine('Bambi'), machine('Krakken')]);

	await open(page, api);
	await rows(page).filter({ hasText: 'Bambi' }).getByRole('button', { name: 'Supprimer' }).click();
	await page.getByRole('alertdialog').getByRole('button', { name: 'Supprimer' }).click();

	await expect(rows(page)).toHaveCount(1);
	expect(api.machines.map((item) => item.nickname)).toEqual(['Krakken']);
});

test('says why a machine request failed from its error code', async ({ page }) => {
	const api = fakeApi([machine('Bambi'), machine('Krakken')]);

	await open(page, api);
	await rows(page)
		.filter({ hasText: 'Krakken' })
		.getByRole('button', { name: 'Dupliquer' })
		.click();

	const dialog = page.getByRole('dialog');

	await expect(dialog.locator('#machine-name')).toHaveValue('Krakken (copie)');
	await expect(dialog.locator('#machine-parts')).toHaveValue('45');
	await dialog.locator('#machine-name').fill('Bambi');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	await expect(dialog).toBeVisible();
	expect(api.machines).toHaveLength(2);

	await page.goto('/machines/machines/2');
	await page.locator('#machine-name').fill('Bambi');
	await page.locator('#machine-name').press('Tab');
	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	await expect(page.getByRole('heading', { name: 'Krakken' })).toBeVisible();

	await page.goto('/machines/machines/9');
	await expect(page.getByText("Cet élément n'existe plus.")).toBeVisible();
});

/** Holds the requests `matches` keeps until `release` is called, then lets the fake API answer them. */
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

test('deleting an environment whose machines changed since the confirmation keeps it and asks again', async ({
	page
}) => {
	const api = fakeApi([machine('Ailleurs')]);

	await open(page, api, '/machines?tab=environments');
	await rows(page)
		.filter({ hasText: 'Atelier maison' })
		.getByRole('button', { name: 'Supprimer' })
		.click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText("L'environnement est supprimé définitivement.");
	await expect(confirmation).not.toContainText('Ailleurs');

	// Another tab adds a machine to the environment while the confirmation is open.
	await page.evaluate(
		async (body) => {
			await fetch('/api/machines', {
				method: 'POST',
				headers: { 'Content-Type': 'application/json' },
				body: JSON.stringify(body)
			});
		},
		machine('Bambi', { environment_id: 2 })
	);
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(
		page.getByText(
			'Les machines concernées ont changé ; vérifiez la nouvelle liste puis confirmez à nouveau.'
		)
	).toBeVisible();
	await expect(confirmation).toContainText(
		"L'environnement est supprimé définitivement, avec les machines qui s'y trouvent :"
	);
	await expect(confirmation).toContainText('Bambi');
	expect(api.environments.map((item) => item.name)).toContain('Atelier maison');
	expect(api.machines.map((item) => item.nickname)).toEqual(['Ailleurs', 'Bambi']);

	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(rows(page).filter({ hasText: 'Atelier maison' })).toHaveCount(0);
	expect(api.machines.map((item) => item.nickname)).toEqual(['Ailleurs']);
});

test('a machine opened while its environment saves shows the figures of the saved environment', async ({
	page
}) => {
	const api = fakeApi([machine('Bambi')]);

	await open(page, api, '/machines/environments/1');

	const save = await hold(page, '**/api/environments/1', (method) => method === 'PATCH');

	await page.locator('#environment-labour-rate').fill('25');
	await page.getByRole('main').getByRole('link', { name: 'Bambi' }).click();
	await save.held;
	await expect(page).toHaveURL(/\/machines\/machines\/1$/);
	// The fake API only stores figures; the saved environment makes the machine cost more.
	api.machines[0].hourly_cost = '1.03';
	save.release();

	await expect(page.getByText(/1,03\s€\/h/)).toBeVisible();
	await expect(page.getByText(/0,97\s€\/h/)).toHaveCount(0);
});

test('the list opened while a state saves shows the saved state', async ({ page }) => {
	const api = fakeApi([machine('Bambi')]);

	await open(page, api, '/machines/machines/1');
	await expect(page.getByRole('heading', { name: 'Bambi' })).toBeVisible();

	const save = await hold(page, '**/api/machines/1/state', (method) => method === 'PUT');

	await changeState(page, content(page), 'En panne');
	await save.held;
	await page.getByRole('link', { name: 'Machines' }).first().click();
	await expect(page).toHaveURL(/\/machines$/);
	save.release();

	await expect(rows(page).filter({ hasText: 'Bambi' })).toContainText('En panne');
});

test('a failed state change shows the saved state again, and the state shown can be picked again', async ({
	page
}) => {
	const api = fakeApi([machine('Bambi')]);
	let failures = 1;

	await open(page, api, '/machines/machines/1');
	await page.route('**/api/machines/1/state', (route) =>
		failures-- > 0
			? route.fulfill({ status: 503, json: { code: 'unavailable' } })
			: route.fallback()
	);

	const badge = content(page).getByRole('button', { name: "Changer l'état" });

	await changeState(page, content(page), 'En panne');
	await expect(
		page.getByText("L'API ne peut pas répondre pour l'instant ; réessayez plus tard.")
	).toBeVisible();
	await expect(badge).toHaveText('Disponible');

	await page.locator('#machine-name').fill('Bambino');
	await page.locator('#machine-name').press('Tab');
	await expect(page.getByRole('heading', { name: 'Bambino' })).toBeVisible();
	await expect(page.getByText("L'API ne peut pas répondre pour l'instant")).toHaveCount(0);
	await expect(badge).toHaveText('Disponible');
	expect(api.machines[0].state).toBe('available');

	await changeState(page, content(page), 'Disponible');
	await expect.poll(() => api.savedStates).toEqual([{ id: 1, state: 'available' }]);
	await changeState(page, content(page), 'En panne');
	await expect.poll(() => api.machines[0].state).toBe('broken');
	await expect(badge).toHaveText('En panne');
});

test('shows exact amounts rounded only for display', async ({ page }) => {
	const api = new FakeApi(
		[{ ...environment, electricity_price: '0.064999999999999999987', labour_rate: '20.005' }],
		[model],
		[machine('Bambi', { hourly_cost: '0.064999999999999999987' })]
	);

	await open(page, api, '/machines/machines/1');
	await expect(page.getByText(/^0,06\s€\/h$/)).toBeVisible();

	await page.goto('/machines?tab=environments');
	await expect(rows(page).first()).toContainText(/0,06\s€\/kWh/);
	await expect(rows(page).first()).toContainText(/20,01\s€\/h/);
});

test('a late list of machines never reopens a deletion cancelled since, nor changes another', async ({
	page
}) => {
	const api = fakeApi();
	let holdRefresh = false;
	let release!: () => void;
	let started!: () => void;
	const released = new Promise<void>((resolve) => (release = resolve));
	const held = new Promise<void>((resolve) => (started = resolve));

	await open(page, api, '/machines?tab=environments');
	await page.route(
		(url) => url.pathname === '/api/machines' && url.searchParams.get('environment') === '1',
		async (route) => {
			if (!holdRefresh) return route.fallback();

			holdRefresh = false;
			started();
			await released;

			return route.fallback();
		}
	);
	await rows(page)
		.filter({ hasText: 'Local Lorient' })
		.getByRole('button', { name: 'Supprimer' })
		.click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('Supprimer Local Lorient ?');
	await page.evaluate(async (body) => {
		await fetch('/api/machines', {
			method: 'POST',
			headers: { 'Content-Type': 'application/json' },
			body: JSON.stringify(body)
		});
	}, machine('Bambi'));
	holdRefresh = true;
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await held;
	await confirmation.getByRole('button', { name: 'Annuler' }).click();
	await expect(confirmation).toHaveCount(0);
	// The focus returns to the button that opened it, whose tooltip covers the row above.
	await page.keyboard.press('Escape');
	await rows(page)
		.filter({ hasText: 'Atelier maison' })
		.getByRole('button', { name: 'Supprimer' })
		.click();
	await expect(confirmation).toContainText('Supprimer Atelier maison ?');

	const refreshed = page.waitForResponse(
		(response) => new URL(response.url()).searchParams.get('environment') === '1'
	);

	release();
	await refreshed;
	await expect(confirmation).toContainText('Supprimer Atelier maison ?');
	await expect(confirmation).not.toContainText('Bambi');

	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(rows(page).filter({ hasText: 'Atelier maison' })).toHaveCount(0);
	expect(api.environments.map((item) => item.name)).toEqual(['Local Lorient']);
	expect(api.machines.map((item) => item.nickname)).toEqual(['Bambi']);
});

test('a save in flight never delays the lists it does not change', async ({ page }) => {
	const api = fakeApi([machine('Bambi')]);

	await open(page, api, '/machines/machines/1');
	await expect(page.getByRole('heading', { name: 'Bambi' })).toBeVisible();

	const save = await hold(page, '**/api/machines/1', (method) => method === 'PATCH');

	await page.locator('#machine-name').fill('Bambino');
	await page.locator('#machine-name').press('Tab');
	await save.held;
	await page.getByRole('link', { name: 'Machines' }).first().click();
	await page.getByRole('tab', { name: 'Environnements' }).click();

	await expect(rows(page).filter({ hasText: 'Local Lorient' })).toBeVisible();
	await expect(rows(page).filter({ hasText: 'Atelier maison' })).toBeVisible();

	save.release();
	await page.getByRole('tab', { name: 'Machines' }).click();
	await expect(rows(page).first()).toContainText('Bambino');
});

test('a save ending never discards a field still being typed', async ({ page }) => {
	const api = fakeApi([machine('Bambi')]);

	await open(page, api, '/machines/machines/1');
	await expect(page.locator('#machine-parts')).toHaveValue('45');

	const save = await hold(page, '**/api/machines/1', (method) => method === 'PATCH');

	await page.locator('#machine-name').fill('Bambino');
	await page.locator('#machine-name').press('Tab');
	await save.held;
	await page.locator('#machine-parts').fill('99');

	const saved = page.waitForResponse(
		(response) => response.request().method() === 'PATCH' && response.ok()
	);

	save.release();
	await saved;
	await expect(page.getByRole('heading', { name: 'Bambino' })).toBeVisible();
	await expect(page.locator('#machine-parts')).toHaveValue('99');
	await expect(page.locator('#machine-parts')).toBeFocused();

	await page.locator('#machine-parts').press('Tab');
	await expect.poll(() => api.machines[0].additional_parts).toBe('99');
	expect(api.savedMachines).toEqual([{ nickname: 'Bambino' }, { additional_parts: '99' }]);
	expect(api.machines[0].nickname).toBe('Bambino');
});

test('saves cleared additional parts and purchase date as null', async ({ page }) => {
	const api = fakeApi([machine('Bambi', { purchase_date: '2025-03-14' })]);

	await open(page, api, '/machines/machines/1');
	await expect(page.locator('#machine-date')).toHaveValue('2025-03-14');

	await page.locator('#machine-parts').fill('');
	await page.locator('#machine-parts').press('Tab');
	await expect.poll(() => api.machines[0].additional_parts).toBeNull();

	await page.locator('#machine-date').fill('');
	await page.locator('#machine-date').press('Tab');
	await expect.poll(() => api.machines[0].purchase_date).toBeNull();
	expect(api.savedMachines).toEqual([{ additional_parts: null }, { purchase_date: null }]);
	await expect(page.getByText("Échec de l'enregistrement")).toHaveCount(0);
});

test('a held machine save never blocks another machine, and counts stay unknown until listed', async ({
	page
}) => {
	const api = fakeApi([machine('Bambi'), machine('Krakken', { environment_id: 2 })]);

	await open(page, api, '/machines/machines/2');
	await expect(page.getByRole('heading', { name: 'Krakken' })).toBeVisible();
	await page.getByRole('link', { name: 'Machines' }).first().click();
	await rows(page).filter({ hasText: 'Bambi' }).getByRole('link').click();
	await expect(page.getByRole('heading', { name: 'Bambi' })).toBeVisible();

	const save = await hold(page, '**/api/machines/1', (method) => method === 'PATCH');

	await page.locator('#machine-name').fill('Bambino');
	await page.locator('#machine-name').press('Tab');
	await save.held;

	// Back to the other machine, in another environment, while the save is held.
	await page.goBack();
	await page.goBack();
	await expect(page).toHaveURL(/\/machines\/machines\/2$/);
	await expect(page.getByRole('heading', { name: 'Krakken' })).toBeVisible();
	await expect(page.locator('#machine-name')).toHaveValue('Krakken');
	await expect(page.getByText(/0,97\s€\/h/)).toBeVisible();

	await page.getByRole('link', { name: 'Machines' }).first().click();
	await page.getByRole('tab', { name: 'Environnements' }).click();

	const count = (name: string) => rows(page).filter({ hasText: name }).getByRole('cell').nth(5);

	await expect(rows(page).filter({ hasText: 'Atelier maison' })).toBeVisible();
	await expect(count('Atelier maison')).toHaveText('—');
	await expect(count('Local Lorient')).toHaveText('—');

	save.release();
	await expect(count('Atelier maison')).toHaveText('1');
	await expect(count('Local Lorient')).toHaveText('1');
	await page.getByRole('tab', { name: 'Machines' }).click();
	await expect(rows(page).first()).toContainText('Bambino');
});
