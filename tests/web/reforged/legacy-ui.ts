import type { Page } from '@playwright/test';

export const openSettings = async (page: Page, section = 'Саммаризация') => {
	await page.getByRole('button', { name: /Настройки|Settings/ }).click();
	await page.getByRole('button', { name: section, exact: true }).click();
};

export const openLibraryTree = async (page: Page) => {
	await page.getByRole('button', { name: 'История', exact: true }).click();
	const manage = page.getByRole('button', { name: /Управление папками|Manage folders/ });
	if (await manage.count()) await manage.click();
	await page.getByRole('tree', { name: /Записи и папки|Recordings and folders/ }).waitFor();
};
