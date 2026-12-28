import { expect, test } from './services.js';

for (const viewport of [
	{ width: 1440, height: 900 },
	{ width: 390, height: 844 }
]) {
	for (const theme of ['light', 'dark'] as const) {
		test(`keeps the active sidebar link neutral in ${theme} at ${viewport.width}px`, async ({
			page
		}, testInfo) => {
			await page.setViewportSize(viewport);
			await page.emulateMedia({ colorScheme: theme });
			await page.goto('/invoices');
			await expect(page.locator('html')).toHaveClass(theme === 'dark' ? /dark/ : /^(?!.*dark)/);
			const openMenu = async () => {
				if (viewport.width === 390)
					await page.getByRole('button', { name: 'Afficher ou masquer le menu' }).click();
			};
			await openMenu();
			const sidebar = page.locator('[data-sidebar="menu-button"]');
			const invoices = sidebar.filter({ hasText: 'Factures' });
			const bank = sidebar.filter({ hasText: 'Banque' });
			const declarations = sidebar.filter({ hasText: 'Déclarations' });
			const files = sidebar.filter({ hasText: 'Fichiers' });
			const color = (link: typeof invoices, part: 'label' | 'icon' | 'background') =>
				link.evaluate((element, part) => {
					const target =
						part === 'label'
							? element.querySelector('span')!
							: part === 'icon'
								? element.querySelector('svg')!
								: element;
					const style = getComputedStyle(target);
					return part === 'background' ? style.backgroundColor : style.color;
				}, part);
			await expect(invoices).toHaveAttribute('data-active', 'true');
			const foreground = await color(files, 'label');
			const tint = await color(invoices, 'background');
			expect(tint).not.toBe(await color(files, 'background'));
			for (const part of ['label', 'icon'] as const)
				expect(await color(invoices, part)).toBe(foreground);
			await invoices.hover();
			for (const part of ['label', 'icon'] as const)
				expect(await color(invoices, part)).toBe(foreground);
			expect(await color(invoices, 'background')).toBe(tint);
			if (testInfo.project.use.screenshot === 'on')
				await page.screenshot({
					path: testInfo.outputPath(`invoices-${theme}-${viewport.width}.png`)
				});
			await invoices.focus();
			await page.keyboard.press('Tab');
			await expect(bank).toBeFocused();
			await page.keyboard.press('Enter');
			await expect(page).toHaveURL(/\/bank/);
			if (viewport.width === 390 && !(await bank.isVisible())) await openMenu();
			await expect(bank).toHaveAttribute('data-active', 'true');
			await expect(invoices).toHaveAttribute('data-active', 'false');
			expect(await color(bank, 'background')).toBe(tint);
			for (const part of ['label', 'icon'] as const)
				expect(await color(bank, part)).toBe(foreground);
			await bank.focus();
			await page.keyboard.press('Tab');
			await expect(declarations).toBeFocused();
			await page.keyboard.press('Tab');
			await expect(files).toBeFocused();
			expect(await files.evaluate((element) => getComputedStyle(element).boxShadow)).not.toBe(
				'none'
			);
			await page.keyboard.press('Enter');
			await expect(page).toHaveURL(/\/files/);
			if (viewport.width === 390 && !(await files.isVisible())) await openMenu();
			await expect(files).toHaveAttribute('data-active', 'true');
			await expect(invoices).toHaveAttribute('data-active', 'false');
			await expect(bank).toHaveAttribute('data-active', 'false');
			expect(await color(files, 'background')).toBe(tint);
			for (const part of ['label', 'icon'] as const)
				expect(await color(files, part)).toBe(foreground);
			if (testInfo.project.use.screenshot === 'on')
				await page.screenshot({
					path: testInfo.outputPath(`files-${theme}-${viewport.width}.png`)
				});
		});
	}
}
