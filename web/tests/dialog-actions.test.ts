import { created } from './seed.js';
import { expect, test } from './services.js';

test('highlights delete icons only on hover or keyboard focus', async ({ page, api }) => {
	created(await api.POST('/api/materials', { body: { name: 'Douille E14', unit: 'piece' } }));
	await page.goto('/components?tab=materials');
	const panel = page.getByRole('tabpanel');
	const duplicate = panel.getByRole('button', { name: 'Dupliquer' });
	const remove = panel.getByRole('button', { name: 'Supprimer' });
	const icon = remove.locator('svg');
	const muted = await duplicate.evaluate((button) => getComputedStyle(button).color);
	await expect(icon).toHaveCSS('color', muted);

	await page.setViewportSize({ width: 390, height: 844 });
	await panel.getByRole('button', { name: 'Actions' }).click();
	const item = page.getByRole('menuitem', { name: 'Supprimer' });
	const red = await item.evaluate((element) => getComputedStyle(element).color);
	expect(red).not.toBe(muted);
	await expect(item.locator('svg')).toHaveCSS('color', muted);
	await item.hover();
	await expect(item.locator('svg')).toHaveCSS('color', red);
	await page.keyboard.press('Escape');

	await page.setViewportSize({ width: 1280, height: 800 });
	await remove.hover();
	await expect(icon).toHaveCSS('color', red);
	await page.mouse.move(0, 0);
	await expect(icon).toHaveCSS('color', muted);
	await duplicate.press('Tab');
	await expect(remove).toBeFocused();
	await expect(icon).toHaveCSS('color', red);
});

for (const height of [900, 768]) {
	test(`fits component duplication forms at 1440 × ${height}`, async ({ page, api }) => {
		await page.setViewportSize({ width: 1440, height });
		created(await api.POST('/api/printed-pieces', { body: { reference: 'ORBIT-TIGE' } }));
		created(await api.POST('/api/materials', { body: { name: 'Douille E14', unit: 'piece' } }));
		created(
			await api.POST('/api/filaments', {
				body: {
					brand: 'Marque Alpha',
					kind: { name: 'PLA Matte' },
					colour: 'Café',
					shade: '#6f4e37'
				}
			})
		);

		for (const tab of ['pieces', 'materials', 'filaments']) {
			await test.step(tab, async () => {
				await page.goto(`/components?tab=${tab}`);
				await page.getByRole('tabpanel').getByRole('button', { name: 'Dupliquer' }).click();

				const dialog = page.getByRole('dialog', { name: 'Dupliquer' });
				const body = dialog.locator('[data-slot=dialog-body]');
				expect.soft(await body.evaluate((el) => el.scrollHeight - el.clientHeight)).toBe(0);
				await expect(dialog.getByRole('button', { name: 'Créer' })).toBeInViewport({ ratio: 1 });
				await dialog.getByRole('button', { name: 'Annuler' }).click();
			});
		}
	});
}

test('keeps supplier actions visible while keyboard and pointer scroll the fields', async ({
	page
}) => {
	await page.setViewportSize({ width: 1280, height: 560 });
	await page.goto('/components?tab=suppliers');
	const trigger = page.getByRole('button', { name: 'Nouveau fournisseur' });
	await trigger.focus();
	await page.keyboard.press('Enter');

	const dialog = page.getByRole('dialog', { name: 'Nouveau fournisseur' });
	const name = dialog.locator('#supplier-name');
	const note = dialog.locator('#supplier-note');
	const cancel = dialog.getByRole('button', { name: 'Annuler' });
	const create = dialog.getByRole('button', { name: 'Créer' });
	await expect(name).toBeFocused();
	await expect(cancel).toBeInViewport({ ratio: 1 });
	await expect(create).toBeInViewport({ ratio: 1 });

	for (const field of ['site', 'email', 'phone', 'note']) {
		await page.keyboard.press('Tab');
		await expect(dialog.locator(`#supplier-${field}`)).toBeFocused();
	}

	await expect(note).toBeInViewport({ ratio: 1 });
	await expect(cancel).toBeInViewport({ ratio: 1 });
	await expect(create).toBeInViewport({ ratio: 1 });

	await note.hover();
	await page.mouse.wheel(0, -600);
	await expect(name).toBeInViewport({ ratio: 1 });
	await expect(cancel).toBeInViewport({ ratio: 1 });
	await expect(create).toBeInViewport({ ratio: 1 });

	await page.keyboard.press('Escape');
	await expect(dialog).toHaveCount(0);
	await expect(trigger).toBeFocused();
});

test('keeps product actions visible while tabbing through the wider form', async ({ page }) => {
	await page.setViewportSize({ width: 1280, height: 420 });
	await page.goto('/products');
	const trigger = page.getByRole('button', { name: 'Nouveau produit' });
	await trigger.focus();
	await page.keyboard.press('Enter');

	const dialog = page.getByRole('dialog', { name: 'Nouveau produit' });
	const description = dialog.locator('#product-description');
	const cancel = dialog.getByRole('button', { name: 'Annuler' });
	const create = dialog.getByRole('button', { name: 'Créer' });
	await expect(cancel).toBeInViewport({ ratio: 1 });
	await expect(create).toBeInViewport({ ratio: 1 });

	for (let tab = 0; tab < 20; tab++) {
		await page.keyboard.press('Tab');
		if (await description.evaluate((field) => field === document.activeElement)) break;
	}

	await expect(description).toBeFocused();
	await expect(description).toBeInViewport();
	await expect(cancel).toBeInViewport({ ratio: 1 });
	await expect(create).toBeInViewport({ ratio: 1 });

	await dialog.locator('[data-slot=dialog-body]').hover();
	await page.mouse.wheel(0, 600);
	await expect(description).toBeInViewport({ ratio: 1 });
	await expect(cancel).toBeInViewport({ ratio: 1 });
	await expect(create).toBeInViewport({ ratio: 1 });

	await page.keyboard.press('Escape');
	await expect(dialog).toHaveCount(0);
	await expect(trigger).toBeFocused();
});
