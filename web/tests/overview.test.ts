import { attachFiling, created, importStatement, type Client } from './seed.js';
import { expect, test } from './services.js';

async function seed(api: Client) {
	const activity = 'Ventes';
	const customer = 'Maison Céleste';
	const sale = { activity, customer, net: '100', vat: '20', gross: '120' };
	created(
		await api.PATCH('/api/settings/business', {
			body: {
				business_start: '2025-01-01',
				vat_liability: { from: '2025-01-01' },
				activities: [
					{ activity, category: 'bic_goods' },
					{ activity: 'Prestations', category: 'bic_goods' }
				]
			}
		})
	);
	for (const year of ['2025', '2026'])
		for (const month of ['01', '02', '03', '04', '05', '06', '07', '08', '09', '10', '11', '12']) {
			for (const name of [activity, 'Prestations']) {
				let net = name === activity ? month + '00' : '2500';
				if (month === '04') net = '100';
				if (year === '2025' && month === '01') net = name === activity ? '50' : '120';
				created(
					await api.POST('/api/receipts', {
						body: {
							...sale,
							activity: name,
							customer: name === activity ? customer : 'Atelier Lune',
							origin: 'Boutique',
							nature: 'Affiche',
							payment_method: 'Carte',
							collection_date: year + '-' + month + '-04',
							net,
							vat: '0',
							gross: net
						}
					})
				);
			}
		}
	for (const [reference, issue_date, due_date, name] of [
		['F-1', '2025-04-04', '2099-01-01', activity],
		['F-2', '2025-05-04', '2025-05-31', activity],
		['F-3', '2025-04-04', '2099-01-01', 'Location']
	]) {
		created(
			await api.POST('/api/invoices', {
				body: {
					...sale,
					activity: name,
					source: 'Orbit',
					reference,
					issue_date,
					due_date,
					lines: [{ description: 'Affiche', net: '100', vat: '20' }]
				}
			})
		);
	}
	created(
		await api.POST('/api/purchases', {
			body: {
				supplier: 'Carton Nord',
				reference: 'F-7',
				issue_date: '2025-04-01',
				payment_date: '2025-04-08',
				category: 'Fournitures',
				payment_method: 'Carte',
				net: '50',
				vat: '10',
				other_taxes: '0',
				gross: '60',
				professional_share: '1',
				vat_status: 'retained',
				retained_vat: '10',
				vat_box: '20',
				original_month: '2025-04-01',
				deduction_month: '2025-04-01'
			}
		})
	);
	const { declarations } = created(
		await api.POST('/api/declarations', { body: { period: '2025-04-01' } })
	);
	const vat = declarations.find((row) => row.authority === 'tva')!;
	await attachFiling(api, vat.id);
	created(
		await api.POST('/api/declarations/{id}/filing', {
			params: { path: { id: vat.id } },
			body: { filing_date: '2025-05-04', amount: '0', figures: [] }
		})
	);
	const id = declarations.find((row) => row.authority === 'urssaf')!.id;
	await attachFiling(api, id);
	created(
		await api.POST('/api/declarations/{id}/filing', {
			params: { path: { id } },
			body: {
				filing_date: '2025-05-04',
				amount: '45',
				figures: [{ field: 'bic_goods', amount: '200' }],
				urssaf_charges: [
					{ social_contributions: '40', training: '5', versement_liberatoire: '0' },
					{ activity, social_contributions: '22', training: '1', versement_liberatoire: '0' },
					{ activity: 'Prestations', social_contributions: '18' }
				]
			}
		})
	);
	await importStatement(api);
	return id;
}

for (const viewport of [
	{ width: 1440, height: 900 },
	{ width: 390, height: 844 }
]) {
	test(
		'keeps April across series, activities and global tasks at ' + viewport.width + 'px',
		async ({ page, api }, info) => {
			await page.setViewportSize(viewport);
			const id = await seed(api);
			const month = new Date().toISOString().slice(0, 7);
			created(await api.POST('/api/declarations', { body: { period: month + '-01' } }));
			async function capture(name: string) {
				if (info.project.use.screenshot === 'on')
					await page.screenshot({
						path: info.outputPath(name + '.png'),
						animations: 'disabled',
						fullPage: viewport.width === 390 && name === 'overview'
					});
			}
			await page.goto('/accounting');
			const net = page.getByRole('button', { name: /^Revenu net/ });
			const april = page.getByRole('button', { name: /^avril 2025/ });
			const activity = page.getByRole('combobox', { name: 'Activité' });
			async function select(name: string) {
				await activity.click();
				await page.getByRole('option', { name, exact: true }).click();
				await expect(april).toHaveAttribute('aria-pressed', 'true');
			}
			const year = page.getByRole('combobox', { name: 'Année' });
			await expect(year).toContainText(String(new Date().getFullYear()));
			await expect(net).toContainText('En attente de la déclaration');
			await net.click();
			await expect(page.getByRole('dialog')).not.toContainText('Détail incomplet');
			await expect(page.getByRole('dialog')).not.toContainText('Mois sans dépôt');
			await page.keyboard.press('Escape');
			await expect(page.getByRole('combobox', { name: 'Mois' })).toBeEnabled();
			await year.click();
			await page.getByRole('option', { name: 'Toutes les années' }).click();
			await expect(net).toContainText('Détail incomplet');
			await expect(year).toContainText('Toutes les années');
			await expect(page.getByRole('combobox', { name: 'Mois' })).toBeDisabled();
			await expect(activity).toContainText('Toutes les activités');
			await expect(page.locator('html')).toHaveJSProperty('scrollWidth', viewport.width);
			await expect(page.getByRole('link', { name: /justificatif manquant/ })).toContainText(
				'Carton Nord'
			);
			const bank = page.getByRole('link', { name: /transactions? à rapprocher/ });
			await expect(bank).toContainText('18 transactions à rapprocher');
			// The €120 credit fits both an earlier receipt and three open invoices.
			const matches = created(await api.GET('/api/bank-matches'));
			const choices = matches.find((group) => group.candidates.some((c) => c.kind === 'invoice'));
			expect(choices?.candidates.map((c) => c.kind)).toEqual([
				'invoice',
				'invoice',
				'invoice',
				'receipt'
			]);
			await expect(bank).toContainText('2 suggestions');
			await net.hover();
			await capture('overview');
			await page.getByRole('button', { name: /^2025 ·/ }).press('Enter');
			await expect(year).toContainText('2025');
			await expect(page.getByRole('combobox', { name: 'Mois' })).toContainText('Tous les mois');
			await april.click();
			await expect(net).toContainText(/105,00\s*€ \/ mois/);
			await page.getByRole('tab', { name: 'Revenu net' }).click();
			await expect(april).toHaveAccessibleName(/105,00/);
			await page.getByRole('tab', { name: 'Règlements' }).click();
			await expect(april).toHaveAccessibleName(/Urssaf payée 0,00/);
			await select('Ventes');
			await expect(april).toHaveAccessibleName(/Charges Urssaf 23,00/);
			await expect(net).toContainText(/77,00/);
			await expect(page.locator('strong')).toHaveCount(6);
			await capture('activity');
			await net.press('Enter');
			const dialog = page.getByRole('dialog');
			await expect(dialog).toContainText('Frais communs');
			await expect(dialog).toContainText('50,00');
			await capture('costs');
			await page.keyboard.press('Escape');
			await expect(net).toBeFocused();
			await page.getByRole('button', { name: /Cotisations \/ CA HT/ }).click();
			await expect(dialog).toContainText('Versement libératoire');
			await expect(dialog).toContainText('22,00');
			await page.keyboard.press('Escape');
			const balance = page.getByRole('link', { name: /À encaisser TTC/ });
			await balance.press('Enter');
			await expect(page.locator('tbody')).toContainText('F-1');
			await expect(page.locator('tbody')).not.toContainText('F-2');
			await page.goBack();
			await expect(balance).toBeFocused();
			await expect(april).toHaveAccessibleName(/Charges Urssaf 23,00/);
			await select('Location');
			await expect(page.locator('strong')).toHaveCount(6);
			await expect(balance).toContainText('120,00');
			await expect(bank).toContainText('2 suggestions');
			await capture('before-first-collection');
			await balance.press('Enter');
			await expect(page.locator('tbody')).toContainText('F-3');
			await expect(page.locator('tbody')).not.toContainText('F-1');
			await page.goBack();
			await expect(balance).toBeFocused();
			await expect(activity).toContainText('Location');
			await select('Prestations');
			await expect(net).toContainText('Détail incomplet');
			await net.click();
			await expect(dialog).toContainText('Formation professionnelle');
			await capture('missing-charges');
			await page.keyboard.press('Escape');
			await select('Toutes les activités');
			await expect(april).toHaveAccessibleName(/Urssaf payée 0,00/);
			const overdue = page.getByRole('link', { name: /facture à relancer/ });
			await overdue.click();
			await expect(page.locator('tbody')).toContainText('F-2');
			await expect(page.locator('tbody')).not.toContainText('F-1');
			await page.goBack();
			const missing = page.getByRole('link', { name: /justificatif manquant/ });
			await missing.press('Enter');
			await expect(page.locator('tbody').getByRole('link', { name: 'Carton Nord' })).toBeVisible();
			await expect(page.getByText('En cours…')).toHaveCount(0);
			await expect(page.getByRole('button', { name: /Filtres 1/ })).toBeVisible();
			await capture('missing-proof');
			await page.goBack();
			await expect(missing).toBeFocused();
			await expect(april).toHaveAttribute('aria-pressed', 'true');
			await bank.click();
			await expect(page.getByRole('button', { name: /Filtres 1/ })).toBeVisible();
			await expect(page.getByRole('button', { name: 'À classer', exact: true })).toHaveCount(0);
			await page.goBack();
			await page.getByRole('button', { name: 'Urssaf 2 déclarations' }).click();
			await page.getByRole('menuitem', { name: /Urssaf à régler/ }).click();
			await expect(page).toHaveURL('/declarations/' + id);
			await page.goBack();
			await page.getByRole('button', { name: 'Urssaf 2 déclarations' }).click();
			await page.getByRole('menuitem', { name: /Urssaf à préparer/ }).click();
			await expect(page.getByRole('heading', { name: /Urssaf ·/ })).toBeVisible();
			await page.goBack();
			const recent = page.getByRole('link', { name: 'Maison Céleste', exact: true });
			await recent.press('Enter');
			await expect(page).toHaveURL(/accounting\/receipts\/\d+/);
			await page.goBack();
			await expect(recent).toBeFocused();
			await page.getByRole('link', { name: /Voir les factures/ }).click();
			await expect(page.getByRole('tab', { name: 'Factures' })).toHaveAttribute(
				'aria-selected',
				'true'
			);
		}
	);
}

for (const viewport of [
	{ width: 1440, height: 900 },
	{ width: 390, height: 844 }
]) {
	test(
		'groups pending returns and restores focus at ' + viewport.width + 'px',
		async ({ page, api }, info) => {
			await page.setViewportSize(viewport);
			const actions = page.locator('section').filter({
				has: page.getByRole('heading', { name: 'À traiter' })
			});
			const chart = page
				.locator('section')
				.filter({ has: page.getByRole('tab', { name: 'CA HT' }) });
			await page.goto('/accounting');
			await expect(actions).toBeVisible();
			await expect(actions.getByRole('button')).toHaveCount(0);
			await expect(actions.getByRole('link', { name: /TVA à|Urssaf à|Crédit de/ })).toHaveCount(0);

			created(
				await api.PATCH('/api/settings/business', {
					body: { business_start: '2025-01-01', vat_liability: 'exempt' }
				})
			);
			await page.reload();
			const singleton = actions.getByRole('button', { name: /Urssaf à préparer .+/ });
			await expect(singleton).toBeVisible();
			await expect(actions.getByRole('button')).toHaveCount(1);
			await singleton.press('Enter');
			await expect(page.getByRole('heading', { name: /Urssaf ·/ })).toBeVisible();
			await page.goBack();
			await expect(actions.getByRole('link', { name: /Urssaf à préparer .+/ })).toBeFocused();

			const id = await seed(api);
			await page.reload();
			await expect(actions.getByRole('button', { name: /TVA à préparer .+/ })).toBeVisible();
			const height = (await chart.boundingBox())!.height;
			for (let month = 1; month <= 12; month++) {
				if (month === 4) continue;
				const period = '2025-' + String(month).padStart(2, '0') + '-01';
				const { declarations } = created(await api.POST('/api/declarations', { body: { period } }));
				if (month === 12) {
					const vat = declarations.find((row) => row.authority === 'tva')!;
					await attachFiling(api, vat.id);
					created(
						await api.POST('/api/declarations/{id}/filing', {
							params: { path: { id: vat.id } },
							body: {
								filing_date: '2026-01-05',
								amount: '-10',
								figures: [{ field: '26', amount: '10' }]
							}
						})
					);
				}
			}
			await page.reload();

			const vat = actions.getByRole('button', { name: 'TVA 12 déclarations' });
			const urssaf = actions.getByRole('button', { name: 'Urssaf 13 déclarations' });
			await expect(actions.getByRole('button')).toHaveCount(2);
			await expect(actions.getByRole('link')).toHaveCount(3);
			await expect(vat).toBeVisible();
			await expect(urssaf).toBeVisible();
			expect((await chart.boundingBox())!.height).toBe(height);
			await expect(page.locator('html')).toHaveJSProperty('scrollWidth', viewport.width);

			if (info.project.use.screenshot === 'on')
				await page.screenshot({
					path: info.outputPath('grouped.png'),
					animations: 'disabled',
					fullPage: viewport.width === 390
				});
			await page.getByRole('combobox', { name: 'Année' }).click();
			await page.getByRole('option', { name: '2025', exact: true }).click();
			const april = chart.getByRole('button', { name: /^avril 2025/ });
			await april.click();
			await chart.getByRole('tab', { name: 'Règlements' }).click();
			await expect(april).toHaveAttribute('aria-pressed', 'true');
			await expect(april).toHaveAccessibleName(/Urssaf payée/);

			const { actions: before } = created(await api.GET('/api/accounting'));
			await urssaf.press('Enter');
			const menu = page.getByRole('menu');
			await expect(menu.getByRole('menuitem')).toHaveCount(13);
			expect(await menu.evaluate((el) => el.scrollHeight > el.clientHeight)).toBe(true);
			expect(created(await api.GET('/api/accounting')).actions.declarations).toEqual(
				before.declarations
			);
			if (info.project.use.screenshot === 'on')
				await page.screenshot({
					path: info.outputPath('choose-month.png'),
					animations: 'disabled'
				});
			await page.keyboard.press('Escape');
			await expect(urssaf).toBeFocused();

			await urssaf.press('ArrowDown');
			const payment = menu.getByRole('menuitem', { name: /avril 2025.*Urssaf à régler/i });
			for (
				let i = 0;
				i < 13 && !(await payment.evaluate((el) => el === document.activeElement));
				i++
			)
				await page.keyboard.press('ArrowDown');
			await expect(payment).toBeFocused();
			await expect(payment).toBeInViewport();
			await page.keyboard.press('Enter');
			await expect(page).toHaveURL('/declarations/' + id);
			await page.goBack();
			await expect(urssaf).toBeFocused();
			await expect(april).toHaveAttribute('aria-pressed', 'true');
			await expect(april).toHaveAccessibleName(/Urssaf payée/);

			const current = before.declarations.find((row) => row.authority === 'tva' && row.id == null)!;
			const month = new Intl.DateTimeFormat('fr', {
				month: 'long',
				year: 'numeric',
				timeZone: 'UTC'
			}).format(new Date(current.period));
			await vat.press('ArrowDown');
			await expect(menu.getByRole('menuitem')).toHaveCount(12);
			await expect(
				menu.getByRole('menuitem', { name: /décembre 2025.*Crédit de TVA à suivre/i })
			).toBeVisible();
			const preparation = menu.getByRole('menuitem', {
				name: new RegExp(month + '.*TVA à préparer', 'i')
			});
			await page.keyboard.press('Home');
			await expect(preparation).toBeFocused();
			await page.keyboard.press('Enter');
			await expect(
				page.getByRole('heading', { name: new RegExp('TVA · CA3 · ' + month, 'i') })
			).toBeVisible();
			await page.goBack();
			await expect(vat).toBeFocused();
			await expect(april).toHaveAttribute('aria-pressed', 'true');
			await expect(april).toHaveAccessibleName(/Urssaf payée/);
			const after = created(await api.GET('/api/accounting')).actions.declarations;
			const prepared = after.find(
				(row) => row.authority === 'tva' && row.period === current.period
			)!;
			expect(prepared.id).toBeTruthy();
			expect(after.filter((row) => row.id !== prepared.id)).toEqual(
				before.declarations.filter((row) => row !== current)
			);
		}
	);
}

test('keeps negative income below the zero tick and distinguishes missing from zero', async ({
	page,
	api
}) => {
	const overview = created(await api.GET('/api/accounting'));
	const row = overview.monthly[0];
	const monthly = ['-35', '65', null, '0'].map((net_income, i) => ({
		...row,
		period: '2025-0' + (i + 1) + '-01',
		indicators: { ...row.indicators, net_income }
	}));
	await page.route('**/api/accounting*', (route) =>
		route.fulfill({
			json: { ...overview, monthly, actions: { ...overview.actions, missing_settings: [] } }
		})
	);
	await page.goto('/accounting');
	await page.getByRole('combobox', { name: 'Année' }).click();
	await page.getByRole('option', { name: '2025', exact: true }).click();
	await expect(page.getByText('Rien à traiter')).toBeVisible();
	await expect(page.getByText('Aucun encaissement')).toBeVisible();
	await page.getByRole('tab', { name: 'Revenu net' }).click();
	const january = page.getByRole('button', { name: /janvier 2025.*-35,00/ });
	const baseline = page.locator('section').getByText(/^(0|0,00)\s*€$/);
	const bar = await january.locator('[style*="height"]').boundingBox();
	const tick = await baseline.boundingBox();
	expect(Math.abs(bar!.y - (tick!.y + tick!.height / 2))).toBeLessThan(3);
	await expect(page.getByRole('button', { name: /mars 2025.*Non renseigné/ })).toBeVisible();
	await expect(page.getByRole('button', { name: /avril 2025.*0,00/ })).toBeVisible();
});

test('keeps pending and failed accounting requests distinct from empty books', async ({ page }) => {
	let fail!: () => void;
	const pending = new Promise<void>((resolve) => (fail = resolve));
	await page.route('**/api/accounting', async (route) => {
		await pending;
		await route.fulfill({ status: 503, json: { code: 'unavailable' } });
	});
	await page.goto('/accounting');
	await expect(page.getByText('En cours…')).toBeVisible();
	fail();
	await expect(page.getByRole('alert')).toContainText('ne peut pas répondre');
	await expect(page.getByText('Rien à traiter')).toHaveCount(0);
});
