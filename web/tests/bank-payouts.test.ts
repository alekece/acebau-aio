import { created, importStatement } from './seed.js';
import { expect, test } from './services.js';
import { servicesStack } from './services-setup.js';
import { inDatabase } from './stack.js';

const header = 'Type,Order,Payout Status,Payout Date,Payout ID,Amount,Fee,Net,Currency';
const charge = 'charge,#24,paid,2030-02-01,8001,125.00,5.00,120.00,EUR';

for (const width of [1440, 390]) {
	test(
		'confirms and undoes the fees behind a bank credit at ' + width + 'px',
		async ({ api, page }, info) => {
			await page.setViewportSize({ width, height: 900 });
			await importStatement(api);
			inDatabase(servicesStack, 'psql', [
				'--dbname=acebau_test_' + info.workerIndex,
				'--set=ON_ERROR_STOP=1',
				"--command=UPDATE bank_movements SET description='Shopify Payments' WHERE description ILIKE '%fac-100%'"
			]);
			await page.goto('/bank');
			const dialog = page.getByRole('dialog');
			const button = page.getByRole('button', { name: 'Importer des versements' });
			async function upload(text: string) {
				const chooser = page.waitForEvent('filechooser');
				await button.click();
				await (
					await chooser
				).setFiles({ name: 'versements.csv', mimeType: 'text/csv', buffer: Buffer.from(text) });
			}
			await upload('Fichier inconnu');
			await expect(dialog.getByRole('alert')).toContainText('CSV');
			await page.keyboard.press('Escape');
			await upload([header, charge, 'charge,#25,pending,2030-02-02,,90,2,88,EUR'].join('\n'));
			await expect(dialog).toContainText('Lignes non prises en compte · 1');
			const row = dialog.getByRole('row').filter({ hasText: '#24' });
			await expect(row).toContainText(/125,00.*5,00.*120,00/);
			await expect(row).toContainText('Shopify Payments');
			if (info.project.use.screenshot === 'on')
				await page.screenshot({ path: info.outputPath('versement.png'), animations: 'disabled' });
			await dialog.getByRole('button', { name: 'Associer' }).click();
			await expect(dialog.getByText('Associé', { exact: true })).toBeVisible();
			await page.keyboard.press('Escape');
			await page.getByRole('searchbox').fill('Shopify Payments');
			const detail = page.getByRole('button', { name: 'Commande #24' });
			await detail.click();
			await expect(dialog).toContainText(/Brut.*125,00.*Frais.*5,00.*Net versé.*120,00/);
			await dialog.getByRole('button', { name: 'Dissocier le versement' }).click();
			await expect(detail).toHaveCount(0);
			const movements = created(await api.GET('/api/bank-movements'));
			const credit = movements.find((movement) => movement.description === 'Shopify Payments')!;
			expect(credit.payout_id).toBeNull();
			expect(credit.amount).toBe('120.00');
			expect(created(await api.GET('/api/receipts')).page.total).toBe(0);
		}
	);
}
