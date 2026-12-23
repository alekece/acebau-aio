import { readFileSync } from 'node:fs';
import { created } from './seed.js';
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
		const preview = created(await api.POST('/api/bank-statements/preview', { body: file }));
		if (preview.status !== 'parsed' || !preview.confirmation)
			throw new Error('Expected a new statement');
		created(
			await api.POST('/api/bank-statements', { body: { file, confirmation: preview.confirmation } })
		);
		const movements = async () => created(await api.GET('/api/bank-movements'));
		const purchases = async () => created(await api.GET('/api/purchases')).page.records;
		const before = await movements();
		const debit = before.find((row) => row.amount === '-80.40')!;
		async function capture(name: string) {
			expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(
				viewport.width
			);
			if (process.env.PLAYWRIGHT_EVIDENCE)
				await page.screenshot({ path: testInfo.outputPath(name + '.png'), animations: 'disabled' });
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
		await page.goBack();
		await expect(search).toHaveValue('Azur');
		await label.press('Enter');
		const create = page.getByRole('button', { name });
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
		for (const field of ['net', 'vat', 'gross']) {
			const input = page.locator('#purchase-' + field);
			await expect(input).toHaveValue('');
			await expect(input).toHaveJSProperty('required', true);
		}
		await capture('purchase');
		await page.locator('#purchase-gross').scrollIntoViewIfNeeded();
		await capture('amounts');
		await page.locator('#purchase-reference').fill('AZ-2030');
		await page.locator('#purchase-issue_date').fill(debit.booked_on);
		await page.locator('#purchase-payment_method').fill('Carte');
		await page.locator('#purchase-category').fill('Papier');
		await page.locator('#activity').fill('Design');
		const submit = page.getByRole('button', { name: 'Enregistrer', exact: true });
		await page.locator('#purchase-net').fill('67');
		await page.locator('#purchase-vat').fill('13');
		await page.locator('#purchase-gross').fill('80');
		await submit.click();
		await expect(page.getByRole('alert')).toContainText(/80,40/);
		await capture('mismatch');
		expect(await purchases()).toEqual([]);
		expect(await movements()).toEqual(before);
		await expect(page.locator('#purchase-net')).toHaveValue('67');
		await page.locator('#purchase-vat').fill('13,40');
		await page.locator('#purchase-gross').fill('80,40');
		await submit.press('Enter');
		await expect(page.locator('header [aria-label="Enregistré"]')).toHaveCount(1);
		await expect(selector).toContainText('AZ-2030');
		await expect(search).toHaveValue('Azur');
		await capture('saved');
		const book = await purchases();
		expect(book).toHaveLength(1);
		expect((await movements()).find((row) => row.id === debit.id)?.classification).toEqual({
			purchase: book[0].id
		});
		await page.reload();
		await label.press('Enter');
		await expect(page.getByRole('button', { name })).toHaveCount(0);
		await page.getByRole('link', { name: 'Ouvrir l’achat' }).click();
		await expect(page).toHaveURL('/accounting/purchases/' + book[0].id);
		await expect(page.locator('#purchase-reference')).toHaveValue('AZ-2030');
		await capture('linked');
		await page.locator('#purchase-gross').scrollIntoViewIfNeeded();
		await capture('linked-amounts');
		await page.goBack();
		await expect(page.getByRole('dialog')).toContainText('AZ-2030');
	});
}
