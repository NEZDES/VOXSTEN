import { expect, test } from '@playwright/test';
import { installReforgedMock, routeFixtureAudio, type Locale } from './mock-tauri';
import {
	gotoDesktop,
	openCompare,
	openFirstRecording,
	openLibrary,
	openSettings,
	openSettingsSection,
	settle,
	screenshot,
	stabilize,
	type Theme
} from './ui';

const combos: Array<{ theme: Theme; locale: Locale }> = [
	{ theme: 'dark', locale: 'ru' },
	{ theme: 'dark', locale: 'en' },
	{ theme: 'light', locale: 'ru' },
	{ theme: 'light', locale: 'en' }
];

for (const { theme, locale } of combos) {
	test(`showcase ${theme}/${locale}`, async ({ page }) => {
		test.setTimeout(120_000);
		await page.setViewportSize({ width: 1440, height: 1000 });
		await stabilize(page);
		await installReforgedMock(page, { theme, locale });
		await routeFixtureAudio(page);
		await gotoDesktop(page);
		await expect(page.locator('.recent-item')).toHaveCount(3);
		await settle(page);
		await screenshot(page, theme, locale, '01-home.png');

		await openLibrary(page, locale);
		await settle(page);
		await screenshot(page, theme, locale, '02-history.png');

		await openFirstRecording(page);
		await expect(page.locator('.document-player')).toBeVisible();
		await settle(page);
		await screenshot(page, theme, locale, '03-transcript.png');

		await openCompare(page, locale);
		await settle(page);
		await screenshot(page, theme, locale, '04-compare.png');

		await openSettingsSection(page, 'appearance', locale);
		await settle(page);
		await screenshot(page, theme, locale, '05-settings-appearance.png');

		await openSettingsSection(page, 'recognition', locale);
		await settle(page);
		await screenshot(page, theme, locale, '06-settings-recognition.png');

		await openSettingsSection(page, 'runtime', locale);
		await settle(page);
		await screenshot(page, theme, locale, '07-settings-runtime.png');

		// Close settings so the final state is the real shell, not an overlay.
		await page.locator('.settings-workspace .icon-btn').click();
		await expect(page.locator('.settings-workspace')).toBeHidden();
	});
}
