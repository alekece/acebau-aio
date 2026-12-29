import { attachFiling, created, importStatement, setBusinessDates, type Client } from './seed.js';
import { expect, test } from './services.js';

async function receipt(api: Client, reference: string) {
	return created(
		await api.POST('/api/receipts', {
			body: {
				reference,
				activity: 'Design',
				customer: 'Atelier Lune',
				net: '100',
				vat: '20',
				gross: '120',
				collection_date: '2030-02-01',
				origin: 'Boutique',
				nature: 'Affiche',
				payment_method: 'Virement'
			}
		})
	);
}

for (const viewport of [
	{ width: 1440, height: 900 },
	{ width: 390, height: 844 }
]) {
	test(`matches and restores whole bank payments at ${viewport.width}px`, async ({
		api,
		page
	}, testInfo) => {
		await page.setViewportSize(viewport);
		await importStatement(api);
		for (const reference of ['RL-01', 'RL-02']) await receipt(api, reference);
		created(
			await api.POST('/api/purchases', {
				body: {
					supplier: 'Papeterie Azur',
					reference: 'PA-12',
					issue_date: '2030-02-02',
					payment_date: '2030-02-02',
					category: 'Papier',
					payment_method: 'Carte',
					net: '12.50',
					vat: '0',
					other_taxes: '0',
					gross: '12.50',
					professional_share: '1',
					vat_status: 'pending',
					retained_vat: '0'
				}
			})
		);
		await setBusinessDates(api);
		const { declarations: returns } = created(
			await api.POST('/api/declarations', { body: { period: '2020-12-01' } })
		);
		const params = { path: { id: returns.find((row) => row.authority === 'urssaf')!.id } };
		await attachFiling(api, params.path.id);
		created(
			await api.POST('/api/declarations/{id}/filing', {
				params,
				body: { filing_date: '2030-01-15', amount: '50', figures: [] }
			})
		);
		created(
			await api.POST('/api/declarations/{id}/settlement', {
				params,
				body: { payment: '2030-02-27' }
			})
		);
		const books = async () => [
			created(await api.GET('/api/receipts')),
			created(await api.GET('/api/purchases'))
		];
		const before = await books();
		const capture = async (name: string) => {
			expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(
				viewport.width
			);
			if (testInfo.project.use.screenshot === 'on')
				await page.screenshot({ path: testInfo.outputPath(name + '.png'), animations: 'disabled' });
		};
		const saved = () => expect(page.locator('header [aria-label="Enregistré"]')).toHaveCount(1);
		await page.goto('/bank');
		const search = page.getByRole('searchbox');
		await search.fill('rl-02');
		const row = page.locator('tbody tr');
		const selector = row.getByRole('combobox');
		const option = (name: string) => page.getByRole('option', { name });
		const confirm = row.getByRole('button', { name: 'Valider la suggestion' });
		const ignore = option('Ignorer la transaction');
		await expect(row).toHaveCount(1);
		await expect(row).toContainText('FAC-100');
		await expect(confirm).toHaveCount(0);
		await selector.press('Enter');
		await expect(option('RL-01')).toContainText(/Atelier Lune.*Même montant.*120,00.*01\/02\/2030/);
		await expect(option('Apport personnel')).toBeVisible();
		await expect(option('Prélèvement personnel')).toHaveCount(0);
		await expect(page.getByRole('dialog')).toHaveCount(0);
		await capture('ties');
		await option('RL-02').click();
		await expect(row).toContainText('Classée');
		await saved();
		await expect(selector).toHaveText('Recette · RL-02');
		const undo = async () => {
			await selector.click();
			await option('À classer').click();
			await expect(row).toContainText('À classer');
			await saved();
		};
		await undo();
		await selector.click();
		await expect(option('RL-02')).toBeVisible();
		await page.keyboard.press('Escape');
		await search.clear();
		await page.getByRole('button', { name: 'Filtres' }).click();
		await page.getByRole('combobox', { name: 'Statut' }).click();
		await option('Suggestions').click();
		await page.keyboard.press('Escape');
		await expect(row.filter({ hasText: 'Urssaf' }).first()).toBeVisible();
		await capture('suggestions');
		await page.getByRole('button', { name: 'Filtres' }).click();
		await page.getByRole('button', { name: 'Réinitialiser' }).click();
		await page.keyboard.press('Escape');
		await search.fill('pa-12');
		await row.getByRole('button', { name: /Azur/ }).first().press('Enter');
		const dialog = page.getByRole('dialog', { name: 'Transaction', exact: true });
		await expect(dialog).toContainText('Proposition');
		await expect(dialog).toContainText('Même montant');
		await expect(dialog.getByRole('button', { name: 'Valider la suggestion' })).toBeVisible();
		await capture('proposal');
		await dialog.getByRole('link', { name: 'Ouvrir l’achat' }).click();
		await expect(page.getByRole('heading', { name: 'Papeterie Azur' })).toBeVisible();
		await page.goBack();
		await expect(dialog).toBeVisible();
		await page.keyboard.press('Escape');
		await expect(search).toHaveValue('pa-12');
		await search.fill('Azur');
		const debit = row.filter({ hasText: 'Papeterie Azur' }).first();
		const check = debit.getByRole('button', { name: 'Valider la suggestion' });
		await debit.getByRole('combobox').focus();
		await page.keyboard.press('Tab');
		await expect(check).toBeFocused();
		const tooltip = page.locator('[data-slot=tooltip-content]:not([data-state=closed])');
		await expect(tooltip).toContainText('Valider la suggestion');
		await capture('confirm');
		await check.press('Enter');
		await expect(debit).toContainText('Classée');
		await expect(confirm).toHaveCount(0);
		await saved();
		await debit.getByRole('combobox').click();
		await expect(page.getByRole('option')).toHaveText([
			'À classer',
			'Transfert interne',
			'Prélèvement personnel',
			'Ignorer la transaction'
		]);
		await capture('classified');
		await option('À classer').click();
		await expect(row.first()).toContainText('À classer');
		await saved();
		await expect(confirm).toHaveCount(1);
		await selector.first().click();
		await expect(option('Transfert interne')).toBeVisible();
		await expect(option('Prélèvement personnel')).toBeVisible();
		await capture('unclassified');
		await ignore.click();
		await expect(row.first()).toContainText('Ignorée');
		await saved();
		await capture('ignored');
		await row.first().getByRole('button', { name: 'Rétablir la transaction' }).click();
		await expect(row.first()).toContainText('À classer');
		await saved();
		await selector.first().click();
		await expect(option('Prélèvement personnel')).toBeVisible();
		await option('Transfert interne').click();
		await expect(selector.first()).toHaveText('Transfert interne');
		await saved();
		await page.reload();
		await page.getByRole('searchbox').fill('Azur');
		await expect(selector.first()).toHaveText('Transfert interne');
		await capture('reserve');
		await selector.first().click();
		await option('Prélèvement personnel').click();
		await expect(selector.first()).toHaveText('Prélèvement personnel');
		await saved();
		await page.reload();
		await page.getByRole('searchbox').fill('Azur');
		await expect(selector.first()).toHaveText('Prélèvement personnel');
		expect(await books()).toEqual(before);
	});
}

test('keeps the original line available to retry a failed classification', async ({
	page,
	api
}) => {
	await importStatement(api);
	let fail!: () => void;
	const pending = new Promise<void>((resolve) => (fail = resolve));
	await page.route(
		'**/api/bank-movements/*/classification',
		async (route) => {
			await pending;
			await route.fulfill({ status: 503, json: { code: 'unavailable' } });
		},
		{ times: 1 }
	);
	await page.goto('/bank');
	await page.getByRole('searchbox').fill('fac-100');
	await page.getByRole('combobox').click();
	await page.getByRole('option', { name: 'Ignorer la transaction' }).click();
	await expect(page.getByRole('combobox')).toBeDisabled();
	fail();
	await expect(page.getByRole('alert')).toContainText('ne peut pas répondre');
	await expect(page.locator('tbody')).toContainText('À classer');
	await page.getByRole('button', { name: /FAC-100/ }).click();
	await page.getByRole('dialog').getByRole('button', { name: 'Ignorer la transaction' }).click();
	await expect(page.locator('tbody')).toContainText('Ignorée');
	await expect(page.getByRole('alert')).toHaveCount(0);
	await page.getByRole('button', { name: /FAC-100/ }).click();
	await page.getByRole('dialog').getByRole('button', { name: 'Rétablir la transaction' }).click();
	await expect(page.locator('tbody')).toContainText('À classer');
});

test('keeps a proposed receipt in À classer until confirmed and allows matching it again after undo', async ({
	api,
	page
}) => {
	await importStatement(api);
	const payment = await receipt(api, 'RL-03');
	await page.goto('/bank');
	await page.getByRole('searchbox').fill('fac-100');
	await page.getByRole('button', { name: 'Filtres' }).click();
	await page.getByRole('combobox', { name: 'Statut' }).click();
	await page.getByRole('option', { name: 'À classer' }).click();
	await page.keyboard.press('Escape');
	const row = page.locator('tbody tr');
	await expect(row).toContainText('Suggestion');
	await row.getByRole('button', { name: /FAC-100/ }).press('Enter');
	const dialog = page.getByRole('dialog', { name: 'Transaction', exact: true });
	await expect(dialog.getByRole('link', { name: 'Ouvrir la recette' })).toHaveAttribute(
		'href',
		'/accounting/receipts/' + payment.id
	);
	await dialog.getByRole('button', { name: 'Valider la suggestion' }).press('Enter');
	await expect(row).toContainText('Aucun résultat');
	await page.getByRole('button', { name: 'Filtres 1', exact: true }).click();
	await page.getByRole('button', { name: 'Réinitialiser' }).click();
	await page.keyboard.press('Escape');
	await expect(row).toContainText('Classée');
	const selector = row.getByRole('combobox');
	await selector.press('Enter');
	await page.getByRole('option', { name: 'À classer' }).click();
	await expect(row).toContainText('À classer');
	await selector.press('Enter');
	await page.getByRole('option', { name: /RL-03/ }).click();
	await expect(row).toContainText('Classée');
	await expect(selector).toHaveText('Recette · RL-03');
});

test('collects an unpaid invoice from a bank credit only after confirmation', async ({
	page,
	api
}) => {
	await importStatement(api);
	const invoice = created(
		await api.POST('/api/invoices', {
			body: {
				activity: 'Design',
				customer: 'Atelier Lune',
				reference: 'FAC-100',
				source: 'Orbit',
				issue_date: '2030-01-03',
				due_date: '2030-01-31',
				net: '100',
				vat: '20',
				gross: '120',
				lines: [{ description: 'Affiche', net: '100', vat: '20' }]
			}
		})
	);
	await page.goto('/bank');
	await page.getByRole('searchbox').fill('fac-100');
	const row = page.locator('tbody tr');
	await expect(row).toHaveCount(1);
	await expect(row.getByRole('combobox')).toHaveText('FAC-100');
	await row.getByRole('button', { name: 'Refuser la suggestion' }).click();
	await expect(row.getByRole('combobox')).toHaveText('Rapprocher…');
	await row.getByRole('combobox').click();
	await page.getByRole('option', { name: /FAC-100/ }).click();
	const dialog = page.getByRole('dialog', { name: 'Encaisser la facture' });
	await expect(dialog.getByRole('combobox')).toHaveText('Virement');
	await expect(dialog).toContainText(/120,00/);
	await dialog.getByRole('button', { name: 'Annuler' }).click();
	expect(created(await api.GET('/api/receipts')).page.total).toBe(0);
	await page.reload();
	await page.getByRole('searchbox').fill('fac-100');
	await expect(row.getByRole('combobox')).toHaveText('Rapprocher…');
	await row.getByRole('combobox').click();
	await page.getByRole('option', { name: /FAC-100/ }).click();
	await dialog.getByRole('button', { name: 'Encaisser' }).click();
	await expect(row).toContainText('Classée');
	await expect(row.getByRole('combobox')).toHaveText('FAC-100');
	const statements = created(await api.GET('/api/bank-movements'));
	const payment = statements.find((item) => item.description.includes('FAC-100'))!;
	const receipts = created(await api.GET('/api/receipts')).page.records;
	expect(receipts).toHaveLength(1);
	expect(receipts[0].collection_date).toBe(payment.booked_on);
	expect(receipts[0].payment_method).toBe('Virement');
	expect(receipts[0].gross).toMatch(/^120(?:\.0+)?$/);
	expect(payment.classification).toEqual({ receipt: receipts[0].id });
	expect(
		created(
			await api.GET('/api/invoices/{invoice_id}', { params: { path: { invoice_id: invoice.id } } })
		).receipt_ids
	).toEqual([receipts[0].id]);
});

test('ranks an exact invoice reference before other equal payments and leaves the decision open', async ({
	page,
	api
}) => {
	await importStatement(api);
	await receipt(api, 'RL-03');
	for (const reference of ['TEST-002', 'FAC-100']) {
		created(
			await api.POST('/api/invoices', {
				body: {
					activity: 'Design',
					customer: 'Atelier Lune',
					reference,
					source: 'Orbit',
					issue_date: reference === 'FAC-100' ? '2030-01-03' : '2026-11-01',
					net: '100',
					vat: '20',
					gross: '120',
					lines: []
				}
			})
		);
	}
	await page.goto('/bank');
	await page.getByRole('searchbox').fill('FAC-100');
	const row = page.getByRole('row').filter({ hasText: 'FAC-100' });
	await expect(row).toHaveCount(1);
	await expect(row.getByRole('button', { name: 'Valider la suggestion' })).toHaveCount(0);
	await row.getByRole('combobox').click();
	const options = page.getByRole('option');
	await expect(options.first()).toContainText(/FAC-100.*Encaisser cette facture.*Même référence/);
	await expect(options.nth(1)).toContainText(/RL-03.*Rattacher cette recette/);
	await expect(options.nth(2)).toContainText('TEST-002');
	await options.first().click();
	await page.getByRole('dialog').getByRole('button', { name: 'Annuler' }).click();
	expect(created(await api.GET('/api/receipts')).page.total).toBe(1);
});

test('classifies a €50 transfer on both accounts without changing balances', async ({
	page,
	api
}) => {
	await importStatement(api);
	const accounts = async () => created(await api.GET('/api/bank-accounts'));
	const before = await accounts();
	await page.goto('/bank');
	await page.getByRole('searchbox').fill('VIR-001');
	const rows = page.locator('tbody tr');
	await expect(rows).toHaveCount(2);
	await rows.last().getByRole('combobox').click();
	await page.getByRole('option', { name: /Classer les deux mouvements/ }).click();
	await expect(rows.getByRole('combobox')).toHaveText(['Transfert interne', 'Transfert interne']);
	expect(await accounts()).toEqual(before);
});
