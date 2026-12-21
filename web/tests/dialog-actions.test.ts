import { expect, test } from './services.js';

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
