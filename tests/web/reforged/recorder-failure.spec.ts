import { expect, test, type Page } from '@playwright/test';
import { installReforgedMock } from './mock-tauri';
import { calls, gotoDesktop, live } from './ui';

/**
 * End-to-end proof that a native live-capture failure stays on screen.
 *
 * The mock models the real IPC sequence: recording starts healthy, a capture
 * error is reported by a live_status poll, the UI auto-stops, and the native
 * backend settles (live_finalizing false, no more error in live_status).
 * A transient toast would vanish with the status change; the recorder failure
 * banner must not.
 */
const FAILURE = 'NotReadableError: audio capture device was unplugged';

async function startNativeRecording(page: Page): Promise<void> {
	// Open the capture console only when it is not already open (a previous
	// recording attempt leaves it open after auto-stop).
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
	// Healthy recording: the live strip is up and the recorder is still running.
	await expect(page.locator('.live-strip')).toBeVisible();
	await expect(page.locator('.recorder-failure')).toHaveCount(0);
}

test.beforeEach(async ({ page }) => {
	await page.setViewportSize({ width: 1440, height: 1000 });
	await installReforgedMock(page, { locale: 'en', theme: 'dark' });
	await gotoDesktop(page);
	await live.reset(page);
});

test('native capture failure persists as a dismissible banner after auto-stop', async ({ page }) => {
	await startNativeRecording(page);

	// A native failure surfaces on the next live_status poll (250 ms tick).
	await live.fail(page, FAILURE);
	const banner = page.locator('.recorder-failure');
	await expect(banner).toBeVisible({ timeout: 10_000 });
	await expect(banner.locator('#recorder-failure-title')).toHaveText('Recording error');
	await expect(banner.locator('.recorder-failure-message')).toHaveText(FAILURE);
	await expect(banner).toContainText('Capture was interrupted. Check history for available audio.');

	// The UI auto-stopped the native recorder without user action.
	await expect.poll(async () => (await live.snapshot(page)).stopCalls).toBeGreaterThan(0);
	await expect(page.locator('.live-strip')).toHaveCount(0);

	// The native side clears its error and finishes finalizing. Poll several
	// times so a banner tied to status/toast state would disappear here.
	await live.settle(page);
	for (let tick = 0; tick < 3; tick += 1) {
		await page.waitForTimeout(600);
		await expect(banner).toBeVisible();
		await expect(banner.locator('.recorder-failure-message')).toHaveText(FAILURE);
	}
	expect((await live.snapshot(page)).failure).toBeNull();
	// live_status polling stops once recording is false; live_finalizing keeps
	// ticking while the native side settles. Prove status polling continued
	// even though the recorder already auto-stopped.
	await expect.poll(async () => (await calls(page)).filter((call) => call.cmd === 'live_finalizing').length).toBeGreaterThan(2);

	// Technical detail is available and the copy action produces a real report.
	const details = banner.locator('details.technical-details');
	await expect(details.locator('summary')).toHaveText('Technical details');
	await details.locator('summary').click();
	await expect(details.locator('.recorder-failure-detail')).toContainText(FAILURE);
	await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
	await banner.getByRole('button', { name: 'Copy details' }).click();
	await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toContain('Voxsten recording failure');
	await expect.poll(() => page.evaluate(() => navigator.clipboard.readText())).toContain(FAILURE);

	// Switching locale re-renders the shell; the failure must remain visible.
	await page.getByRole('button', { name: 'Change language' }).click();
	await expect(page.locator('html')).toHaveAttribute('lang', 'ru');
	await expect(banner).toBeVisible();
	await expect(banner.locator('#recorder-failure-title')).toHaveText('Ошибка записи');
	await expect(banner.locator('.recorder-failure-message')).toHaveText(FAILURE);

	// Only an explicit dismissal removes it, and it stays dismissed.
	await banner.getByRole('button', { name: 'Закрыть' }).click();
	await expect(banner).toHaveCount(0);
	await page.waitForTimeout(800);
	await expect(banner).toHaveCount(0);
});

test('a new native failure reappears after the previous one was dismissed', async ({ page }) => {
	await startNativeRecording(page);

	await live.fail(page, 'first capture failure');
	const banner = page.locator('.recorder-failure');
	await expect(banner).toBeVisible({ timeout: 10_000 });
	await expect(banner.locator('.recorder-failure-message')).toHaveText('first capture failure');
	await live.settle(page);
	await banner.getByRole('button', { name: 'Dismiss' }).click();
	await expect(banner).toHaveCount(0);

	// A genuinely newer failure must be allowed to surface again.
	const callsBeforeSecondStart = (await calls(page)).filter((call) => call.cmd === 'start_live').length;
	await live.reset(page);
	await startNativeRecording(page);
	expect((await calls(page)).filter((call) => call.cmd === 'start_live').length).toBeGreaterThan(callsBeforeSecondStart);
	await live.fail(page, 'second capture failure');
	await expect(banner).toBeVisible({ timeout: 10_000 });
	await expect(banner.locator('.recorder-failure-message')).toHaveText('second capture failure');
	await live.settle(page);
	await page.waitForTimeout(800);
	await expect(banner).toBeVisible();
});
