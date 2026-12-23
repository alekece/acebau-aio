import { readFileSync } from 'node:fs';
import { created } from './seed.js';
import { expect, test } from './services.js';

const day = readFileSync(new URL('../../crates/api/tests/fixtures/debits.pdf', import.meta.url));
const month = readFileSync(
	new URL('../../crates/financial/tests/fixtures/revolut_pro_fr_eur.pdf', import.meta.url)
);
const iban = 'FR4900000000000000000000001';
const confirmLabel = 'Confirmer l’import';

function amended(from: string, to: string) {
	expect(from).toHaveLength(to.length);
	return Buffer.from(day.toString('latin1').replaceAll(from, to), 'latin1');
}

for (const viewport of [
	{ width: 1440, height: 900 },
	{ width: 390, height: 844 }
]) {
	test(`reviews and imports a statement from Banque at ${viewport.width}px`, async ({
		page,
		api
	}, testInfo) => {
		await page.setViewportSize(viewport);
		if (viewport.width === 1440) {
			await page.goto('/accounting');
			await page.getByRole('link', { name: 'Banque', exact: true }).click();
			await expect(page).toHaveURL(/\/bank\/?$/);
		} else await page.goto('/bank');
		const trigger = page.getByRole('button', { name: 'Importer un relevé' });
		const picker = page.getByRole('dialog', { name: 'Importer un relevé' });
		const file = picker.getByLabel('Fichier PDF du relevé');
		const review = page.getByRole('dialog', { name: 'Vérifier le relevé' });
		const confirm = review.getByRole('button', { name: confirmLabel });
		const breadcrumbCheck = page.locator('header').getByLabel('Enregistré', { exact: true });
		const search = page.getByRole('searchbox');

		async function capture(name: string) {
			if (process.env.PLAYWRIGHT_EVIDENCE)
				await page.screenshot({
					path: testInfo.outputPath(name + '.png'),
					animations: 'disabled'
				});
		}

		async function selectAndPreview(buffer: Buffer, name: string) {
			await file.setInputFiles({ name, mimeType: 'application/pdf', buffer });
			await picker.getByRole('button', { name: 'Prévisualiser le relevé' }).press('Enter');
			await expect(review).toBeVisible();
			await expect(review.getByText(name, { exact: true })).toBeVisible();
		}

		async function preview(buffer: Buffer, name: string) {
			await trigger.press('Enter');
			await expect(file).toBeFocused();
			await selectAndPreview(buffer, name);
		}

		await search.fill('ancienne recherche');
		await trigger.focus();
		await capture('bank');
		await trigger.press('Enter');
		await expect(file).toBeFocused();
		await capture('picker');
		await selectAndPreview(day, 'debits.pdf');
		await expect(review.getByRole('heading', { name: `${iban} · EUR` })).toBeVisible();
		await expect(review).toContainText('02/02/2030 – 02/02/2030');
		await expect(review).toContainText('Contrôle du solde · Équilibré');
		await expect(review).toContainText(/345,00/);
		await expect(review).toContainText('Aucun chevauchement');
		const debitRows = review.getByRole('row', { name: /02\/02\/2030.*Papeterie Azur.*-12,50/ });
		await expect(debitRows).toHaveCount(2);
		await expect(confirm).toBeInViewport({ ratio: 1 });
		await capture('preview');
		await page.keyboard.press('Tab');
		await expect(review.getByRole('button', { name: 'Retour', exact: true })).toBeFocused();
		await page.keyboard.press('Enter');
		await expect(file).toBeFocused();
		await expect(picker.getByRole('button', { name: 'Prévisualiser le relevé' })).toBeDisabled();
		await selectAndPreview(day, 'debits.pdf');
		await review.getByRole('button', { name: 'Annuler', exact: true }).press('Enter');
		await expect(trigger).toBeFocused();
		await expect(search).toHaveValue('ancienne recherche');
		await expect(breadcrumbCheck).toHaveCount(0);
		expect(created(await api.GET('/api/bank-accounts'))).toEqual([]);
		expect(created(await api.GET('/api/bank-movements'))).toEqual([]);

		await preview(day, 'debits.pdf');
		await page.keyboard.press('Escape');
		await expect(trigger).toBeFocused();
		if (viewport.width === 1440) {
			await preview(day, 'debits.pdf');
			await page.goBack();
			await expect(page).toHaveURL(/\/accounting\/?$/);
			await page.goForward();
			await expect(trigger).toBeVisible();
			await expect(review).toBeHidden();
			await expect(search).toHaveValue('ancienne recherche');
		}

		await preview(day, 'debits.pdf');
		await confirm.press('Enter');
		await expect(trigger).toBeFocused();
		await expect(breadcrumbCheck).toHaveCount(1);
		await expect(search).toHaveValue('');
		await expect(page.getByRole('button', { name: 'À classer', exact: true })).toBeVisible();
		const summaries = page.locator('section').filter({
			has: page.getByRole('heading', { name: 'Comptes suivis' })
		});
		await expect(summaries.getByText('2 transactions', { exact: true })).toBeVisible();
		await expect(page.getByRole('row', { name: /Papeterie Azur.*-12,50/ })).toHaveCount(2);
		await capture('imported');

		await preview(day, 'same-bytes.pdf');
		await expect(review).toContainText('Relevé déjà importé.');
		await expect(confirm).toHaveCount(0);
		const originalLink = review.getByRole('link', { name: 'Télécharger l’original' }).first();
		const [download] = await Promise.all([page.waitForEvent('download'), originalLink.click()]);
		expect(readFileSync(await download.path())).toEqual(day);
		await page.keyboard.press('Escape');
		await expect(trigger).toBeFocused();

		await preview(month, 'deux-comptes.pdf');
		const reviewAccounts = review.getByRole('heading', { name: /FR\d+ · EUR/ });
		await expect(reviewAccounts).toHaveCount(2);
		await expect(review).toContainText('Opérations déjà comptées');
		await expect(review.getByRole('row', { name: /\+\d/ }).first()).toBeVisible();
		await expect(confirm).toBeInViewport({ ratio: 1 });
		await capture('overlap');
		await reviewAccounts.nth(1).scrollIntoViewIfNeeded();
		await expect(reviewAccounts.nth(1)).toBeInViewport({ ratio: 1 });
		await expect(confirm).toBeInViewport({ ratio: 1 });
		await capture('second-account');
		await confirm.press('Enter');
		await expect(trigger).toBeFocused();
		const accounts = created(await api.GET('/api/bank-accounts'));
		const movements = created(await api.GET('/api/bank-movements'));
		expect(accounts).toHaveLength(2);
		expect(
			movements.filter(({ description }) => description.includes('Papeterie Azur'))
		).toHaveLength(2);

		const rejections = [
			['chevauchement.pdf', amended('Azur', 'Vert'), /contredit l’historique/, 'conflict'],
			['autre.pdf', Buffer.from('unsupported'), /n’est pas un relevé/, 'unsupported'],
			['solde.pdf', amended('357,50', '357,51'), /Solde incohérent, page 1, ligne 1/, 'balance'],
			['ligne.pdf', amended('12,50', '12,5x'), /Opération illisible, page 1, ligne 1/, 'row'],
			[
				'totaux.pdf',
				amended('522 529 Tm (345,00', '522 529 Tm (345,01'),
				/Totaux incohérents, page 1/,
				'totals'
			]
		] as const;
		for (const [name, buffer, message, evidence] of rejections) {
			await preview(buffer, name);
			await expect(review.getByRole('alert')).toContainText(message);
			await expect(confirm).toHaveCount(0);
			await capture(evidence);
			await page.keyboard.press('Escape');
			await expect(trigger).toBeFocused();
		}

		expect(created(await api.GET('/api/bank-accounts'))).toEqual(accounts);
		expect(created(await api.GET('/api/bank-movements'))).toEqual(movements);
	});
}

test('requires a new preview when bank history changes during review', async ({ page, api }) => {
	await page.goto('/bank');
	const trigger = page.getByRole('button', { name: 'Importer un relevé' });
	const picker = page.getByRole('dialog', { name: 'Importer un relevé' });
	const file = picker.getByLabel('Fichier PDF du relevé');
	const selectMonth = async () => {
		await file.setInputFiles({
			name: 'deux-comptes.pdf',
			mimeType: 'application/pdf',
			buffer: month
		});
		await picker.getByRole('button', { name: 'Prévisualiser le relevé' }).press('Enter');
	};
	await trigger.press('Enter');
	await selectMonth();
	const review = page.getByRole('dialog', { name: 'Vérifier le relevé' });
	const confirm = review.getByRole('button', { name: confirmLabel });
	await expect(confirm).toBeVisible();

	const imported = { name: 'debits.pdf', content: day.toString('base64') };
	const preview = created(await api.POST('/api/bank-statements/preview', { body: imported }));
	if (preview.status !== 'parsed' || !preview.confirmation)
		throw new Error('Expected a valid preview of the intervening statement');
	created(
		await api.POST('/api/bank-statements', {
			body: { file: imported, confirmation: preview.confirmation }
		})
	);

	const accounts = review.getByRole('heading', { name: /FR\d+ · EUR/ });
	await expect(accounts).toHaveCount(2);
	await accounts.nth(1).scrollIntoViewIfNeeded();
	await expect(accounts.nth(1)).toBeInViewport({ ratio: 1 });
	await confirm.press('Enter');
	await expect(review.getByRole('alert')).toContainText('Prévisualisez le fichier à nouveau.');
	await expect(review.getByRole('alert')).toBeInViewport({ ratio: 1 });
	await expect(confirm).toHaveCount(0);
	expect(created(await api.GET('/api/bank-accounts'))).toHaveLength(1);
	expect(created(await api.GET('/api/bank-movements'))).toHaveLength(2);

	await review.getByRole('button', { name: 'Retour', exact: true }).press('Enter');
	await expect(file).toBeFocused();
	await selectMonth();
	await expect(review).toContainText('Opérations déjà comptées');
	await confirm.press('Enter');
	await expect(trigger).toBeFocused();
	expect(created(await api.GET('/api/bank-accounts'))).toHaveLength(2);
});

test('keeps a successful import saved when refreshing bank data fails', async ({ page, api }) => {
	await page.goto('/bank');
	const trigger = page.getByRole('button', { name: 'Importer un relevé' });
	await trigger.press('Enter');
	const picker = page.getByRole('dialog', { name: 'Importer un relevé' });
	await picker.getByLabel('Fichier PDF du relevé').setInputFiles({
		name: 'debits.pdf',
		mimeType: 'application/pdf',
		buffer: day
	});
	await picker.getByRole('button', { name: 'Prévisualiser le relevé' }).press('Enter');
	const review = page.getByRole('dialog', { name: 'Vérifier le relevé' });
	const confirm = review.getByRole('button', { name: confirmLabel });
	await expect(confirm).toBeVisible();
	const posts: string[] = [];
	page.on('request', (request) => {
		if (request.method() === 'POST' && new URL(request.url()).pathname === '/api/bank-statements')
			posts.push(request.url());
	});
	await page.route('**/api/bank-movements', (route) =>
		route.fulfill({ status: 503, json: { code: 'unavailable' } })
	);
	await confirm.press('Enter');
	await expect(review).toBeHidden();
	await expect(trigger).toBeFocused();
	await expect(page.locator('header').getByLabel('Enregistré', { exact: true })).toHaveCount(1);
	await expect(
		page.getByText(
			'Le relevé a été enregistré, mais les données bancaires n’ont pas pu être actualisées.'
		)
	).toBeVisible();
	expect(created(await api.GET('/api/bank-movements'))).toHaveLength(2);
	await page.unroute('**/api/bank-movements');
	await page.getByRole('button', { name: 'Actualiser les données bancaires' }).click();
	await expect(page.getByRole('row', { name: /Papeterie Azur.*-12,50/ })).toHaveCount(2);
	expect(posts).toHaveLength(1);
});

test('rejects statements above the PDF preview limit before upload', async ({ page }) => {
	await page.goto('/bank');
	const trigger = page.getByRole('button', { name: 'Importer un relevé' });
	await trigger.press('Enter');
	const picker = page.getByRole('dialog', { name: 'Importer un relevé' });
	await picker.getByLabel('Fichier PDF du relevé').evaluate((input: HTMLInputElement) => {
		const transfer = new DataTransfer();
		transfer.items.add(new File(['%PDF-1.7', new Uint8Array(16 * 1024 * 1024)], 'grand.pdf'));
		input.files = transfer.files;
		input.dispatchEvent(new Event('change', { bubbles: true }));
	});
	const uploads: string[] = [];
	page.on('request', (request) => {
		if (request.method() === 'POST') uploads.push(request.url());
	});
	await picker.getByRole('button', { name: 'Prévisualiser le relevé' }).press('Enter');
	await expect(picker.getByRole('alert')).toContainText('trop volumineux');
	expect(uploads).toEqual([]);
});
