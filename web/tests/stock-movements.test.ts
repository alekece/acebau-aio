import type { Locator, Page } from '@playwright/test';

import { created } from './seed.js';
import { expect, test } from './services.js';
import { capture, choose, filament, workshop } from './stock.js';

function draft(page: Page) {
	const dialog = page.getByRole('dialog');
	const confirm = dialog.getByRole('button', { name: 'Valider' });
	const input = (name: string) => dialog.getByRole('spinbutton', { name });
	async function open(row: Locator, reason: string) {
		await row.getByRole('button', { name: /^(Compter|Saisir un mouvement)$/ }).press('Enter');
		await expect(input('Compté')).toBeFocused();
		if (reason !== 'Inventaire') await choose(page, 'Motif', reason);
	}
	async function save() {
		await confirm.click();
		await expect(dialog).toHaveCount(0);
	}

	return { dialog, confirm, input, open, save };
}

test('changing workshops discards the previous opening count and preview', async ({
	page,
	api
}) => {
	const from = await workshop(api, 'Atelier principal');
	const to = await workshop(api, 'Annexe');
	await workshop(api, 'Boutique');
	const colour = await filament(api, 'Solène', 'Lilas', '#afa7cc');
	for (const [environment_id, quantity] of [
		[from.id, '1300'],
		[to.id, '150']
	] as const) {
		created(
			await api.POST('/api/stock/{kind}/{id}/counts', {
				params: { path: { kind: 'filament', id: colour.id }, query: { environment_id } },
				body: { quantity, unit: 'gram' }
			})
		);
	}
	await page.goto('/stock?tab=filaments');
	await choose(page, 'Environnement', 'Atelier principal');
	await page.getByRole('button', { name: 'Transférer le stock' }).click();
	const { dialog, input, confirm } = draft(page);
	await input('À transférer').fill('200');
	await expect(confirm).toBeDisabled();
	await choose(page, 'Destination', 'Boutique');
	await input('Stock initial · Boutique').fill('35');
	await expect(dialog).toContainText(/235\s*g/);
	await choose(page, 'Destination', 'Annexe');
	await expect(input('Stock initial')).toHaveCount(0);
	await expect(dialog).toContainText(/350\s*g/);
	await choose(page, 'Départ', 'Annexe');
	await expect(confirm).toBeDisabled();
	await dialog.getByRole('combobox', { name: 'Destination' }).click();
	await expect(page.getByRole('option', { name: 'Annexe' })).toHaveCount(0);
	await page.getByRole('option', { name: 'Boutique' }).click();
	await expect(input('Stock initial · Boutique')).toHaveValue('');
	await input('Stock initial · Boutique').fill('10');
	await expect(dialog.getByRole('alert')).toContainText('disponible est insuffisante');
	await expect(confirm).toBeDisabled();
	await input('À transférer').fill('100');
	await expect(dialog).toContainText(/110\s*g/);
	await dialog.getByRole('button', { name: 'Annuler' }).click();
	await expect(dialog).toHaveCount(0);
	await expect(page.getByRole('combobox', { name: 'Environnement' })).toHaveText(
		'Atelier principal'
	);
	await expect(page.getByRole('row').filter({ hasText: 'Lilas' })).toContainText(/1\s?300\s*g/);
});

for (const viewport of [
	{ width: 1440, height: 900 },
	{ width: 390, height: 844 }
]) {
	test.describe('Stock movements at ' + viewport.width, () => {
		test.use({ viewport, hasTouch: viewport.width === 390 });

		test('previews physical and available balances and transfers to an uncounted workshop', async ({
			page,
			api
		}, info) => {
			test.setTimeout(75_000);
			const main = await workshop(api, 'Atelier principal');
			const annex = await workshop(api, 'Annexe');
			const colour = await filament(api, 'Solène', 'Lilas', '#afa7cc');
			await filament(api, 'Solène', 'Sauge', '#789075');
			const detail = async (environment_id: number) =>
				created(
					await api.GET('/api/stock/{kind}/{id}', {
						params: { path: { kind: 'filament', id: colour.id }, query: { environment_id } }
					})
				);
			await page.goto('/stock?tab=filaments');
			await choose(page, 'Environnement', 'Atelier principal');
			await page.getByRole('searchbox').fill('Solène');
			await page.getByRole('button', { name: /Afficher les couleurs/ }).click();
			const reference = page.getByRole('link', { name: 'Lilas', exact: true });
			const row = page.getByRole('row').filter({ has: reference });
			const { dialog, confirm, input, open, save } = draft(page);
			await open(row, 'Inventaire');
			await input('Compté').fill('500');
			await expect(confirm).toBeEnabled();
			await capture(page, info, 'count');
			expect((await detail(main.id)).history.total).toBe(0);
			await save();
			await expect(row).toContainText(/500\s*g/);

			await open(row, 'Réception');
			await dialog.getByRole('textbox', { name: 'Fournisseur ou référence' }).fill('Lot Céleste');
			await dialog.getByRole('button', { name: 'g', exact: true }).click();
			await page.getByRole('menuitemradio', { name: 'kg', exact: true }).click();
			await input('Reçu').fill('1');
			await dialog.getByRole('checkbox', { name: 'Saisir les coûts par ligne' }).check();
			await dialog.getByRole('textbox', { name: 'Coût du lot' }).fill('13,50');
			await expect(dialog).toContainText(/1\s?500\s*g/);
			await capture(page, info, 'receipt');
			await save();
			expect((await detail(main.id)).history.records[0]).toMatchObject({
				operation: 'receipt',
				note: 'Lot Céleste',
				balance: '1500',
				change: '1000'
			});
			for (const [reason, label, value, after] of [
				['Réservation', 'À réserver', '300', /1\s?200\s*g/],
				['Libération', 'À libérer', '100', /1\s?300\s*g/],
				['Sortie', 'À sortir', '100', /1\s?400\s*g/]
			] as const) {
				await open(row, reason);
				await input(label).fill(value);
				await expect(dialog).toContainText(after);
				await save();
				await expect(row).toContainText(after);
			}

			await row.getByRole('button', { name: 'Transférer le stock' }).click();
			await expect(input('À transférer')).toBeFocused();
			await expect(dialog.getByRole('combobox', { name: 'Départ' })).toHaveText(
				'Atelier principal'
			);
			await input('À transférer').fill('400');
			await expect(confirm).toBeDisabled();
			await input('Stock initial · Annexe').fill('50');
			await expect(dialog).toContainText(/1\s?000\s*g\s*→\s*450\s*g/);
			await capture(page, info, 'transfer');
			await save();
			await expect(row).toContainText(/800\s*g/);
			const source = await detail(main.id);
			expect(source.item).toMatchObject({ physical: '1000', reserved: '200', available: '800' });
			expect(source.history.total).toBe(6);
			const arrival = await detail(annex.id);
			expect(arrival.history.records).toMatchObject([
				{
					operation: 'transfer',
					other_environment_name: 'Atelier principal',
					change: '400',
					balance: '450'
				},
				{ operation: 'count', balance: '50' }
			]);
			await row.getByRole('button', { name: 'Mettre à zéro' }).click();
			await expect(dialog.getByRole('alert')).toContainText('réservée');
			await expect(dialog.getByRole('button', { name: 'Mettre à zéro' })).toHaveCount(0);
			await capture(page, info, 'zero-blocked');
			await dialog.getByRole('button', { name: 'Fermer' }).first().click();
			expect(await detail(main.id)).toEqual(source);
			await expect(page.getByRole('searchbox')).toHaveValue('Solène');
			await reference.click();
			await expect(page.getByText('Transfert → Annexe')).toBeVisible();
			await expect(page.getByRole('row').filter({ hasText: 'Lot Céleste' })).toContainText(
				/13,50\s*€/
			);
			await expect(page.getByText(/Réservation · 300\s*g/)).toBeVisible();
			await capture(page, info, 'history');
		});

		test('prevents partial receipts and refuses a stale reset before confirming a new one', async ({
			page,
			api
		}, info) => {
			test.setTimeout(60_000);
			const main = await workshop(api, 'Atelier principal');
			const colour = await filament(api, 'Solène', 'Lilas', '#afa7cc');
			const box = created(
				await api.POST('/api/materials', {
					body: { name: 'Carton Albane', kind: 'packaging', unit: 'piece' }
				})
			);
			const params = {
				path: { kind: 'filament', id: colour.id },
				query: { environment_id: main.id }
			} as const;
			const detail = async () => created(await api.GET('/api/stock/{kind}/{id}', { params }));
			await page.goto('/stock?tab=filaments');
			const row = page.getByRole('row').filter({ hasText: 'Lilas' });
			const { dialog, confirm, input, open, save } = draft(page);
			await expect(page.getByRole('button', { name: 'Transférer le stock' })).toHaveCount(0);
			await open(row, 'Réception');
			await input('Stock initial').fill('0');
			await input('Reçu').fill('600');
			await expect(confirm).toBeEnabled();
			await dialog.getByRole('button', { name: 'Ajouter une référence' }).click();
			await dialog.getByRole('combobox', { name: 'Référence', exact: true }).first().click();
			await expect(page.getByRole('option', { name: /Lilas/ })).toHaveCount(0);
			await page.getByPlaceholder('Rechercher…').last().fill('Albane');
			await page.getByRole('option', { name: /Carton Albane/ }).click();
			await input('Stock initial').first().fill('3');
			await input('Reçu · Carton').fill('1.5');
			await expect(dialog.getByRole('alert')).toBeVisible();
			await expect(confirm).toBeDisabled();
			expect((await detail()).history.total).toBe(0);
			await input('Reçu · Carton').fill('5');
			await expect(confirm).toBeEnabled();
			if (viewport.width === 1440) await dialog.getByRole('button', { name: 'Après' }).click();
			await expect(
				dialog.getByRole('row').filter({ hasText: 'Carton Albane' }).getByRole('cell').nth(3)
			).toContainText('8');
			await capture(page, info, 'batch');
			await save();
			const carton = created(
				await api.GET('/api/stock/{kind}/{id}', {
					params: { path: { kind: 'material', id: box.id }, query: params.query }
				})
			);
			expect(carton.item.physical).toBe('8');
			const reset = row.getByRole('button', { name: 'Mettre à zéro' });
			await reset.click();
			await expect(dialog).toContainText(/600\s*g\s*→\s*0\s*g/);
			await capture(page, info, 'zero');
			created(
				await api.POST('/api/stock/{kind}/{id}/counts', {
					params,
					body: { quantity: '610', unit: 'gram' }
				})
			);
			await dialog.getByRole('button', { name: 'Mettre à zéro' }).click();
			await expect(dialog.getByRole('alert')).toContainText('Le stock a changé');
			expect((await detail()).item.physical).toBe('610');
			await dialog.getByRole('button', { name: 'Fermer' }).first().click();
			await expect(row).toContainText(/610\s*g/);
			await reset.click();
			await dialog.getByRole('button', { name: 'Mettre à zéro' }).click();
			await expect(reset).toHaveCount(0);
			expect(await detail()).toMatchObject({
				item: { physical: '0', available: '0' },
				history: { total: 4 }
			});
		});
	});
}
