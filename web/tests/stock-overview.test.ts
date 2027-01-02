import { created } from './seed.js';
import { test, expect } from './services.js';
import { capture, choose, filament, workshop, recipe } from './stock.js';

for (const viewport of [
	{ width: 1440, height: 900 },
	{ width: 390, height: 844 }
]) {
	test.describe('Stock overview at ' + viewport.width, () => {
		test.use({ viewport, hasTouch: viewport.width === 390 });
		test('orders the smallest whole pack only on confirmation and returns to the idle colour page', async ({
			page,
			api
		}, info) => {
			test.setTimeout(75000);
			const { id: environment_id } = await workshop(api, 'Atelier principal');
			const { id: supplier_id } = created(
				await api.POST('/api/suppliers', { body: { name: 'Rivages' } })
			);
			const { id } = await filament(api, 'Sylve', 'Transparent', '#e5e9ec');
			const path = { filament_id: id };
			created(
				await api.POST('/api/filaments/{filament_id}/offers', {
					params: { path },
					body: { supplier_id, lot_price: '14.39' }
				})
			);
			const query = { environment_id };
			const detail = async () =>
				created(
					await api.GET('/api/stock/{kind}/{id}', {
						params: { path: { kind: 'filament', id }, query }
					})
				);
			const line = (id: number, quantity: string) =>
				({
					reference: { kind: 'filament', id, filament_id: null },
					quantity,
					unit: 'gram'
				}) as const;
			const lines = [line(id, '3690')];
			for (const [name, shade, amount] of [
				['Blanc', '#faf6ee', '1200'],
				['Corail', '#df7956', '970'],
				['Miel', '#e09837', '890'],
				['Sauge', '#a7b280', '640'],
				['Brique', '#965c3f', '310'],
				['Anthracite', '#131b1c', '2180'],
				['Marine', '#30456a', '1780']
			]) {
				const colour = await filament(api, 'Sylve', name, shade);
				lines.push(line(colour.id, amount));
			}
			created(
				await api.POST('/api/stock/movements', {
					params: { query },
					body: { operation: 'count', lines }
				})
			);
			created(
				await api.POST('/api/stock/movements', {
					params: { query },
					body: { operation: 'withdraw', lines: [line(id, '3690')] }
				})
			);
			await page.goto('/components/filaments/' + id);
			const pack = page.getByRole('spinbutton', { name: 'Bobines par lot' });
			await expect(pack).toHaveValue('1');
			await pack.fill('5');
			await pack.press('Tab');
			await expect
				.poll(
					async () =>
						created(await api.GET('/api/filaments/{filament_id}/offers', { params: { path } }))[0]
				)
				.toMatchObject({ spools_per_pack: 5, lot_price: '14.39', quantity_per_lot: '1000' });
			await page.reload();
			await expect(pack).toHaveValue('5');
			await expect(page.locator('#offer-0-price')).toHaveValue('14.39');
			await capture(page, info, 'offer-pack');
			await page.goto('/stock');
			const panel = page.getByRole('region', { name: 'À racheter' });
			const idle = page.getByRole('region', { name: 'Filaments sans sortie' });
			const history = page.getByRole('region', { name: 'Mouvements', exact: true });
			const row = panel.getByRole('row').filter({ hasText: 'Transparent' });
			await expect(page.getByRole('tab', { name: 'Vue d’ensemble' })).toHaveAttribute(
				'aria-selected',
				'true'
			);
			await expect(idle.getByRole('combobox')).toHaveText('30 jours');
			await expect(row).toContainText('1 lot de 5');
			await expect(history.getByText('Sortie', { exact: true })).toBeVisible();
			const size = await panel.boundingBox();
			expect((await idle.boundingBox())?.height).toBe(size?.height);
			await capture(page, info, 'overview');
			await row.getByRole('button', { name: '5 bobines' }).press('Enter');
			const popover = page.getByRole('dialog', { name: /Détail de l’achat/ });
			await expect(popover.getByRole('definition')).toHaveText([
				/3\s?690\s*g/,
				/0\s*g/,
				/3\s?690\s*g/,
				'Lot de 5 × 1 kg',
				/5\s?000\s*g/,
				/5\s?000\s*g/
			]);
			await capture(page, info, 'purchase');
			await page.keyboard.press('Escape');
			const receive = row.getByRole('button', { name: /Réceptionner/ });
			await receive.click();
			const dialog = page.getByRole('dialog');
			const confirm = dialog.getByRole('button', { name: 'Valider' });
			const amount = dialog.getByRole('spinbutton', { name: /Reçu/ });
			await expect(amount).toHaveValue('5000');
			await expect(confirm).toBeEnabled();
			await choose(page, 'Motif', 'Inventaire');
			await expect(dialog.getByRole('spinbutton', { name: /Compté/ })).toHaveValue('');
			await expect(confirm).toBeDisabled();
			await dialog.getByRole('button', { name: 'Annuler' }).click();
			expect((await detail()).item.available).toBe('0');
			await receive.click();
			await dialog.getByRole('checkbox', { name: 'Saisir les coûts par ligne' }).check();
			await dialog.getByRole('textbox', { name: 'Coût du lot' }).fill('52,50');
			await dialog.getByRole('textbox', { name: 'Fournisseur ou référence' }).fill('Lot Céleste');
			await expect(confirm).toBeEnabled();
			await capture(page, info, 'suggested-receipt');
			await confirm.click();
			await expect(row).toHaveCount(0);
			expect((await detail()).item.available).toBe('5000');
			await expect(history.getByText('Lot Céleste')).toBeVisible();
			await history.getByRole('searchbox').fill('céleste');
			await expect(history.getByRole('row')).toHaveCount(2);
			await history.getByRole('button', { name: 'Filtres' }).click();
			await choose(page, 'Mouvement', 'Sortie');
			await page.keyboard.press('Escape');
			await expect(history.getByText('Lot Céleste')).toHaveCount(0);
			await history.getByRole('searchbox').clear();
			await expect(history.getByText('Sortie', { exact: true })).toBeVisible();
			await choose(page, 'Période', '7 jours');
			await idle.getByRole('button', { name: 'Page suivante' }).click();
			await expect(idle.getByRole('link')).toHaveCount(2);
			expect((await idle.boundingBox())?.height).toBe(size?.height);
			await capture(page, info, 'idle');
			await idle.getByRole('link', { name: /Sauge/ }).press('Enter');
			await expect(page.getByRole('slider')).toHaveValue('6');
			await page.goBack();
			await expect(idle.getByRole('combobox')).toHaveText('7 jours');
			await expect(idle.getByRole('link')).toHaveCount(2);
			await expect(history.getByText('Sortie', { exact: true })).toBeVisible();
			await expect(history.getByText('Lot Céleste')).toHaveCount(0);
		});
	});
}

test('opens all four shortcuts for the selected workshop and counts only missing references', async ({
	page,
	api
}, info) => {
	const { id: environment_id } = await workshop(api, 'Atelier principal');
	await workshop(api, 'Annexe');
	const { variants } = await recipe(api, environment_id);
	const { id } = await filament(api, 'Sylve', 'Blanc', '#faf6ee');
	created(
		await api.POST('/api/materials', { body: { name: 'Sachet', kind: 'packaging', unit: 'piece' } })
	);
	const { id: box } = created(
		await api.POST('/api/materials', { body: { name: 'Étui', kind: 'packaging', unit: 'piece' } })
	);
	const query = { environment_id };
	for (const [kind, key, unit, quantity] of [
		['filament', id, 'gram', '1000'],
		['material', box, 'piece', '0'],
		['product_variant', variants[0].id, 'piece', '2']
	] as const) {
		created(
			await api.POST('/api/stock/{kind}/{id}/counts', {
				params: { path: { kind, id: key }, query },
				body: { unit, quantity }
			})
		);
	}
	created(
		await api.POST('/api/stock/defects', {
			params: { query },
			body: { variant_id: variants[0].id, description: 'Rayure', severity: 'minor' }
		})
	);
	await page.goto('/stock');
	const open = page.getByRole('button', { name: 'Saisir un mouvement', exact: true });
	await expect(open).toHaveCount(0);
	await choose(page, 'Environnement', 'Atelier principal');
	await open.click();
	await expect(page.getByRole('dialog').getByRole('combobox', { name: 'Motif' })).toHaveText(
		'Inventaire'
	);
	await page.getByRole('button', { name: 'Annuler' }).click();
	for (const [link, text] of [
		['Filaments à racheter', 'Blanc'],
		['Composants à racheter', 'Étui'],
		['Produits avec défaut', 'Rayure']
	]) {
		await page.getByRole('link', { name: link + ' · 1' }).click();
		await expect(page.getByRole('tab', { selected: true })).toHaveCount(0);
		if (text === 'Rayure')
			await expect(page.getByRole('textbox', { name: 'Défaut', exact: true }).first()).toHaveValue(
				'Rayure'
			);
		else await expect(page.getByRole('row').filter({ hasText: text })).toHaveCount(1);
		await page.getByRole('button', { name: 'Fermer', exact: true }).click();
		await expect(open).toBeVisible();
	}
	await page.getByRole('link', { name: /Références à compter/ }).click();
	const row = page.getByRole('row').filter({ hasText: 'Lilas' }).filter({ hasText: 'Filaments' });
	await expect(row).toBeVisible();
	await capture(page, info, 'uncounted');
	await row.getByRole('button', { name: /Compter/ }).click();
	const dialog = page.getByRole('dialog');
	const amount = dialog.getByRole('spinbutton', { name: /Compté/ });
	await expect(amount).toBeFocused();
	await amount.fill('0');
	await dialog.getByRole('button', { name: 'Ajouter une référence' }).click();
	await dialog.getByRole('combobox', { name: 'Référence', exact: true }).first().click();
	await expect(page.getByRole('option', { name: /Étui/ })).toHaveCount(0);
	await page.getByRole('option', { name: /Sachet/ }).click();
	await amount.first().fill('3');
	await dialog.getByRole('button', { name: 'Valider' }).click();
	await expect(row).toHaveCount(0);
	await expect(page.getByRole('row').filter({ hasText: 'Sachet' })).toHaveCount(0);
	await page.getByRole('button', { name: 'Fermer', exact: true }).click();
	await expect(page.getByRole('link', { name: 'Filaments à racheter · 2' })).toBeVisible();
	await choose(page, 'Environnement', 'Annexe');
	await expect(page.getByRole('link', { name: 'Filaments à racheter · 0' })).toBeVisible();
	await expect(page.getByRole('link', { name: 'Produits avec défaut · 0' })).toBeVisible();
});

test('waits for the pending count before loading workshop history on return', async ({
	page,
	api
}) => {
	const { id: environment_id } = await workshop(api, 'Atelier principal');
	const { id } = await filament(api, 'Sylve', 'Sauge', '#899987');
	created(
		await api.POST('/api/stock/{kind}/{id}/counts', {
			params: { path: { kind: 'filament', id }, query: { environment_id } },
			body: { unit: 'gram', quantity: '600' }
		})
	);
	await page.goto('/stock');
	await page
		.getByRole('region', { name: 'Filaments sans sortie' })
		.getByRole('link', { name: /Sauge/ })
		.click();
	const gate = Promise.withResolvers<void>();
	await page.route('**/stock/filament/*/counts?*', async (route) => {
		await gate.promise;
		await route.continue();
	});
	const input = page.getByRole('spinbutton', { name: 'En stock' });
	await input.fill('721');
	const request = page.waitForRequest((r) => r.method() === 'POST' && r.url().includes('/counts?'));
	await input.press('Tab');
	await request;
	try {
		await page.goBack();
		await expect(page.getByRole('region', { name: 'Mouvements', exact: true })).toBeVisible();
	} finally {
		gate.resolve();
	}
	await expect(
		page
			.getByRole('region', { name: 'Mouvements', exact: true })
			.getByRole('row')
			.filter({ hasText: '721' })
	).toHaveCount(1);
});
