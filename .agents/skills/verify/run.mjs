#!/usr/bin/env node
import { execFileSync } from 'node:child_process';
import { existsSync, mkdtempSync, renameSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { CHECKOUT, isRunning, stackOf } from '../../../web/tests/stack.ts';

const { chromium, expect, request } = createRequire(join(CHECKOUT, 'web/package.json'))(
	'@playwright/test'
);
const stack = stackOf();
const feature = process.argv[2];
const journeys = {
	async products(page, capture) {
		await page.goto('/products');
		const product = page.getByRole('link', { name: /Lampe Galet/ });
		await expect(product).toBeVisible();
		await capture('list');
		await product.click();
		await expect(page).toHaveURL(/\/products\/\d+$/);
		await expect(page.getByRole('heading', { name: /Lampe Galet/ })).toBeVisible();
		await expect(page.getByRole('combobox', { name: 'Version' })).toHaveText('v1');
		await capture('detail');
		await page.goBack();
		await expect(product).toBeVisible();
	},
	async suppliers(page, capture) {
		await page.goto('/components?tab=suppliers');
		const other = page.getByRole('link', { name: 'Cartonnerie du Port' });
		await expect(other).toBeVisible();
		await page.getByRole('searchbox').fill('Martin');
		await expect(other).toHaveCount(0);
		const supplier = page.getByRole('link', { name: 'Plastiques Martin' });
		await expect(supplier).toBeVisible();
		await capture('filtered');
		await supplier.press('Enter');
		await expect(page).toHaveURL(/\/components\/suppliers\/\d+$/);
		await expect(page.getByRole('heading', { name: 'Plastiques Martin' })).toBeVisible();
		await expect(page.locator('#supplier-email')).toHaveValue('contact@example.com');
		await capture('detail');
	},
	async accounting(page, capture) {
		await page.goto('/accounting');
		const invoices = page.getByRole('link', { name: /Voir les factures/ });
		await expect(invoices).toBeVisible();
		await expect(page.getByText('Aucun encaissement', { exact: true })).toBeVisible();
		await invoices.scrollIntoViewIfNeeded();
		await capture('overview');
		await invoices.click();
		await expect(page.getByRole('tab', { name: 'Factures' })).toHaveAttribute('aria-selected', 'true');
		await expect(page.getByText('0 factures', { exact: true })).toBeVisible();
		await capture('invoices');
		await page.getByRole('button', { name: 'Autres actions' }).click();
		const name = 'Exporter le livre des recettes';
		await page.getByRole('menuitem', { name }).click();
		const dialog = page.getByRole('dialog', { name });
		await expect(dialog.getByRole('status')).toContainText('0 encaissement');
		await expect(dialog.getByRole('button', { name: 'Exporter en Excel' })).toBeDisabled();
		await capture('export');
		await dialog.getByRole('button', { name: 'Annuler' }).click();
		await page.goBack();
		await expect(invoices).toBeFocused();
	}
};

if (feature === 'preflight') {
	const volumes = execFileSync(
		'docker',
		['volume', 'ls', '-q', '--filter', `label=com.docker.compose.project=${stack.project}`],
		{ encoding: 'utf8' }
	);
	if (existsSync(stack.directory) || volumes.trim()) {
		throw Error(`${stack.project} already has local state. Use a fresh worktree.`);
	}
	console.log(stack.project, stack.url, stack.directory);
	process.exit(0);
}
if (!['doctor', 'seed-product'].includes(feature) && !Object.hasOwn(journeys, feature)) {
	throw Error('Choose preflight, doctor, seed-product, products, suppliers or accounting');
}
if (!isRunning(stack)) throw Error('Start this checkout with pnpm --dir web stack start');
const health = await fetch(stack.url + '/api/health', { signal: AbortSignal.timeout(5000) });
if (health.status !== 204) throw Error('Unexpected API health status ' + health.status);
const workshop = await fetch(stack.url + '/api/suppliers', { signal: AbortSignal.timeout(5000) });
if (!workshop.ok || !(await workshop.json()).total) throw Error('Expected the seeded workshop');
const git = (...args) => execFileSync('git', args, { cwd: CHECKOUT, encoding: 'utf8' }).trim();
const revision =
	git('rev-parse', '--short', 'HEAD') + (git('status', '--porcelain') ? '-dirty' : '');
console.log(revision, stack.url, stack.directory);
if (feature === 'doctor') process.exit(0);

// Only for a fresh, disposable stack. The shared demo seed omits the product's first version.
if (feature === 'seed-product') {
	const api = await request.newContext({ baseURL: stack.url, failOnStatusCode: true });
	try {
		const { records: products } = await (await api.get('/api/products')).json();
		const { records: environments } = await (await api.get('/api/environments')).json();
		expect(products).toMatchObject([{ name: 'Lampe Galet' }]);
		expect(environments).toMatchObject([{ name: 'Atelier' }]);
		const [product] = products;
		if (product.last_version_number === null) {
			await api.post(`/api/products/${product.id}/versions`, {
				data: { environment_id: environments[0].id, labour_time: '1800', reseller_divider: '2.2' }
			});
		}
		const saved = await (await api.get(`/api/products/${product.id}`)).json();
		expect(saved.current_version_id).toEqual(expect.any(Number));
		expect(saved.last_version_number).toBe(1);
	} finally {
		await api.dispose();
	}
	process.exit(0);
}

const output = mkdtempSync(join(tmpdir(), `acebau-${revision}-${feature}-`));
console.log(output);
const video = process.env.PLAYWRIGHT_EVIDENCE === 'true';
const browser = await chromium.launch({ slowMo: video ? 300 : 0 });
try {
	for (const viewport of [
		{ width: 1440, height: 900 },
		{ width: 390, height: 844 }
	]) {
		const context = await browser.newContext({
			baseURL: stack.url,
			locale: 'fr-FR',
			viewport,
			recordVideo: video ? { dir: output, size: viewport } : undefined
		});
		let recording;
		try {
			const page = await context.newPage();
			recording = page.video();
			page.setDefaultTimeout(15000);
			await journeys[feature](page, async (state) => {
				await page.evaluate(() => document.fonts.ready);
				await page.screenshot({
					path: join(output, `${viewport.width}-${state}.png`),
					animations: 'disabled'
				});
				// Leave the verified state on screen long enough to read in the clip.
				if (video) await page.waitForTimeout(900);
			});
		} finally {
			await context.close();
			if (recording) renameSync(await recording.path(), join(output, `${viewport.width}.webm`));
		}
		console.log(viewport.width, 'passed');
	}
} finally {
	await browser.close();
}
