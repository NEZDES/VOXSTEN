import { expect, test } from '@playwright/test';
import { installReforgedMock } from './mock-tauri';
import { calls, gotoDesktop } from './ui';

test('capture format survives reload before the first recording and reaches native start', async ({ page }) => {
	await installReforgedMock(page, { locale: 'en', theme: 'dark' });
	await gotoDesktop(page);
	const panel = page.getByRole('region', { name: 'Capture controls' });
	const format = panel.locator('summary[aria-label="Recording format"]');
	await page.getByRole('button', { name: 'Record', exact: true }).click();
	await format.click();
	await panel.getByRole('button', { name: 'MP3', exact: true }).click();
	await expect(format).toHaveText('MP3');
	await page.reload();
	await expect(page.locator('.app-rail')).toBeVisible();
	await page.getByRole('button', { name: 'Record', exact: true }).click();
	await expect(format).toHaveText('MP3');
	// The native start is gated on the installed-model status after reload.
	await expect.poll(async () => (await calls(page)).some(call => call.cmd === 'model_status')).toBe(true);
	await expect(page.locator('.model-banner')).toHaveCount(0);
	await panel.locator('.record-action').click();
	await expect.poll(async () => (await calls(page)).findLast(call => call.cmd === 'start_live')).toMatchObject({ args: { archiveFormat: 'mp3' } });
});
