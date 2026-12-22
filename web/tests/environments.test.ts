import type { Page, Request } from '@playwright/test';

import type { components } from '../src/lib/api/schema.js';
import { created, type Client } from './seed.js';
import { expect, test } from './services.js';

type NewEnvironment = components['schemas']['Environment'];

const LIST = '/machines?tab=environments';

const workshop: NewEnvironment = {
	name: 'Atelier maison',
	electricity_price: '0.18',
	usage: '0.5',
	fixed_costs: '0',
	labour_rate: '15'
};

/** Adds `list` in order, so the first gets the identifier 1. */
async function addEnvironments(api: Client, list: NewEnvironment[]) {
	for (const body of list) created(await api.POST('/api/environments', { body }));
}

async function environment(api: Client, id: number) {
	return created(
		await api.GET('/api/environments/{environment_id}', {
			params: { path: { environment_id: id } }
		})
	);
}

async function environments(api: Client) {
	return created(await api.GET('/api/environments')).records;
}

/** The bodies the page sends from now on to create or change an environment, in order. */
function savedEnvironments(page: Page) {
	const bodies: unknown[] = [];

	page.on('request', (request) => {
		if (
			['POST', 'PATCH'].includes(request.method()) &&
			/^\/api\/environments(\/\d+)?$/.test(new URL(request.url()).pathname)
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

test('lists environments with sorting, search and pages of 15 rows', async ({ page, api }) => {
	await addEnvironments(api, [
		workshop,
		{ ...workshop, name: 'Local Lodge', labour_rate: '20', fixed_costs: '5400' },
		...Array.from({ length: 15 }, (_, index) => ({
			...workshop,
			name: `Usine ${String(index + 1).padStart(2, '0')}`,
			labour_rate: String(30 + index)
		}))
	]);

	await page.goto(LIST);

	await expect(rows(page)).toHaveCount(15);
	await expect(rows(page).first()).toContainText('Atelier maison');

	const lodge = rows(page).filter({ hasText: 'Local Lodge' });

	await expect(lodge).toContainText(/450,00\s€\/mois/);
	await expect(lodge).toContainText(/50\s%/);
	await expect(page.getByRole('columnheader', { name: 'Machines' })).toBeVisible();
	await expect(lodge.getByRole('cell').nth(5)).toHaveText('0');

	await page.getByRole('button', { name: "Main d'œuvre" }).click();
	await page.getByRole('button', { name: "Main d'œuvre" }).click();
	await expect(rows(page).first()).toContainText('Usine 15');

	await page.getByPlaceholder('Rechercher…').fill('lodge');
	await expect(rows(page)).toHaveCount(1);
	await expect(rows(page).first()).toContainText('Local Lodge');

	for (const shown of ['450,00 €', '450.00']) {
		await page.getByPlaceholder('Rechercher…').fill(shown);
		await expect(rows(page)).toHaveCount(1);
		await expect(rows(page).first()).toContainText('Local Lodge');
	}

	await page.getByPlaceholder('Rechercher…').fill('5400');
	await expect(rows(page)).toHaveText(['Aucun résultat Effacer la recherche']);
});

test('remembers the list size and keeps the first visible result on screen', async ({
	page,
	api
}) => {
	await addEnvironments(
		api,
		Array.from({ length: 17 }, (_, index) => ({ ...workshop, name: 'Studio ' + index }))
	);
	await page.goto(LIST);
	const size = page.getByRole('combobox', { name: 'Lignes par page' });
	await expect(size).toHaveText('15 par page');
	await page.getByRole('button', { name: 'Page suivante' }).click();
	await size.click();
	await expect(page.getByRole('option')).toHaveText([
		'5 par page',
		'10 par page',
		'15 par page',
		'20 par page'
	]);
	await page.getByRole('option', { name: '5 par page', exact: true }).click();
	await expect(page.getByText('16–17 sur 17 environnements')).toBeVisible();
	await page.reload();
	await expect(size).toHaveText('5 par page');
	await expect(rows(page)).toHaveCount(5);
	await page.getByRole('searchbox').fill('Studio 16');
	await expect(rows(page)).toHaveCount(1);
	await expect(page.getByText('1 environnement', { exact: true })).toBeVisible();
	await expect(size).toBeHidden();
	await expect(page.getByRole('button', { name: 'Page suivante' })).toBeHidden();
});

test('adds an environment, edits it on its page and deletes it from the list', async ({
	page,
	api
}) => {
	const saved = savedEnvironments(page);

	await page.goto(LIST);
	await expect(rows(page)).toContainText(["Aucun environnement pour l'instant"]);

	await page.getByRole('button', { name: 'Nouvel environnement' }).click();

	const dialog = page.getByRole('dialog');
	const create = dialog.getByRole('button', { name: 'Créer' });

	await expect(create).toBeDisabled();

	await dialog.locator('#environment-name').fill('Local Lodge');
	await dialog.locator('#environment-electricity').fill('0.2016');
	await dialog.locator('#environment-usage').fill('35');
	await dialog.locator('#environment-labour-rate').fill('20');
	await expect(create).toBeEnabled();
	await dialog.locator('#environment-usage').clear();
	await expect(create).toBeDisabled();
	await dialog.locator('#environment-usage').fill('35');
	await dialog.locator('#environment-fixed-costs').fill('450');
	await create.click();

	await expect(page).toHaveURL(/\/machines\/environments\/1$/);
	await expect(page.getByRole('heading', { name: 'Local Lodge' })).toBeVisible();
	await expect(page.getByText("Aucune machine pour l'instant")).toBeVisible();
	expect(saved[0]).toMatchObject({ usage: '0.35', fixed_costs: '5400' });

	await page.locator('#environment-labour-rate').fill('22.5');
	await page.locator('#environment-labour-rate').press('Tab');
	await expect.poll(async () => (await environment(api, 1)).labour_rate).toBe('22.5');

	const fixedCosts = page.locator('#environment-fixed-costs');

	await expect(fixedCosts).toHaveValue('450');
	await page.getByRole('button', { name: 'HT/mois' }).click();
	await page.getByRole('menuitemradio', { name: 'HT/an' }).click();
	await expect(fixedCosts).toHaveValue('5400');

	await page.reload();
	await expect(page.locator('#environment-labour-rate')).toHaveValue('22.5');
	await expect(page.locator('#environment-usage')).toHaveValue('35');
	await page.getByRole('button', { name: 'HT/mois' }).click();
	await page.getByRole('menuitemradio', { name: 'HT/an' }).click();
	await expect(fixedCosts).toHaveValue('5400');

	await page.getByRole('link', { name: 'Environnements' }).click();

	const lodge = rows(page).filter({ hasText: 'Local Lodge' });

	await expect(lodge).toContainText(/450,00\s€\/mois/);
	await lodge.getByRole('button', { name: 'Supprimer' }).click();

	const confirmation = page.getByRole('alertdialog');

	await expect(confirmation).toContainText('La suppression est définitive.');
	await expect(confirmation.getByRole('row')).toHaveCount(0);
	await expect(confirmation.getByRole('button', { name: 'Supprimer' })).toBeEnabled();
	await page.route('**/api/environments', (route) =>
		route.request().method() === 'GET'
			? route.fulfill({ status: 503, json: { code: 'unavailable' } })
			: route.fallback()
	);
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();

	await expect(lodge).toHaveCount(0);
	expect(await environments(api)).toHaveLength(0);
});

test('saves cleared fixed costs as 0 on creation and on the page', async ({ page, api }) => {
	const saved = savedEnvironments(page);

	await page.goto(LIST);
	await page.getByRole('button', { name: 'Nouvel environnement' }).click();

	const dialog = page.getByRole('dialog');

	await dialog.locator('#environment-name').fill('Local Lodge');
	await dialog.locator('#environment-electricity').fill('0.2016');
	await dialog.locator('#environment-labour-rate').fill('20');
	await dialog.locator('#environment-fixed-costs').fill('');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/machines\/environments\/1$/);
	expect(saved[0]).not.toHaveProperty('fixed_costs');
	expect((await environment(api, 1)).fixed_costs).toBeNull();

	const fixedCosts = page.locator('#environment-fixed-costs');

	await fixedCosts.fill('450');
	await fixedCosts.press('Tab');
	await expect.poll(async () => (await environment(api, 1)).fixed_costs).toBe('5400');

	await fixedCosts.fill('');
	await fixedCosts.press('Tab');
	await expect.poll(async () => (await environment(api, 1)).fixed_costs).toBeNull();
	expect(saved.at(-1)).toEqual({ fixed_costs: null });
	await expect(page.getByText("Échec de l'enregistrement")).toHaveCount(0);
});

test('serializes delayed environment saves without losing the newer values', async ({
	page,
	api
}) => {
	await addEnvironments(api, [workshop]);

	const saved = savedEnvironments(page);
	let startFirstPatch!: () => void;
	let finishFirstPatch!: () => void;
	const firstPatchStarted = new Promise<void>((resolve) => (startFirstPatch = resolve));
	const firstPatchFinished = new Promise<void>((resolve) => (finishFirstPatch = resolve));
	let patches = 0;

	await page.goto('/machines/environments/1');
	await page.route('**/api/environments/1', async (route) => {
		if (route.request().method() !== 'PATCH' || patches++ > 0) return route.fallback();

		startFirstPatch();
		await firstPatchFinished;

		return route.fallback();
	});

	const electricity = page.locator('#environment-electricity');
	const labourRate = page.locator('#environment-labour-rate');
	const fixedCosts = page.locator('#environment-fixed-costs');

	await electricity.fill('0.25');
	await electricity.press('Tab');
	await firstPatchStarted;
	await labourRate.fill('25');
	await labourRate.press('Tab');
	await fixedCosts.fill('-1');
	finishFirstPatch();

	await expect.poll(() => saved.length).toBe(2);
	expect(saved).toEqual([{ electricity_price: '0.25' }, { labour_rate: '25' }]);
	await expect.poll(async () => (await environment(api, 1)).labour_rate).toBe('25');
	await page.reload();
	await expect(electricity).toHaveValue('0.25');
	await expect(labourRate).toHaveValue('25');
	await expect(fixedCosts).toHaveValue('0');
});

test('does not restore an environment from an older list response after deletion', async ({
	page,
	api
}) => {
	await addEnvironments(api, [workshop, { ...workshop, name: 'Local Lodge' }]);

	let finishFirstRefresh!: () => void;
	const firstRefreshFinished = new Promise<void>((resolve) => (finishFirstRefresh = resolve));
	let captureRefresh!: (request: Request) => void;
	const firstRefreshCaptured = new Promise<Request>((resolve) => (captureRefresh = resolve));
	let holdNextRefresh = false;

	await page.goto(LIST);
	await expect(rows(page)).toHaveCount(2);
	await page.route('**/api/environments', async (route) => {
		if (route.request().method() !== 'GET' || !holdNextRefresh) return route.fallback();

		holdNextRefresh = false;

		const response = await route.fetch();
		const body = (await response.json()) as { records: unknown[]; total: number };

		expect(body.records).toContainEqual(expect.objectContaining({ name: 'Local Lodge' }));
		captureRefresh(route.request());
		await firstRefreshFinished;
		return route.fulfill({ response, json: body });
	});

	const atelier = rows(page).filter({ hasText: 'Atelier maison' });
	const lodge = rows(page).filter({ hasText: 'Local Lodge' });

	const confirm = page.getByRole('alertdialog').getByRole('button', { name: 'Supprimer' });

	await atelier.getByRole('button', { name: 'Supprimer' }).click();
	// The confirmation reads the environments to offer a replacement; only the list read after the deletion is held.
	await expect(confirm).toBeEnabled();
	holdNextRefresh = true;
	await confirm.click();
	await expect.poll(async () => (await environments(api)).length).toBe(1);
	await expect(atelier).toHaveCount(0);

	const heldRefresh = await firstRefreshCaptured;

	await page.getByRole('alertdialog').getByRole('button', { name: 'Annuler' }).click();
	await lodge.getByRole('button', { name: 'Supprimer' }).click();
	await confirm.click();
	await expect.poll(async () => (await environments(api)).length).toBe(0);
	await expect(lodge).toHaveCount(0);
	finishFirstRefresh();

	const staleResponse = await heldRefresh.response();

	expect(
		((await staleResponse?.json()) as { records: unknown[] } | undefined)?.records
	).toContainEqual(expect.objectContaining({ name: 'Local Lodge' }));
	await staleResponse?.finished();
	// Two frames let the app apply the stale list it has just read, and render it.
	await page.evaluate(
		() => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))
	);
	await expect(atelier).toHaveCount(0);
	await expect(lodge).toHaveCount(0);
});

test('duplicates an environment through the dialog, then opens the copy', async ({ page, api }) => {
	await addEnvironments(api, [workshop]);

	await page.goto(LIST);
	await rows(page).first().getByRole('button', { name: 'Dupliquer' }).click();

	const dialog = page.getByRole('dialog');

	await expect(dialog.locator('#environment-name')).toHaveValue('Atelier maison (copie)');
	await expect(dialog.locator('#environment-usage')).toHaveValue('50');
	await dialog.getByRole('button', { name: 'Créer' }).click();

	await expect(page).toHaveURL(/\/machines\/environments\/2$/);
	await expect(page.getByRole('heading', { name: 'Atelier maison (copie)' })).toBeVisible();
	expect(await environment(api, 2)).toMatchObject({ ...workshop, name: 'Atelier maison (copie)' });
});

test('says why a request failed from its error code', async ({ page, api }) => {
	await addEnvironments(api, [workshop, { ...workshop, name: 'Local Lodge' }]);

	await page.goto(LIST);
	await rows(page).first().getByRole('button', { name: 'Dupliquer' }).click();
	await page.getByRole('dialog').locator('#environment-name').fill('Local Lodge');
	await page.getByRole('dialog').getByRole('button', { name: 'Créer' }).click();

	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	await expect(page.getByRole('dialog')).toBeVisible();
	expect(await environments(api)).toHaveLength(2);

	await page.goto('/machines/environments/1');
	await page.locator('#environment-name').fill('Local Lodge');
	await page.locator('#environment-name').press('Tab');

	await expect(page.getByText('Ce nom est déjà utilisé ; choisissez-en un autre.')).toBeVisible();
	await expect(page.getByRole('heading', { name: 'Atelier maison' })).toBeVisible();

	await page.goto('/machines/environments/9');
	await expect(page.getByText("Cet élément n'existe plus.")).toBeVisible();
});
