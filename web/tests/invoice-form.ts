import type { Page } from '@playwright/test';
import { expect } from './services.js';

// The list offers an identically named preview while the detail page is loading.
export function originalButton(page: Page, reference: string) {
	return page
		.getByRole('region', { name: 'Original de la facture', exact: true })
		.getByRole('button', { name: `Voir la facture ${reference}`, exact: true });
}

export async function chooseInvoiceTerm(page: Page, label: string, value: string) {
	const input = page.getByRole('combobox', { name: label, exact: true });
	await input.click();
	await page.getByPlaceholder('Rechercher…').last().fill(value);
	await page
		.getByRole('option', { name: new RegExp('^(' + value + '|Créer « ' + value + ' »)$') })
		.click();
	await expect(input).toHaveText(value);
}
export async function openManualInvoice(page: Page) {
	await page.getByRole('button', { name: 'Autres actions' }).click();
	await page.getByRole('menuitem', { name: 'Saisir une facture' }).click();
	return page.getByRole('dialog', { name: 'Saisir une facture' });
}
export async function openPayment(page: Page) {
	await page.getByRole('button', { name: 'Encaisser', exact: true }).click();
	const form = page.getByRole('dialog', { name: 'Encaisser la facture' });
	await expect(form).toBeVisible();
	return form;
}
export async function paymentOption(page: Page, option: 'partial' | 'link') {
	await page.getByRole('dialog').getByRole('button', { name: 'Autres actions' }).click();
	if (option === 'partial')
		await page.getByRole('menuitemcheckbox', { name: 'Encaissement partiel' }).click();
	else await page.getByRole('menuitem', { name: 'Associer un encaissement existant' }).click();
}
