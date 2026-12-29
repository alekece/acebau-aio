import { readFileSync } from 'node:fs';
import type { Route } from '@playwright/test';
import { created, importStatement } from './seed.js';
import { expect, test } from './services.js';

// Keep the statement's PDF offsets intact while changing the first debit and running balances.
const statement = readFileSync(
	new URL('../../crates/api/tests/fixtures/debits.pdf', import.meta.url),
	'latin1'
)
	.replace('12,50', '80,40')
	.replaceAll('25,00', '92,90')
	.replace('357,50', '289,60')
	.replaceAll('345,00', '277,10');
const file = { name: 'releve.pdf', content: Buffer.from(statement, 'latin1').toString('base64') };

for (const viewport of [
	{ width: 1440, height: 900 },
	{ width: 390, height: 844 }
]) {
	test(`creates one purchase from a bank debit at ${viewport.width}px`, async ({
		page,
		api
	}, testInfo) => {
		await page.setViewportSize(viewport);
		await importStatement(api, file);
		const movements = async () => created(await api.GET('/api/bank-movements'));
		const purchases = async () => created(await api.GET('/api/purchases')).page.records;
		const before = await movements();
		const debit = before.find((row) => row.amount === '-80.40')!;
		async function capture(name: string) {
			expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(
				viewport.width
			);
			if (testInfo.project.use.screenshot === 'on')
				await page.screenshot({ path: testInfo.outputPath(name + '.png'), animations: 'disabled' });
		}
		async function activeSection(href: string, state: string) {
			const narrow = viewport.width === 390;
			if (narrow) await page.locator('[data-sidebar="trigger"]').click();
			await expect(
				page.locator('a[data-sidebar="menu-button"][data-active="true"]')
			).toHaveAttribute('href', href);
			if (narrow) {
				await capture('sidebar-' + state);
				await page.keyboard.press('Control+b');
				await expect(page.getByRole('dialog')).toHaveCount(0);
			}
		}
		await page.goto('/bank');
		const search = page.getByRole('searchbox');
		await search.fill('Azur');
		const row = page.getByRole('row').filter({ hasText: /-80,40/ });
		const selector = row.getByRole('combobox');
		const label = row.getByRole('button', { name: /Papeterie Azur/ });
		const name = 'Créer une dépense';
		await selector.press('Enter');
		await page.keyboard.press('End');
		await expect(page.getByRole('option', { name })).toBeVisible();
		await capture('menu');
		await page.keyboard.press('Enter');
		const supplier = page.locator('#purchase-supplier');
		await expect(supplier).toHaveValue('Papeterie Azur Carte : *0001');
		await expect(supplier).toBeFocused();
		await expect(page.getByRole('dialog')).toHaveCount(0);
		await activeSection('/accounting', 'purchase');
		await page.goBack();
		await activeSection('/bank', 'back');
		await page.goForward();
		await expect(page).toHaveURL('/accounting?tab=purchases');
		await expect(supplier).toHaveValue('Papeterie Azur Carte : *0001');
		await activeSection('/accounting', 'forward');
		await page.getByRole('button', { name: 'Annuler' }).click();
		await expect(page).toHaveURL('/bank');
		await expect(search).toHaveValue('Azur');
		const create = row.getByRole('button', { name });
		await create.hover();
		await create.focus();
		await capture('transaction');
		await create.press('Enter');
		if (viewport.width === 390) {
			await page.getByRole('button', { name: 'Annuler' }).click();
			await selector.click();
			await page.getByRole('option', { name }).click();
		}
		await expect(supplier).toHaveValue('Papeterie Azur Carte : *0001');
		await expect(supplier).toBeFocused();
		await expect(page.locator('#purchase-payment_date')).toHaveValue(debit.booked_on);
		await expect(page.getByText('Débit à retrouver')).toContainText('80,40');
		await expect(page.locator('#purchase-net')).toHaveCount(0);
		await expect(page.locator('#purchase-vat')).toHaveCount(0);
		await expect(page.locator('#purchase-gross')).toHaveValue('80.40');
		await capture('purchase');
		await page.locator('#purchase-gross').scrollIntoViewIfNeeded();
		await capture('amounts');
		const submit = page.getByRole('button', { name: 'Enregistrer', exact: true });
		await page.locator('#purchase-gross').fill('80');
		await submit.click();
		await expect(page.getByRole('alert')).toContainText(/80,40/);
		await capture('mismatch');
		expect(await purchases()).toEqual([]);
		expect(await movements()).toEqual(before);
		await page.locator('#purchase-gross').fill('80,40');
		await submit.press('Enter');
		await expect(page.locator('header [aria-label="Enregistré"]')).toHaveCount(1);
		await expect(selector).toContainText('Papeterie Azur');
		await expect(search).toHaveValue('Azur');
		await capture('saved');
		await activeSection('/bank', 'saved');
		await page.goForward();
		await expect(page).toHaveURL('/bank');
		await expect(search).toHaveValue('Azur');
		await expect(selector).toContainText('Papeterie Azur');
		await activeSection('/bank', 'forward-saved');
		await capture('forward-saved');
		const book = await purchases();
		expect(book).toHaveLength(1);
		expect(book[0].payment).toMatchObject({
			net: null,
			vat: null,
			vat_status: 'pending',
			payment_date: debit.booked_on
		});
		expect((await movements()).find((row) => row.id === debit.id)?.classification).toEqual({
			purchase: book[0].id
		});
		await page.reload();
		await label.press('Enter');
		await expect(page.getByRole('dialog').getByRole('button', { name })).toHaveCount(0);
		await page.getByRole('link', { name: 'Ouvrir l’achat' }).click();
		await expect(page).toHaveURL('/accounting/purchases/' + book[0].id);
		await expect(page.locator('#purchase-supplier')).toContainText('Papeterie Azur');
		await capture('linked');
		await page.locator('#purchase-gross').scrollIntoViewIfNeeded();
		await capture('linked-amounts');
		await page.goBack();
		await expect(page.getByRole('dialog')).toContainText('Ouvrir l’achat');
	});
}

for (const nextDraft of [true, false]) {
	test(
		nextDraft
			? 'a late purchase response keeps the next debit draft open'
			: 'Forward after a late purchase response stays in Banque',
		async ({ page, api }) => {
			await importStatement(api, file);
			await page.goto('/bank');
			async function start(amount: RegExp) {
				await page.getByRole('row').filter({ hasText: amount }).getByRole('combobox').click();
				await page
					.getByRole('listbox')
					.filter({ visible: true })
					.last()
					.getByRole('option', { name: 'Créer une dépense' })
					.click();
				await expect(page.getByRole('listbox')).toHaveCount(0);
			}
			await start(/-80,40/);
			await page.locator('#purchase-gross').fill('80,40');
			const submitted = Promise.withResolvers<Route>();
			await page.route('**/api/bank-movements/*/purchase', submitted.resolve, { times: 1 });
			await page.getByRole('button', { name: 'Enregistrer', exact: true }).click();
			const route = await submitted.promise;
			const response = await route.fetch();
			expect(response.ok()).toBe(true);
			await page.goBack();
			const supplier = page.locator('#purchase-supplier');
			if (nextDraft) {
				await start(/-12,50/);
				await supplier.fill('Atelier Bleu');
			}
			await route.fulfill({ response });
			await expect(page.locator('tr').filter({ hasText: /-80,40/ })).toContainText(
				'Papeterie Azur'
			);
			if (!nextDraft) {
				await page.goForward();
				await expect(page).toHaveURL('/bank');
				await expect(page.getByRole('searchbox')).toBeVisible();
				await expect(supplier).toHaveCount(0);
				return;
			}
			await expect(supplier).toHaveValue('Atelier Bleu');
			await expect(page.getByText('Débit à retrouver')).toContainText('12,50');
		}
	);
}
