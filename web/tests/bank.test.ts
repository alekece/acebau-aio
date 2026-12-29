import { readFileSync } from 'node:fs';
import type { components } from '../src/lib/api/schema.js';
import { attachFiling, created, importStatement, setBusinessDates, upload } from './seed.js';
import { expect, test } from './services.js';

const statement = readFileSync(
	new URL('../../crates/api/tests/fixtures/debits.pdf', import.meta.url)
);
const iban = 'FR4900000000000000000000001';
const account = { iban, currency: 'EUR' };

for (const viewport of [
	{ width: 1440, height: 900 },
	{ width: 390, height: 844 }
]) {
	test(`restores the filtered bank list after viewing an invoice at ${viewport.width}px`, async ({
		page,
		api
	}, testInfo) => {
		await page.setViewportSize(viewport);
		const payment = {
			activity: 'Design',
			customer: 'Atelier Lune',
			net: '100',
			vat: '20',
			gross: '120'
		};
		const receipt = created(
			await api.POST('/api/receipts', {
				body: {
					...payment,
					collection_date: '2026-12-01',
					origin: 'Boutique',
					nature: 'Affiche',
					payment_method: 'Virement'
				}
			})
		);
		const invoice = created(
			await api.POST('/api/invoices', {
				body: {
					...payment,
					reference: 'F-2026-095',
					source: 'Orbit',
					issue_date: '2026-11-25',
					due_date: '2026-12-10',
					lines: [{ description: 'Affiche', net: '100', vat: '20' }]
				}
			})
		);
		created(
			await api.POST('/api/invoices/{invoice_id}/payments', {
				params: { path: { invoice_id: invoice.id } },
				body: { existing: { receipt_id: receipt.id } }
			})
		);
		await page.setContent(
			'<article style="width:300px;height:340px;padding:24px"><h1>Facture F-2026-095</h1><p>Atelier Lune · Affiche</p><p>Total TTC 120,00 €</p></article>'
		);
		const form = new FormData();
		form.append(
			'file',
			new Blob([new Uint8Array(await page.locator('article').screenshot())]),
			'facture.png'
		);
		const original = created(
			await api.POST('/api/invoices/{invoice_id}/originals', {
				params: { path: { invoice_id: invoice.id } },
				body: { file: 'facture.png' },
				bodySerializer: () => form
			})
		);
		const file_id = await upload(api, 'releve.pdf', statement);
		const rows: components['schemas']['BankMovementRecord'][] = Array.from(
			{ length: 18 },
			(_, index) => ({
				...account,
				id: index + 1,
				booked_on: '2026-12-' + String(18 - index).padStart(2, '0'),
				amount: '-650',
				balance: '1000',
				description: 'Virement vers l’épargne ' + (18 - index),
				classification: { category: 'reserve_transfer' },
				file_id,
				page: 1,
				row_number: index + 1
			})
		);
		Object.assign(rows[1], {
			description: 'Imprimerie du Canal',
			amount: '-80.40',
			classification: 'unclassified'
		});
		Object.assign(rows[2], {
			description: 'Virement Papeterie Azur',
			amount: '-12.50',
			classification: { category: 'ignored' }
		});
		Object.assign(rows[17], {
			description: 'Virement Atelier Lune',
			amount: '120',
			classification: { receipt: receipt.id }
		});
		const quiet = 'FR7600000000000000000000000';
		const bank = { ...account, bank_name: 'Orbite', bic: 'TESTFR00' };
		await page.route('**/api/bank-accounts', (route) =>
			route.fulfill({
				json: [
					{ ...bank, movement_count: rows.length },
					{ ...bank, iban: quiet, movement_count: 0 }
				]
			})
		);
		const history: components['schemas']['BankCashflow'][] = Array.from(
			{ length: 13 },
			(_, index) => {
				const period = (index === 0 ? '2025-12' : '2026-' + String(index).padStart(2, '0')) + '-01';
				const amount = ['3600', '3400', '3300', '3500'][index % 4];
				return {
					period,
					through: period.slice(0, 8) + '28',
					currency: 'EUR',
					incoming: index === 12 ? '4406' : amount,
					outgoing: index === 12 ? '2288.40' : amount,
					balance: index === 12 ? '5527.60' : '3410',
					change: index === 12 ? '2117.60' : '0'
				};
			}
		);
		const last = history.at(-1)!;
		await page.route('**/api/bank-cashflow', (route) =>
			route.fulfill({
				json: [
					...history,
					{ ...last, iban, balance: '2327.60' },
					{ ...last, iban: quiet, incoming: '0', outgoing: '0', balance: '3200', change: '0' }
				]
			})
		);
		await page.route('**/api/bank-movements', (route) => route.fulfill({ json: rows }));
		await page.route('**/api/bank-matches', (route) => route.fulfill({ json: [] }));
		async function capture(name: string) {
			if (testInfo.project.use.screenshot === 'on')
				await page.screenshot({
					path: testInfo.outputPath(name + '.png'),
					animations: 'disabled'
				});
		}
		if (viewport.width === 1440) {
			await page.goto('/accounting');
			await page.getByRole('link', { name: 'Banque' }).click();
		} else await page.goto('/bank');
		const movements = page.locator('tbody tr');
		await expect(movements).toHaveCount(15);
		await expect(movements.first()).toContainText('18/12/2026');
		await expect(page.getByText('Aucune transaction')).toBeVisible();
		const label = page.getByRole('button', { name: 'Imprimerie du Canal' });
		const color = await label.evaluate((el) => getComputedStyle(el).color);
		await label.hover();
		await expect(label).toHaveCSS('color', color);
		await capture('bank');
		const summary = page.getByRole('button', { name: /Solde total disponible/ });
		await expect(summary).toContainText(/5\s?527,60.*\+2\s?117,60/);
		await summary.click();
		const chart = page.getByRole('dialog', { name: 'Entrées, sorties et solde' });
		await expect(chart.getByRole('button', { name: /décembre 2026/ })).toHaveAttribute(
			'aria-pressed',
			'true'
		);
		await expect(chart.locator('line')).toHaveCount(11);
		await capture('cashflow');
		await chart.getByRole('combobox', { name: 'Mois' }).click();
		await page.getByRole('option', { name: 'novembre' }).click();
		await expect(chart).toContainText(/Solde de fin de mois.*3\s?410,00/);
		await chart.getByRole('combobox', { name: 'Année' }).click();
		await page.getByRole('option', { name: '2025' }).click();
		await expect(chart.getByRole('button', { name: /décembre 2025/ })).toHaveAttribute(
			'aria-pressed',
			'true'
		);
		await page.keyboard.press('Escape');
		await expect(summary).toBeFocused();
		await page.getByRole('button', { name: 'Colonnes' }).click();
		await page.getByRole('menuitemcheckbox', { name: 'Compte', exact: true }).click();
		await page.keyboard.press('Escape');
		await expect(movements.first()).toContainText('0001');
		await movements
			.nth(1)
			.getByText(/-80,40/)
			.click();
		const detail = page.getByRole('dialog', { name: 'Transaction', exact: true });
		await expect(detail).toContainText('À classer');
		await page.keyboard.press('Escape');
		const search = page.getByRole('searchbox');
		await search.fill('f-2026-095');
		await expect(movements).toHaveCount(1);
		await expect(movements).toContainText(/\+120,00/);
		await expect(page.getByText('18 transactions', { exact: true })).toBeVisible();
		await search.fill('virement');
		await page.getByRole('button', { name: 'Filtres' }).click();
		const choose = async (label: string, name: string) => {
			await page.getByRole('combobox', { name: label }).click();
			await page.getByRole('option', { name }).click();
		};
		await choose('Compte', quiet);
		await expect(page.getByRole('row', { name: /Aucun résultat/ })).toBeVisible();
		await choose('Compte', iban);
		await page.getByRole('combobox', { name: 'Statut' }).press('Enter');
		await page.keyboard.press('End');
		await page.keyboard.press('ArrowUp');
		await page.keyboard.press('Enter');
		await expect(page.getByRole('combobox', { name: 'Statut' })).toHaveText('Classée');
		await expect(page.getByRole('combobox', { name: 'Compte' })).toBeInViewport({ ratio: 1 });
		await capture('filters');
		await page.keyboard.press('Escape');
		await page.getByTitle('Page suivante').click();
		const trigger = page.getByRole('button', { name: 'Virement Atelier Lune' });
		await trigger.focus();
		await expect(trigger).toBeFocused();
		await capture('focus');
		await page.keyboard.press('Enter');
		await expect(detail).toContainText('F-2026-095');
		await capture('transaction');
		await detail.getByRole('link', { name: 'Voir la facture' }).press('Enter');
		await page.getByRole('button', { name: 'Voir la facture F-2026-095' }).click();
		await expect(page.getByRole('img', { name: 'F-2026-095' })).toHaveAttribute(
			'src',
			'/api/files/' + original.id + '/content'
		);
		await capture('invoice');
		await page.keyboard.press('Escape');
		await page.goBack();
		await expect(detail).toBeVisible();
		await detail.getByRole('button', { name: 'Relevé importé' }).press('Enter');
		const source = page.getByRole('dialog', { name: 'Relevé importé' });
		await expect(source.locator('iframe')).toBeVisible();
		const [download] = await Promise.all([
			page.waitForEvent('download'),
			source.getByRole('link').click()
		]);
		expect(readFileSync(await download.path())).toEqual(statement);
		await capture('statement');
		await page.keyboard.press('Escape');
		await expect(source).toBeHidden();
		await page.keyboard.press('Escape');
		await expect(trigger).toBeFocused();
		await expect(search).toHaveValue('virement');
		await expect(page.getByRole('button', { name: /Filtres/ })).toContainText('2');
		await expect(movements).toHaveCount(1);
		await capture('return');
	});
}

test('opens the purchase, its current proof and the settled return from a confirmed statement', async ({
	api,
	page
}) => {
	await importStatement(api);
	const purchase = created(
		await api.POST('/api/purchases', {
			body: {
				supplier: 'Azur',
				reference: 'A12',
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
	const id = returns.find((row) => row.authority === 'urssaf')!.id;
	const params = { path: { id } };
	await attachFiling(api, params.path.id);
	created(
		await api.POST('/api/declarations/{id}/filing', {
			params,
			body: { filing_date: '2030-01-15', amount: '50', figures: [] }
		})
	);
	created(
		await api.POST('/api/declarations/{id}/settlement', { params, body: { payment: '2030-02-27' } })
	);
	const movements = created(await api.GET('/api/bank-movements'));
	const debit = movements.find((row) => row.description.includes('Azur'))!;
	const settlement = movements.find(
		(row) => row.description.includes('VIR-001') && row.amount.startsWith('-')
	)!;
	for (const [row, body] of [
		[debit, { purchase: purchase.id }],
		[settlement, { settlement: id }]
	] as const) {
		created(
			await api.PUT('/api/bank-movements/{movement_id}/classification', {
				params: { path: { movement_id: row.id } },
				body
			})
		);
	}
	await page.goto('/bank');
	const search = page.getByRole('searchbox');
	await search.fill('A12');
	const transaction = page.getByRole('button', { name: debit.description });
	await transaction.click();
	await page.getByRole('link', { name: 'Ouvrir l’achat' }).click();
	await expect(page.getByRole('heading', { name: 'Azur' })).toBeVisible();
	const form = new FormData();
	form.append('file', new Blob([new Uint8Array(statement)]), 'preuve.pdf');
	const proof = created(
		await api.POST('/api/purchases/{purchase_id}/evidence', {
			params: { path: { purchase_id: purchase.id } },
			body: { file: 'preuve.pdf' },
			bodySerializer: () => form
		})
	);
	await page.goBack();
	await page.getByRole('button', { name: 'Voir le justificatif' }).click();
	const dialog = page.getByRole('dialog', { name: 'Voir le justificatif' });
	await expect(dialog.getByRole('link')).toHaveAttribute(
		'href',
		'/api/files/' + proof.id + '/content'
	);
	await page.keyboard.press('Escape');
	await expect(dialog).toBeHidden();
	await page.keyboard.press('Escape');
	await search.fill('Urssaf');
	await page.getByRole('button', { name: settlement.description }).click();
	await page.getByRole('link', { name: 'Voir la déclaration' }).click();
	await expect(page.getByRole('heading', { name: 'Urssaf · décembre 2020' })).toBeVisible();
});

test('distinguishes a pending or failed request from an empty bank', async ({ page }) => {
	await page.goto('/bank');
	await expect(page.getByRole('row', { name: 'Aucune transaction' })).toBeVisible();
	await expect(page.getByText('0 transactions', { exact: true })).toHaveCount(0);
	await page.getByRole('button', { name: 'Importer des versements' }).click();
	await expect(page.getByText('Importez un relevé bancaire avant les versements.')).toBeVisible();
	let fail!: () => void;
	const pending = new Promise<void>((resolve) => (fail = resolve));
	await page.route('**/api/bank-movements', async (route) => {
		await pending;
		await route.fulfill({ status: 503, json: { code: 'unavailable' } });
	});
	await page.reload();
	await expect(page.getByText('En cours…')).toBeVisible();
	fail();
	await expect(page.getByRole('alert')).toContainText('ne peut pas répondre');
});
