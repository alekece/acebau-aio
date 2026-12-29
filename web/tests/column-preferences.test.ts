import type { Page, TestInfo } from '@playwright/test';

import { created, setBusinessDates, seed, upload } from './seed.js';
import { expect, test } from './services.js';

const lists = [
	{
		url: '/accounting?tab=purchases',
		name: 'purchases',
		optional: 'Date de paiement',
		required: 'Fournisseur'
	},
	{ url: '/invoices', name: 'invoices', optional: 'Encaissement', required: 'Facture' },
	{ url: '/products', name: 'products', optional: 'Collection', required: 'Nom' },
	{ url: '/files', name: 'files', optional: 'Taille', required: 'Nom' },
	{
		url: '/machines?tab=machines',
		name: 'machines',
		optional: 'Environnement',
		required: 'Surnom'
	},
	{ url: '/machines?tab=models', name: 'models', optional: 'Machines', required: 'Marque' },
	{
		url: '/machines?tab=environments',
		name: 'environments',
		optional: 'Machines',
		required: 'Nom'
	},
	{ url: '/components?tab=pieces', name: 'pieces', optional: 'Version', required: 'Référence' },
	{ url: '/components?tab=materials', name: 'materials', optional: 'Catégorie', required: 'Nom' },
	{ url: '/components?tab=filaments', name: 'filaments', optional: 'Type', required: 'Marque' },
	{ url: '/components?tab=suppliers', name: 'suppliers', optional: 'E-mail', required: 'Nom' }
];

const header = (page: Page, name: string) => page.getByRole('columnheader', { name, exact: true });
const headers = (page: Page) => page.getByRole('columnheader');

async function capture(page: Page, testInfo: TestInfo, name: string) {
	if (testInfo.project.use.screenshot === 'on') {
		await page.screenshot({ path: testInfo.outputPath(name + '.png'), animations: 'disabled' });
	}
}

for (const viewport of [
	{ width: 1440, height: 900 },
	{ width: 390, height: 844 }
]) {
	const touch = viewport.width === 390;
	test.describe(`column preferences at ${viewport.width} × ${viewport.height}`, () => {
		test.use({ viewport, hasTouch: touch });

		test('keeps the choice independently for all eleven lists', async ({
			api,
			baseURL,
			browser,
			context,
			page,
			services
		}, testInfo) => {
			test.setTimeout(120_000);
			await seed(services.apiUrl);
			await upload(api, 'notice.pdf', 'synthetic PDF');
			created(await api.POST('/api/printed-pieces', { body: { reference: 'GALET-SOCLE' } }));
			await setBusinessDates(api);
			created(
				await api.POST('/api/purchases', {
					body: {
						supplier: 'Forma Atelier',
						reference: 'F-2026-26',
						category: 'Matériel',
						payment_method: 'Carte',
						payment_date: '2026-12-18',
						issue_date: '2026-12-10',
						net: '1250',
						vat: '250',
						other_taxes: '0',
						gross: '1500',
						professional_share: '1',
						vat_status: 'retained',
						retained_vat: '250',
						vat_box: '19',
						original_month: '2026-12-01',
						deduction_month: '2026-12-01'
					}
				})
			);

			const defaults = new Map<string, string[]>();
			async function toggle(list: (typeof lists)[number], checked: boolean, target: Page) {
				const picker = target.getByRole('button', { name: 'Colonnes', exact: true });
				await expect(picker).toBeInViewport();
				if (touch) await picker.tap();
				else await picker.press('Enter');

				const option = target.getByRole('menuitemcheckbox', { name: list.optional, exact: true });
				await expect(option).toHaveAttribute('aria-checked', String(checked));
				await expect(
					target.getByRole('menuitemcheckbox', { name: list.required, exact: true })
				).toHaveCount(0);
				if (touch) await option.tap();
				else await option.press('Space');
				await expect(option).toHaveAttribute('aria-checked', String(!checked));
				if (checked) await capture(target, testInfo, list.name + '-picker');
				await target.keyboard.press('Escape');
				if (!touch) await expect(picker).toBeFocused();
				await expect(option).toBeHidden();
			}

			for (const list of lists) {
				await test.step(`Hide a column and return to ${list.name}`, async () => {
					await page.goto(list.url);
					const first = touch && list.name === 'invoices' ? 'Émission' : list.required;
					await expect(header(page, first)).toBeVisible();
					await expect(header(page, list.optional)).toBeVisible();
					const original = (await headers(page).allTextContents()).map((label) => label.trim());
					defaults.set(list.name, original);
					await capture(page, testInfo, list.name + '-defaults');
					await toggle(list, true, page);

					const expected = original.filter((label) => label !== list.optional);
					await expect(headers(page)).toHaveText(expected);
					await page.reload();
					await expect(headers(page)).toHaveText(expected);
					await page.goto('/settings');
					await page.goBack();
					await expect(headers(page)).toHaveText(expected);
					await expect(page.locator('html')).toHaveJSProperty('scrollWidth', viewport.width);
					await capture(page, testInfo, list.name + '-restored');
				});
			}

			await page.goto('about:blank');
			const reopened = await context.newPage();
			const fresh = await browser.newContext({ baseURL, viewport, hasTouch: touch });
			try {
				const firstVisit = await fresh.newPage();
				for (const list of lists) {
					await test.step(`Reopen ${list.name}, compare the fresh profile and restore its default`, async () => {
						const original = defaults.get(list.name)!;
						await reopened.goto(list.url);
						await expect(headers(reopened)).toHaveText(
							original.filter((label) => label !== list.optional)
						);
						await firstVisit.goto(list.url);
						await expect(headers(firstVisit)).toHaveText(original);
						await toggle(list, false, reopened);
						await reopened.reload();
						await expect(headers(reopened)).toHaveText(original);
					});
				}
			} finally {
				await fresh.close();
				await reopened.close();
			}
		});
	});
}

test('ignores invalid and obsolete saved purchase columns', async ({ page }) => {
	await page.goto('/accounting?tab=purchases');
	await expect(header(page, 'Catégorie')).toBeVisible();
	await page.evaluate(() => localStorage.setItem('acebau.columns.purchases', '{invalid'));
	await page.reload();
	await expect(header(page, 'Catégorie')).toBeVisible();

	await page.evaluate(() =>
		localStorage.setItem('acebau.columns.purchases', '["category","supplier","retired",null]')
	);
	await page.reload();
	await expect(header(page, 'Fournisseur')).toBeVisible();
	await expect(header(page, 'TVA')).toBeVisible();
	await expect(header(page, 'Catégorie')).toHaveCount(0);
});
