import { expect, test, type Page } from '@playwright/test';
import { installReforgedMock } from './mock-tauri';
import { calls, gotoDesktop, live } from './ui';

/**
 * Regression: model-status polling is independent of capture finalization.
 *
 * The desktop live poll used to await `model_status` before `live_finalizing`
 * and `live_status`. A failed or hung model-status call therefore skipped the
 * finalization poll, leaving `finalizing` stuck true after the native recorder
 * had settled. That stale flag disabled the Record button and blocked a second
 * capture. These tests force model-status to fail or hang right after stop and
 * prove finalization still clears and a second native start succeeds, while the
 * true-finalizing start guard still holds.
 */

async function startNativeRecording(page: Page): Promise<void> {
	const recordPanel = page.locator('#workstation-capture');
	if (await recordPanel.count() === 0) {
		await page.getByRole('button', { name: 'Record', exact: true }).click();
	}
	// The shell starts with model.installed=false; the desktop poll switches it
	// to true on the first tick. Starting before that tick sends download_model
	// instead of start_live.
	await expect.poll(async () => (await calls(page)).some((call) => call.cmd === 'model_status')).toBe(true);
	await expect(page.locator('.model-banner')).toHaveCount(0);
	const panel = page.getByRole('region', { name: 'Capture controls' });
	await panel.locator('.record-action').click();
	await expect.poll(async () => (await calls(page)).some((call) => call.cmd === 'start_live')).toBe(true);
	await expect.poll(async () => (await live.snapshot(page)).started).toBe(true);
	await expect(page.locator('.live-strip')).toBeVisible();
}

test.beforeEach(async ({ page }) => {
	await page.setViewportSize({ width: 1440, height: 1000 });
	await installReforgedMock(page, { locale: 'en', theme: 'dark' });
	await gotoDesktop(page);
	await live.reset(page);
});

for (const mode of ['fail', 'hang'] as const) {
	test(`model_status ${mode} cannot starve finalization clearing or block a second native start`, async ({ page }) => {
		await startNativeRecording(page);
		const panel = page.getByRole('region', { name: 'Capture controls' });

		// Stop: finalization begins and the native side still reports finalizing.
		await panel.locator('.transport button.ghost').last().click();
		await expect.poll(async () => (await live.snapshot(page)).stopCalls).toBeGreaterThan(0);
		await expect(page.getByText('Finalizing archive…')).toBeVisible();

		// True finalizing keeps the start guard closed: Record is disabled and no
		// new start_live is issued while the native recorder is still settling.
		const startCallsBefore = (await calls(page)).filter((call) => call.cmd === 'start_live').length;
		await expect(panel.locator('.record-action')).toBeDisabled();
		expect((await calls(page)).filter((call) => call.cmd === 'start_live').length).toBe(startCallsBefore);

		// Model status now fails or hangs; only live_finalizing can clear the flag.
		await live.modelStatus(page, mode);
		await live.settle(page);

		// Finalization clears because live_finalizing is polled independently.
		await expect(page.getByText('Ready to record')).toBeVisible({ timeout: 10_000 });
		await expect(panel.locator('.record-action')).toBeEnabled();

		// A second native start must be possible.
		await panel.locator('.record-action').click();
		await expect.poll(async () => (await calls(page)).filter((call) => call.cmd === 'start_live').length).toBeGreaterThan(startCallsBefore);
		await expect.poll(async () => (await live.snapshot(page)).started).toBe(true);
		await expect(page.locator('.live-strip')).toBeVisible();
	});
}
