import { expect, test } from '@playwright/test';
import { installReforgedMock, routeFixtureAudio } from './mock-tauri';
import {
	expectNoHorizontalOverflow,
	gotoDesktop,
	openFirstRecording,
	openLibrary,
	openSettings,
	railButton
} from './ui';

test.use({ viewport: { width: 390, height: 844 } });

test('390px shell keeps primary actions visible and never scrolls sideways', async ({ page }) => {
	await installReforgedMock(page, { locale: 'ru', theme: 'dark' });
	await routeFixtureAudio(page);
	await gotoDesktop(page);

	await expect(page.locator('.home-workspace')).toBeVisible();
	await expect(page.getByRole('button', { name: /Начать запись/ })).toBeVisible();
	await expect(page.locator('.rail-settings')).toBeVisible();
	// Every primary workspace must stay reachable on the compact bottom rail.
	for (const label of ['Новая расшифровка', 'История', 'Сравнение', 'Модели', 'Среда выполнения']) {
		await expect(page.locator('.app-rail .rail-nav').getByRole('button', { name: label, exact: true })).toBeVisible();
	}
	await expectNoHorizontalOverflow(page);

	await openLibrary(page, 'ru');
	await expect(page.getByRole('button', { name: /Открыть файл/ })).toBeVisible();
	await expectNoHorizontalOverflow(page);

	await openFirstRecording(page);
	await expect(page.locator('.document-head')).toBeVisible();
	await expect(page.locator('.document-player .play-control')).toBeVisible();
	await expectNoHorizontalOverflow(page);

	await openSettings(page);
	await expect(page.locator('.settings-workspace')).toBeVisible();
	await expect(page.locator('.settings-footer .btn.primary')).toBeVisible();
	await expect(page.locator('.settings-footer .btn.ghost')).toBeVisible();
	await expectNoHorizontalOverflow(page);

	await page.locator('.settings-footer .btn.ghost').click();
	await expect(page.locator('.settings-workspace')).toBeHidden();

	await railButton(page, 'compare', 'ru').click();
	await expect(page.locator('.compare-view')).toBeVisible();
	await expect(page.locator('.compare .report .run')).toHaveCount(2);
	await expectNoHorizontalOverflow(page);
});
