import { expect, test } from '@playwright/test';

import type { components } from '../src/lib/api/schema.js';

const environments: components['schemas']['EnvironmentRecord'][] = Array.from(
	{ length: 15 },
	(_, index) => ({
		id: index + 1,
		name: `Lodge ${String(index + 1).padStart(2, '0')}`,
		electricity_price: '0.18',
		usage: '0.5',
		fixed_costs: '0',
		labour_rate: '15'
	})
);

for (const viewport of [
	{ width: 1200, height: 360 },
	{ width: 390, height: 440 }
]) {
	test.describe(`at ${viewport.width}px`, () => {
		test.use({ viewport });

		test('keeps the breadcrumb and save result in view while scrolling', async ({ page }) => {
			await page.route('**/api/settings', (route) => route.abort());
			await page.route('**/api/environments', (route) =>
				route.fulfill({ json: { records: environments, total: environments.length } })
			);
			await page.route(/\/api\/(machines|machine-models)(\?|$)/, (route) =>
				route.fulfill({ json: { records: [], total: 0 } })
			);
			let saved = environments[0];
			let rejectSave = false;
			await page.route('**/api/environments/1', (route) => {
				if (route.request().method() === 'PATCH') {
					if (rejectSave) return route.fulfill({ status: 503, json: { code: 'unavailable' } });
					const patch = route.request().postDataJSON() as components['schemas']['EnvironmentPatch'];
					saved = { ...saved, ...patch };
				}
				return route.fulfill({ json: saved });
			});

			const breadcrumb = page.getByRole('navigation', { name: "Fil d'Ariane" });
			const header = page.locator('header').filter({ has: breadcrumb });
			await page.goto('/machines?tab=environments');
			await page.getByRole('link', { name: 'Lodge 15' }).scrollIntoViewIfNeeded();
			expect(await page.evaluate(() => window.scrollY)).toBeGreaterThan(0);
			await expect(breadcrumb).toBeInViewport();

			await page.goto('/machines/environments/1');
			const rate = page.locator('#environment-labour-rate');
			await rate.evaluate((field) => field.scrollIntoView({ block: 'start' }));
			await rate.fill('22.5');
			await expect(rate).toBeFocused();
			expect(
				await rate.evaluate((field) => {
					const { x, y, width, height } = field.getBoundingClientRect();
					return document.elementFromPoint(x + width / 2, y + height / 2) === field;
				})
			).toBe(true);
			await rate.blur();
			expect(await page.evaluate(() => window.scrollY)).toBeGreaterThan(0);
			await expect(breadcrumb).toBeInViewport();
			await expect(header.getByLabel('Enregistré')).toBeInViewport();
			await expect(page.getByLabel('Enregistré')).toHaveCount(1);

			rejectSave = true;
			await rate.fill('25');
			await rate.blur();
			await expect(header.getByLabel("Échec de l'enregistrement")).toBeInViewport();
			const error = header.getByRole('alert');
			await expect(error).toHaveText(
				"L'API ne peut pas répondre pour l'instant ; réessayez plus tard."
			);
			await expect(error).toBeInViewport({ ratio: 1 });

			await page.getByRole('button', { name: 'HT/mois' }).press('Enter');
			await page.getByRole('menuitemradio', { name: 'HT/an' }).click();
			await page.emulateMedia({ media: 'print' });
			await expect(header).toBeHidden();
		});
	});
}
