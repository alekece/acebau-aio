import { created } from './seed.js';
import { test, expect } from './services.js';
import { servicesStack } from './services-setup.js';
import { inDatabase } from './stack.js';
import { capture, choose, filament, recipe, workshop } from './stock.js';

// Just after midnight in the workshop, still the previous date in a New York browser.
function dateMovements(workerIndex: number, daysAgo: string) {
	inDatabase(servicesStack, 'psql', [
		'--dbname=acebau_test_' + workerIndex,
		'--set=ON_ERROR_STOP=1',
		`--command=UPDATE stock_movements SET occurred_at =
       ((now() AT TIME ZONE 'Europe/Paris')::date - (${daysAgo})
       + TIME '00:15') AT TIME ZONE 'Europe/Paris'`
	]);
}

for (const viewport of [
	{ width: 1440, height: 900 },
	{ width: 390, height: 844 }
]) {
	test.describe('Stock trend at ' + viewport.width, () => {
		test.use({ viewport, hasTouch: viewport.width === 390, timezoneId: 'America/New_York' });

		test('inspects a daily balance, leaves earlier days unknown and counts only consumption for cover', async ({
			page,
			api
		}, info) => {
			const { id: environment_id } = await workshop(api, 'Atelier principal');
			const { id } = await filament(api, 'Solène', 'Noir', '#343336');
			const path = { kind: 'filament', id } as const;
			const query = { environment_id };
			for (const [operation, quantity] of [
				['count', '1000'],
				['receipt', '500'],
				['withdraw', '300'],
				['reserve', '200']
			] as const) {
				created(
					await api.POST('/api/stock/movements', {
						params: { query },
						body: {
							operation,
							lines: [{ reference: { ...path, filament_id: null }, quantity, unit: 'gram' }]
						}
					})
				);
			}

			dateMovements(
				info.workerIndex,
				"CASE operation WHEN 'count' THEN 6 WHEN 'receipt' THEN 4 WHEN 'withdraw' THEN 2 ELSE 1 END"
			);
			const summary = created(
				await api.GET('/api/stock/{kind}/{id}/trend', { params: { path, query } })
			);
			expect(summary.days).toHaveLength(30);
			expect(summary.days.at(-8)?.physical).toBeNull();
			expect(summary.days.slice(-7).map((d) => d.physical)).toEqual([
				'1000',
				'1000',
				'1500',
				'1500',
				'1200',
				'1200',
				'1200'
			]);
			await page.goto('/stock?tab=filaments');
			await page.getByRole('link', { name: /Noir/ }).press('Enter');
			const trend = page.getByRole('region', { name: 'Évolution du stock' });
			const history = page.getByRole('region', { name: 'Historique des mouvements' });
			const slider = trend.getByRole('slider', { name: 'Stock en fin de journée' });
			const period = trend.getByRole('combobox', { name: 'Période' });
			await expect(period).toHaveText('30 jours');
			await expect(slider).toHaveValue('29');
			await expect(slider).toHaveAttribute('aria-valuetext', /1\s?200\s*g/);
			await expect(trend.getByRole('definition')).toHaveText([
				/500\s*g/,
				/300\s*g/,
				/100\s*j/,
				/\d+ .+ \d{4}/
			]);
			const last = await trend.getByRole('definition').last().innerText();
			await expect(
				history.getByRole('row').filter({ hasText: 'Sortie' }).locator('time')
			).toContainText(last);
			await expect(history.getByRole('row').filter({ hasText: 'Réservation' })).toContainText(
				/200\s*g/
			);
			await capture(page, info, 'trend');
			await slider.scrollIntoViewIfNeeded();
			const month = (await slider.boundingBox())!;
			const fourthFromLast = month.x + month.width * (26.5 / 30);
			const middle = month.y + month.height / 2;
			if (viewport.width === 390) await page.touchscreen.tap(fourthFromLast, middle);
			else await page.mouse.click(fourthFromLast, middle);
			await expect(trend.locator('time')).toHaveAttribute('datetime', summary.days[26].date);
			await expect(slider).toHaveAttribute('aria-valuetext', /1\s?500\s*g/);
			await slider.press('Home');
			await expect(slider).toHaveAttribute('aria-valuetext', /Stock inconnu/);
			await expect(trend.locator('time')).toHaveAttribute('datetime', summary.days[0].date);
			await capture(page, info, 'trend-unknown');
			await slider.press('End');
			await slider.press('ArrowLeft');
			await slider.press('ArrowLeft');
			await slider.press('ArrowLeft');
			await expect(slider).toHaveAttribute('aria-valuetext', /1\s?500\s*g/);
			await slider.press('ArrowRight');
			await expect(slider).toHaveAttribute('aria-valuetext', /1\s?200\s*g/);
			await choose(page, 'Période', '7 jours');
			await expect(slider).toHaveValue('6');
			await slider.scrollIntoViewIfNeeded();
			const bounds = (await slider.boundingBox())!;
			const x = bounds.x + bounds.width / 2;
			const y = bounds.y + bounds.height / 2;
			if (viewport.width === 390) await page.touchscreen.tap(x, y);
			else await page.mouse.move(x, y);
			await expect(slider).toHaveValue('3');
			await expect(slider).toHaveAttribute('aria-valuetext', /1\s?500\s*g/);
			await capture(page, info, 'trend-week');
			for (const days of [365, 90]) {
				await choose(page, 'Période', days + ' jours');
				await expect(slider).toHaveValue(String(days - 1));
			}
			await expect(trend.getByRole('definition').nth(2)).toHaveText(/300\s*j/);
			await page.getByRole('spinbutton', { name: 'En stock' }).fill('900');
			await page.getByRole('spinbutton', { name: 'En stock' }).press('Tab');
			await expect(slider).toHaveAttribute('aria-valuetext', /900\s*g/);
			await expect(period).toHaveText('90 jours');
			await expect(trend.getByRole('definition').nth(2)).toHaveText(/210\s*j/);
			await expect(history.getByRole('row').filter({ hasText: 'Comptage' })).toHaveCount(2);
		});
	});
}

test('leaves a gap between days counted in pieces when the material was measured in metres', async ({
	page,
	api
}, info) => {
	const { id: environment_id } = await workshop(api, 'Atelier principal');
	const { id } = created(
		await api.POST('/api/materials', { body: { name: 'Cordon', unit: 'piece' } })
	);
	const path = { kind: 'material', id } as const;
	async function count(unit: 'piece' | 'metre', quantity: string) {
		created(
			await api.POST('/api/stock/{kind}/{id}/counts', {
				params: { path, query: { environment_id } },
				body: { unit, quantity }
			})
		);
	}
	await count('piece', '5');
	for (const [from, to, amount] of [
		['piece', 'metre', '10'],
		['metre', 'piece', '2']
	] as const) {
		await count(from, '0');
		created(
			await api.PATCH('/api/materials/{material_id}', {
				params: { path: { material_id: id } },
				body: { unit: to }
			})
		);
		await count(to, amount);
	}
	dateMovements(
		info.workerIndex,
		`CASE WHEN unit='piece' AND balance=5 THEN 2
             WHEN (unit='piece' AND balance=0) OR balance=10 THEN 1 ELSE 0 END`
	);
	await page.goto('/stock/materials/' + id + '?days=7');
	const trend = page.getByRole('region', { name: 'Évolution du stock' });
	const slider = trend.getByRole('slider');
	await expect(slider).toHaveAttribute('aria-valuetext', /2 u/);
	await slider.press('ArrowLeft');
	await expect(slider).toHaveAttribute('aria-valuetext', /Stock inconnu/);
	// Neither the line nor the shading may bridge the missing day.
	const shapes = trend.locator('svg[viewBox="0 0 7 100"] path');
	expect(
		await shapes.evaluateAll((paths) =>
			paths.map((path) => {
				const { x, width } = (path as SVGPathElement).getBBox();
				return [x, width];
			})
		)
	).toEqual([
		[4, 1],
		[4, 1],
		[6, 1],
		[6, 1]
	]);
	await capture(page, info, 'trend-unit-gap');
	await slider.press('ArrowLeft');
	await expect(slider).toHaveAttribute('aria-valuetext', /5 u/);
});

test('updates the last sale on the finished variant without a days-of-cover estimate', async ({
	page,
	api
}, info) => {
	const { id: environment_id } = await workshop(api, 'Atelier principal');
	const { variants } = await recipe(api, environment_id);
	const id = variants[0].id;
	const query = { environment_id };
	created(
		await api.POST('/api/stock/{kind}/{id}/counts', {
			params: { path: { kind: 'product_variant', id }, query },
			body: { unit: 'piece', quantity: '4' }
		})
	);
	created(
		await api.POST('/api/stock/defects', {
			params: { query },
			body: { variant_id: id, description: 'Rayure', severity: 'minor' }
		})
	);
	await page.goto('/stock/products/' + id + '?days=7');
	const trend = page.getByRole('region', { name: 'Évolution du stock' });
	await expect(trend.getByRole('combobox')).toHaveText('7 jours');
	await expect(trend.getByText('Autonomie')).toHaveCount(0);
	await expect(trend.getByText('Dernière vente')).toBeVisible();
	await expect(trend.getByRole('definition').last()).toHaveText('—');
	await page.getByRole('button', { name: 'Marquer comme vendu' }).click();
	await page.getByRole('alertdialog').getByRole('button', { name: 'Marquer comme vendu' }).click();
	await expect(trend.getByRole('slider')).toHaveAttribute('aria-valuetext', /3 u/);
	await expect(trend.getByRole('definition')).toHaveText(['0 u', '1 u', /\d+ .+ \d{4}/]);
	await capture(page, info, 'trend-sale');
});

test('distinguishes no count, zero stock and no consumption across workshops', async ({
	page,
	api
}) => {
	const main = await workshop(api, 'Atelier principal');
	const other = await workshop(api, 'Annexe');
	const { id } = created(
		await api.POST('/api/materials', { body: { name: 'Étui', kind: 'packaging', unit: 'piece' } })
	);
	created(
		await api.POST('/api/stock/{kind}/{id}/counts', {
			params: { path: { kind: 'material', id }, query: { environment_id: main.id } },
			body: { unit: 'piece', quantity: '0' }
		})
	);
	const chart = page.getByRole('region', { name: 'Évolution du stock' });
	const slider = chart.getByRole('slider');
	await page.goto('/stock/materials/' + id + '?environment=' + other.id);
	await expect(slider).toHaveAttribute('aria-valuetext', /À compter/);
	await expect(chart.getByRole('definition')).toHaveText(['0 u', '0 u', '—', '—']);
	await page.goto('/stock/materials/' + id + '?environment=' + main.id);
	await expect(slider).toHaveAttribute('aria-valuetext', /0 u/);
	await expect(chart.getByRole('definition')).toHaveText(['0 u', '0 u', '—', '—']);
});
