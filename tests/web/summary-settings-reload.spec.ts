import { expect, test } from '@playwright/test';
import { openSettings } from './reforged/legacy-ui';

test('saved summary settings survive an actual page reload', async ({ page }) => {
	await page.goto('/');
	await page.evaluate(() => localStorage.setItem('gigaam-summary-settings', JSON.stringify({
		source: 'ollama', endpoint: 'https://example.invalid/v1', model: 'api-model', ollama: 'saved-local-model', gguf: 'example.gguf'
	})));
	await page.reload();
	await openSettings(page);
	await expect(page.locator('summary[aria-label="Модель Ollama"]')).toContainText('saved-local-model');
	await page.reload();
	await openSettings(page);
	await expect(page.locator('summary[aria-label="Модель Ollama"]')).toContainText('saved-local-model');
});

test('API selection survives reload and does not require a stored browser key', async ({ page }) => {
	await page.goto('/');
	await page.evaluate(() => localStorage.setItem('gigaam-summary-settings', JSON.stringify({ source: 'api', endpoint: 'https://example.invalid/v1', model: 'saved-api-model', ollama: 'local', gguf: 'example.gguf' })));
	await page.reload();
	await openSettings(page);
	await expect(page.getByLabel('Адрес API')).toHaveValue('https://example.invalid/v1');
	await expect(page.locator('summary[aria-label="Модель API"]')).toContainText('saved-api-model');
	await expect(page.getByLabel('Ключ API')).toHaveValue('');
});

test('GGUF selection survives a page reload', async ({ page }) => {
	await page.goto('/');
	await page.evaluate(() => localStorage.setItem('gigaam-summary-settings', JSON.stringify({ source: 'gguf', endpoint: 'https://example.invalid/v1', model: '', ollama: 'local', gguf: 'example.gguf' })));
	await page.reload();
	await openSettings(page);
	await expect(page.getByLabel('Файл модели')).toHaveValue('example.gguf');
});
