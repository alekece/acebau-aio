import type { Page } from '@playwright/test';

import type { components } from '../src/lib/api/schema.js';
import { created, type Client } from './seed.js';
import { expect, test } from './services.js';

type NewMachineModel = components['schemas']['MachineModel'];

const LIST = '/machines?tab=models';

const p200: NewMachineModel = {
	brand: 'Bolt Lab',
	name: 'P200',
	power_consumption: '110',
	average_lifetime: '90000000',
	maintenance_cost: '55'
};

/** Adds `list` in order, so the first gets the identifier 1. */
async function addModels(api: Client, list: NewMachineModel[]) {
	for (const body of list) created(await api.POST('/api/machine-models', { body }));
}

async function model(api: Client, id: number) {
	return created(
		await api.GET('/api/machine-models/{machine_model_id}', {
			params: { path: { machine_model_id: id } }
		})
	);
}

async function models(api: Client) {
	return created(await api.GET('/api/machine-models')).records;
}

/** The bodies the page sends from now on to create or change a machine model, in order. */
function savedModels(page: Page) {
	const bodies: unknown[] = [];

	page.on('request', (request) => {
		if (
			['POST', 'PATCH'].includes(request.method()) &&
			/^\/api\/machine-models(\/\d+)?$/.test(new URL(request.url()).pathname)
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

test('lists models with sorting, search and pages of 15 rows', async ({ page, api }) => {
	await addModels(api, [
		p200,
		{
			brand: 'Printwell',
			name: 'M30+',
			power_consumption: '80',
			average_lifetime: '108000000',
			maintenance_cost: '80'
		},
		...Array.from({ length: 15 }, (_, index) => ({
			...p200,
			brand: 'Cubeprint',
			name: `K${String(index + 1).padStart(2, '0')}`,
			power_consumption: String(200 + index)
		}))
	]);

	await page.goto(LIST);

	await expect(rows(page)).toHaveCount(15);
	await expect(rows(page).first()).toContainText('Bolt Lab');

	await expect(rows(page).first()).toContainText(/110\sW/);
	await expect(rows(page).first()).toContainText(/25\s000\sh/);
	await expect(page.getByRole('columnheader', { name: 'Machines' })).toBeVisible();
	await expect(rows(page).first().getByRole('cell').nth(4)).toHaveText('0');

	await page.getByRole('button', { name: 'Puissance moyenne' }).click();
	await page.getByRole('button', { name: 'Puissance moyenne' }).click();
	await expect(rows(page).first()).toContainText('K15');

	await page.getByPlaceholder('Rechercher…').fill('printwell');
	await expect(rows(page)).toHaveCount(1);
	await expect(rows(page).first()).toContainText('M30+');
	await expect(rows(page).first()).toContainText(/30\s000\sh/);
});

test('searches models in the units they are shown in and sorts close decimals exactly', async ({
	page,
	api
}) => {
	await addModels(api, [
		{ ...p200, brand: 'Anvil', name: 'Higher', power_consumption: '200.000000000000001' },
		{
			...p200,
			brand: 'Bolt Lab',
			name: 'H500',
			power_consumption: '200',
			average_lifetime: '78840000'
		}
	]);

	await page.goto(LIST);

	for (const shown of ['21900', '21 900', '21 900 h']) {
		await page.getByPlaceholder('Rechercher…').fill(shown);
		await expect(rows(page)).toHaveCount(1);
		await expect(rows(page).first()).toContainText('H500');
	}

	await page.getByPlaceholder('Rechercher…').fill('');
	await page.getByRole('button', { name: 'Puissance moyenne' }).click();
	await expect(rows(page).first()).toContainText('H500');
	await page.getByRole('button', { name: 'Puissance moyenne' }).click();
	await expect(rows(page).first()).toContainText('Higher');
});

test('shows the last page left when deleting the only row of a page', async ({ page, api }) => {
	await addModels(
		api,
		Array.from({ length: 16 }, (_, index) => ({
			...p200,
			name: `K${String(index + 1).padStart(2, '0')}`
		}))
	);

	await page.goto(LIST);
	await page.getByRole('button', { name: /page suivante/i }).click();
	await expect(rows(page)).toHaveCount(1);
	await rows(page).first().getByRole('button', { name: 'Supprimer' }).click();
	await page.getByRole('alertdialog').getByRole('button', { name: 'Supprimer' }).click();

	await expect(rows(page)).toHaveCount(15);
	await expect(rows(page).first()).toContainText('K01');
});

test('reopening a model waits for its save from the page left, so no save undoes another', async ({
	page,
	api
}) => {
	await addModels(api, [p200]);

	const saved = savedModels(page);
	let startRename!: () => void;
	let finishRename!: () => void;
	const renameStarted = new Promise<void>((resolve) => (startRename = resolve));
	const renameFinished = new Promise<void>((resolve) => (finishRename = resolve));
	let patches = 0;

	await page.goto('/machines/models/1');
	await page.route('**/api/machine-models/1', async (route) => {
		if (route.request().method() !== 'PATCH' || patches++ > 0) return route.fallback();

		startRename();
		await renameFinished;

		return route.fallback();
	});

	await page.locator('#model-name').fill('P200 Plus');
	await page.locator('#model-name').press('Tab');
	await renameStarted;
	await page.getByRole('link', { name: 'Modèles' }).click();
	await expect(page).toHaveURL(/tab=models$/);
	// The list waits for the save too, so the model is reopened through the history.
	await page.goBack();
	await expect(page).toHaveURL(/\/machines\/models\/1$/);
	finishRename();

	await expect(page.locator('#model-name')).toHaveValue('P200 Plus');
	await page.locator('#model-maintenance').fill('70');
	await page.locator('#model-maintenance').press('Tab');

	await expect.poll(() => saved.length).toBe(2);
	expect(saved).toEqual([{ name: 'P200 Plus' }, { maintenance_cost: '70' }]);
	await expect
		.poll(async () => model(api, 1))
		.toMatchObject({ name: 'P200 Plus', maintenance_cost: '70' });
});

test('adds a model in kilowatts, edits it on its page and deletes it from the list', async ({
	page,
	api
}) => {
	const saved = savedModels(page);

	await page.goto(LIST);
	await expect(rows(page)).toContainText(["Aucun modèle pour l'instant"]);

	await page.getByRole('button', { name: 'Nouveau modèle' }).click();

	const dialog = page.getByRole('dialog');
	const create = dialog.getByRole('button', { name: 'Créer' });

	await expect(create).toBeDisabled();

	await dialog.locator('#model-brand').fill('Bolt Lab');
	await dialog.locator('#model-name').fill('H500');
	await dialog.getByRole('button', { name: 'W', exact: true }).click();
	await page.getByRole('menuitemradio', { name: 'kW' }).click();
	await dialog.locator('#model-power').fill('0.2');
	await dialog.locator('#model-lifetime').fill('21900');
	await expect(create).toBeEnabled();
	await dialog.locator('#model-lifetime').clear();
	await expect(create).toBeDisabled();
	await dialog.locator('#model-lifetime').fill('21900');
	await dialog.locator('#model-maintenance').fill('165');
	await create.click();

	await expect(page).toHaveURL(/\/machines\/models\/1$/);
	await expect(page.getByRole('heading', { name: 'Bolt Lab H500' })).toBeVisible();
	await expect(page.getByText("Aucune machine pour l'instant")).toBeVisible();
	expect(saved[0]).toMatchObject({
		power_consumption: '200',
		average_lifetime: '78840000',
		maintenance_cost: '165'
	});

	await page.locator('#model-maintenance').fill('180');
	await page.locator('#model-maintenance').press('Tab');
	await expect.poll(async () => (await model(api, 1)).maintenance_cost).toBe('180');
	expect(saved.at(-1)).toEqual({ maintenance_cost: '180' });

	await page.reload();
	await expect(page.locator('#model-maintenance')).toHaveValue('180');
	await expect(page.locator('#model-power')).toHaveValue('200');
	await expect(page.locator('#model-lifetime')).toHaveValue('21900');

	await page.getByRole('link', { name: 'Modèles' }).click();

	const h500 = rows(page).filter({ hasText: 'H500' });

	await expect(h500).toContainText(/200\sW/);
	await expect(h500).toContainText(/21\s900\sh/);
	await h500.getByRole('button', { name: 'Supprimer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('La suppression est définitive.');
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(h500).toHaveCount(0);
	expect(await models(api)).toHaveLength(0);
});

test('saves a cleared maintenance as null on creation and on the page', async ({ page, api }) => {
	const saved = savedModels(page);

	await page.goto(LIST);
	await page.getByRole('button', { name: 'Nouveau modèle' }).click();

	const dialog = page.getByRole('dialog');

	await dialog.locator('#model-brand').fill('Bolt Lab');
	await dialog.locator('#model-name').fill('H500');
	await dialog.locator('#model-power').fill('200');
	await dialog.locator('#model-lifetime').fill('21900');
	await dialog.locator('#model-maintenance').fill('');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/machines\/models\/1$/);
	expect(saved[0]).not.toHaveProperty('maintenance_cost');
	expect((await model(api, 1)).maintenance_cost).toBeNull();

	const maintenance = page.locator('#model-maintenance');

	await maintenance.fill('165');
	await maintenance.press('Tab');
	await expect.poll(async () => (await model(api, 1)).maintenance_cost).toBe('165');

	await maintenance.fill('');
	await maintenance.press('Tab');
	await expect.poll(async () => (await model(api, 1)).maintenance_cost).toBeNull();
	expect(saved.at(-1)).toEqual({ maintenance_cost: null });
	await expect(page.getByText("Échec de l'enregistrement")).toHaveCount(0);
});

test('duplicates a model through the dialog, then opens the copy', async ({ page, api }) => {
	await addModels(api, [p200]);

	await page.goto(LIST);
	await rows(page).first().getByRole('button', { name: 'Dupliquer' }).click();

	const dialog = page.getByRole('dialog');

	await expect(dialog.locator('#model-name')).toHaveValue('P200 (copie)');
	await expect(dialog.locator('#model-lifetime')).toHaveValue('25000');
	await expect(dialog.locator('#model-maintenance')).toHaveValue('55');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/machines\/models\/2$/);
	await expect(page.getByRole('heading', { name: 'Bolt Lab P200 (copie)' })).toBeVisible();
	expect(await model(api, 2)).toMatchObject({ ...p200, name: 'P200 (copie)' });
});

test('says why a model request failed from its error code', async ({ page, api }) => {
	await addModels(api, [p200, { ...p200, name: 'H500' }]);

	await page.goto(LIST);
	await rows(page).first().getByRole('button', { name: 'Dupliquer' }).click();
	await page.getByRole('dialog').locator('#model-name').fill('P200');
	await page.getByRole('dialog').getByRole('button', { name: 'Créer' }).click();

	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	await expect(page.getByRole('dialog')).toBeVisible();
	expect(await models(api)).toHaveLength(2);

	await page.goto('/machines/models/2');
	await page.locator('#model-name').fill('P200');
	await page.locator('#model-name').press('Tab');

	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	await expect(page.getByRole('heading', { name: 'Bolt Lab H500' })).toBeVisible();

	await page.goto('/machines/models/9');
	await expect(page.getByText("Cet élément n'existe plus.")).toBeVisible();
});
