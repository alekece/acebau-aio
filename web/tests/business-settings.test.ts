import { attachFiling, created, type Client } from './seed.js';
import { expect, test } from './services.js';

async function addActivity(api: Client, activity: string) {
	created(
		await api.POST('/api/receipts', {
			body: {
				collection_date: '2025-03-19',
				customer: 'Lodge',
				origin: 'Boutique',
				activity,
				nature: 'Commande',
				payment_method: 'Carte',
				net: '100',
				vat: '20',
				gross: '120'
			}
		})
	);
}

test('recovers from loading and saving business settings failures', async ({ api, page }) => {
	const refuseNextRequest = () =>
		page.route(
			'**/api/settings/business',
			(route) => route.fulfill({ status: 503, json: { code: 'unavailable' } }),
			{ times: 1 }
		);
	const reopenBusiness = async () => {
		await page.getByRole('tab', { name: 'Produits' }).click();
		await page.getByRole('tab', { name: 'Entreprise' }).click();
	};
	const unavailable = "L'API ne peut pas répondre";
	await refuseNextRequest();
	await page.goto('/settings?tab=business');
	await expect(page.getByRole('alert')).toContainText(unavailable);
	await reopenBusiness();
	await expect(page.getByText('Aucune activité enregistrée.')).toBeVisible();
	const creation = page.getByLabel('Date de création', { exact: true });
	await creation.fill('2024-01-03');
	await creation.press('Tab');
	await expect
		.poll(async () => created(await api.GET('/api/settings/business')).business_start)
		.toBe('2024-01-03');
	await creation.fill('10000-01-03');
	await creation.press('Tab');
	await expect(page.getByRole('alert')).toContainText('Une valeur est manquante ou invalide');
	await expect(creation).toHaveValue('2024-01-03');

	const vatStart = page.getByLabel('Début d’assujettissement à la TVA', { exact: true });
	await vatStart.fill('2025-03-15');
	await vatStart.press('Tab');
	await expect
		.poll(async () => created(await api.GET('/api/settings/business')).vat_liability)
		.toEqual({ from: '2025-03-15' });
	await vatStart.fill('10000-03-15');
	await vatStart.press('Tab');
	await expect(page.getByRole('alert')).toContainText('Une valeur est manquante ou invalide');
	await expect(vatStart).toHaveValue('2025-03-15');

	await addActivity(api, 'Formation');
	await reopenBusiness();
	const category = page.getByRole('combobox', { name: 'Formation' });
	const choose = async (label: string) => {
		await category.click();
		await page
			.locator('[role="listbox"][data-state="open"]')
			.getByRole('option', { name: label, exact: true })
			.click();
	};
	const readCategory = async () =>
		created(await api.GET('/api/settings/business')).activities[0]?.category;
	await choose('Prestations de services non commerciales (BNC)');
	await expect.poll(readCategory).toBe('bnc_services');
	await choose('Non attribuée');
	await expect.poll(readCategory).toBeNull();
	await expect(category).toHaveText('Non attribuée');
	await refuseNextRequest();
	await choose('Prestations de services non commerciales (BNC)');
	await expect(page.getByRole('alert')).toContainText(unavailable);
	await expect(category).toHaveText('Non attribuée');
	expect(await readCategory()).toBeNull();
});

test('adds an activity and distinguishes deleting it from removing its category', async ({
	page,
	api
}) => {
	await page.goto('/settings?tab=business');
	const create = page.getByRole('button', { name: 'Ajouter une activité' });
	const name = page.getByRole('textbox', { name: 'Activité', exact: true });
	const save = page.getByRole('button', { name: 'Valider la ligne' });
	const category = page.getByRole('combobox', { name: 'Catégorie fiscale' });
	const status = page.getByRole('combobox', { name: 'Conseil' });
	const remove = page.getByRole('button', { name: 'Supprimer Conseil ?' });
	const confirmation = page.getByRole('alertdialog');
	const read = async () => created(await api.GET('/api/settings/business'));
	await create.click();
	await expect(name).toBeFocused();
	await name.fill('Conseil');
	await expect(save).toBeDisabled();
	await category.click();
	await page.getByRole('option', { name: 'Prestations de services (BIC)', exact: true }).click();
	await save.click();
	await expect(status).toHaveText('Prestations de services (BIC)');
	expect((await read()).activities).toEqual([{ activity: 'Conseil', category: 'bic_services' }]);

	await create.click();
	await name.fill(' conseil ');
	await expect(page.getByRole('alert')).toHaveText('Cette activité existe déjà.');
	await expect(save).toBeDisabled();
	await name.press('Escape');
	await remove.click();
	await confirmation.getByRole('button', { name: 'Supprimer' }).click();
	await expect(status).toHaveCount(0);
	expect((await read()).activities).toEqual([]);

	await addActivity(api, 'Conseil');
	created(
		await api.PATCH('/api/settings/business', {
			body: { activities: [{ activity: 'Conseil', category: 'bic_services' }] }
		})
	);
	await page.reload();
	await expect(
		page
			.getByRole('row', { name: /Conseil/ })
			.getByRole('cell')
			.nth(2)
	).toHaveText('1');
	await remove.click();
	await expect(confirmation).toContainText('Seule sa catégorie fiscale sera retirée.');
	await confirmation.getByRole('button', { name: 'Annuler' }).click();
	await expect(status).toHaveText('Prestations de services (BIC)');
	await remove.click();
	const unlink = confirmation.getByRole('button', { name: 'Retirer la catégorie' });
	await page.route(
		'**/api/settings/business',
		(route) => route.fulfill({ status: 503, json: { code: 'unavailable' } }),
		{ times: 1 }
	);
	await unlink.click();
	await expect(confirmation.getByRole('alert')).toContainText("L'API ne peut pas répondre");
	await unlink.click();
	await expect(status).toHaveText('Non attribuée');
	await expect(remove).toBeDisabled();
	expect((await read()).activities).toEqual([{ activity: 'Conseil', category: null }]);
	expect(created(await api.GET('/api/receipts')).page.total).toBe(1);
});

for (const viewport of [
	{ width: 1440, height: 900 },
	{ width: 390, height: 844 }
]) {
	test.describe(`business settings at ${viewport.width} × ${viewport.height}`, () => {
		test.use({ viewport, locale: 'fr-FR' });

		test('saves business dates and fiscal categories without changing pricing or a filing', async ({
			api,
			page
		}, testInfo) => {
			const capture = async (name: string) => {
				if (testInfo.project.use.screenshot === 'on') {
					await page.screenshot({
						path: testInfo.outputPath(`${name}.png`),
						animations: 'disabled'
					});
				}
			};

			const pricing = created(await api.PATCH('/api/settings', { body: { vat_rate: '0.17' } }));
			for (const activity of ['Conception', 'Impression', 'Formation']) {
				await addActivity(api, activity);
			}
			created(
				await api.PATCH('/api/settings/business', {
					body: { business_start: '2024-01-03', vat_liability: { from: '2025-03-15' } }
				})
			);
			const { declarations: returns } = created(
				await api.POST('/api/declarations', { body: { period: '2025-03-01' } })
			);
			const urssaf = returns.find((row) => row.authority === 'urssaf')!;
			const params = { path: { id: urssaf.id } };
			await attachFiling(api, params.path.id);
			created(
				await api.POST('/api/declarations/{id}/filing', {
					params,
					body: {
						filing_date: '2025-04-15',
						amount: '45',
						figures: [{ field: 'Services', amount: '300' }]
					}
				})
			);
			const filed = created(await api.GET('/api/declarations/{id}', { params }));
			expect(filed.sources_changed).toBe(false);
			expect(filed.filed).toEqual(filed.current);
			expect(filed.filed?.urssaf).toMatchObject([{ category: null, net: '300' }]);
			created(
				await api.PATCH('/api/settings/business', {
					body: { business_start: null, vat_liability: null }
				})
			);
			const readSettings = async () => created(await api.GET('/api/settings/business'));

			const businessTab = page.getByRole('tab', { name: 'Entreprise' });
			const creation = page.getByLabel('Date de création', { exact: true });
			const vatStart = page.getByLabel('Début d’assujettissement à la TVA', { exact: true });
			const exempt = page.getByRole('checkbox', { name: 'Non-assujettissement à la TVA confirmé' });
			const category = (activity: string) => page.getByRole('combobox', { name: activity });
			const bicServices = 'Prestations de services (BIC)';

			await page.goto('/settings');
			const referentials = page.getByRole('tab', { name: 'Référentiels', selected: true });
			await expect(referentials).toBeVisible();
			await referentials.press('End');
			await expect(businessTab).toBeFocused();
			await expect(businessTab).toHaveAttribute('aria-selected', 'true');
			await expect(businessTab).toBeInViewport();
			await expect(creation).toHaveAccessibleDescription('Date inconnue');
			await expect(vatStart).toHaveAccessibleDescription(
				'Laissez cette date vide si l’entreprise n’est pas assujettie à la TVA.'
			);
			await expect(vatStart).toHaveValue('');
			await expect(exempt).toHaveCount(0);
			await capture('unknown-dates');

			await creation.fill('2024-01-03');
			await creation.press('Tab');
			const trade = page.getByLabel('Nom commercial');
			await trade.fill('Atelier Lumen');
			await trade.press('Tab');
			await expect.poll(async () => (await readSettings()).trade_name).toBe('Atelier Lumen');
			await vatStart.fill('2025-03-15');
			await vatStart.press('Tab');
			await expect
				.poll(async () => (await readSettings()).vat_liability)
				.toEqual({ from: '2025-03-15' });
			await vatStart.fill('');
			await vatStart.press('Tab');
			await expect.poll(async () => (await readSettings()).vat_liability).toBe('exempt');
			await page.reload();
			await expect(creation).toHaveValue('2024-01-03');
			await expect(businessTab).toBeInViewport({ ratio: 1 });
			await expect(trade).toHaveValue('Atelier Lumen');
			await expect(vatStart).toHaveValue('');
			await expect(exempt).toHaveCount(0);
			await capture('confirmed-exemption');

			await expect(vatStart).toBeEnabled();
			await vatStart.fill('2025-03-15');
			await vatStart.press('Tab');
			const chooseCategory = async (activity: string, label = bicServices) => {
				await category(activity).click();
				await page
					.locator('[role="listbox"][data-state="open"]')
					.getByRole('option', { name: label, exact: true })
					.click();
			};
			await chooseCategory('Conception');
			await chooseCategory('Impression');
			await chooseCategory('Impression');
			await category('Conception').press('Enter');
			await category('Conception').press('Escape');
			await expect(category('Conception')).toHaveText(bicServices);
			const saved = {
				trade_name: 'Atelier Lumen',
				activity_usage: ['Conception', 'Formation', 'Impression'].map((activity) => ({
					activity,
					invoices: 0,
					purchases: 0,
					receipts: 1
				})),
				business_start: '2024-01-03',
				vat_liability: { from: '2025-03-15' },
				activities: [
					{ activity: 'Conception', category: 'bic_services' },
					{ activity: 'Formation', category: null },
					{ activity: 'Impression', category: 'bic_services' }
				]
			};
			await expect.poll(readSettings).toEqual(saved);

			const rejected = page.waitForResponse(
				(response) =>
					response.url().endsWith('/api/settings/business') &&
					response.request().method() === 'PATCH'
			);
			await vatStart.fill('10000-03-15');
			await vatStart.press('Tab');
			const response = await rejected;
			expect(await response.json()).toMatchObject({ code: 'invalid_input' });
			await expect(page.getByRole('alert')).toContainText('Une valeur est manquante ou invalide');
			await expect(vatStart).toHaveValue('2025-03-15');
			await capture('rejected-date');

			const release = Promise.withResolvers<void>();
			const requestSeen = Promise.withResolvers<void>();
			const businessSettingsRoute = '**/api/settings/business';
			await page.route(businessSettingsRoute, async (route) => {
				if (route.request().postData()?.includes('10000-03-15')) {
					const refusal = await route.fetch();
					requestSeen.resolve();
					await release.promise;
					await route.fulfill({ response: refusal });
				} else {
					await route.continue();
				}
			});
			const salesOfGoods = 'Vente de marchandises (BIC)';
			try {
				await vatStart.fill('10000-03-15');
				await vatStart.press('Tab');
				await requestSeen.promise;
				await chooseCategory('Conception', salesOfGoods);
				await expect(category('Conception')).toHaveText(salesOfGoods);
			} finally {
				release.resolve();
			}
			await expect
				.poll(async () => (await readSettings()).activities[0].category)
				.toBe('bic_goods');
			await expect(vatStart).toHaveValue('2025-03-15');
			await expect(
				page.getByText('Une valeur est manquante ou invalide', { exact: false })
			).toBeVisible();
			await page.unroute(businessSettingsRoute);
			await chooseCategory('Conception');
			await expect.poll(readSettings).toEqual(saved);

			const accounting = page.getByRole('link', { name: 'Comptabilité', exact: true });
			if (viewport.width === 390)
				await page.getByRole('button', { name: 'Afficher ou masquer le menu' }).click();
			await accounting.click();
			await expect(page).toHaveURL(/\/accounting$/);
			const sidebar = page.getByRole('dialog', { name: 'Sidebar' });
			if (await sidebar.isVisible()) await sidebar.press('Escape');
			await expect(sidebar).toBeHidden();
			await page.goBack();
			await expect(businessTab).toHaveAttribute('aria-selected', 'true');
			await expect(businessTab).toBeInViewport({ ratio: 1 });
			await expect(vatStart).toHaveValue('2025-03-15');
			await expect(category('Conception')).toHaveText(bicServices);
			await expect(category('Formation')).toHaveText('Non attribuée');
			await expect(category('Impression')).toHaveText(bicServices);
			expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(viewport.width);

			await page.reload();
			await expect(vatStart).toHaveValue('2025-03-15');
			await expect(category('Conception')).toHaveText(bicServices);
			await expect(category('Formation')).toHaveText('Non attribuée');
			await expect(category('Impression')).toHaveText(bicServices);
			await capture('saved-settings');
			expect(await readSettings()).toEqual(saved);
			expect(created(await api.GET('/api/settings'))).toEqual(pricing);
			const revised = created(await api.GET('/api/declarations/{id}', { params }));
			expect(revised.declaration).toEqual(filed.declaration);
			expect(revised.filed).toEqual(filed.filed);
			expect(revised.current.receipts).toEqual(filed.current.receipts);
			expect(revised.current.purchases).toEqual(filed.current.purchases);
			expect(revised.sources_changed).toBe(true);
			expect(revised.current.urssaf).toMatchObject([
				{
					category: 'bic_services',
					net: '200',
					activities: [{ activity: 'Conception' }, { activity: 'Impression' }]
				},
				{ category: null, net: '100', activities: [{ activity: 'Formation' }] }
			]);
		});
	});
}
