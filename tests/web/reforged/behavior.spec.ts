import { expect, test } from '@playwright/test';
import { installReforgedMock, routeFixtureAudio } from './mock-tauri';
import {
	calls,
	gotoDesktop,
	openFirstRecording,
	openLibrary,
	openSettings,
	openSettingsSection,
	resetCalls,
	settle,
	unknownCommands
} from './ui';

test.beforeEach(async ({ page }) => {
	await page.setViewportSize({ width: 1440, height: 1000 });
});

test('locale and theme survive a full reload', async ({ page }) => {
	await installReforgedMock(page, { locale: 'ru', theme: 'dark' });
	await gotoDesktop(page);
	await expect(page.locator('html')).toHaveAttribute('lang', 'ru');
	await expect(page.locator('body')).toHaveAttribute('data-theme', 'dark');
	await expect(page.locator('.rail-nav button').first()).toContainText('Новая расшифровка');

	await page.getByRole('button', { name: 'Сменить язык' }).click();
	await expect(page.locator('html')).toHaveAttribute('lang', 'en');
	await expect(page.locator('.rail-nav button').first()).toContainText('New transcript');
	expect(await page.evaluate(() => localStorage.getItem('voxsten-locale'))).toBe('en');

	await page.locator('.theme-action').click();
	await expect(page.locator('body')).toHaveAttribute('data-theme', 'light');
	expect(await page.evaluate(() => localStorage.getItem('theme'))).toBe('light');

	await page.reload();
	await expect(page.locator('.app-rail')).toBeVisible();
	await expect(page.locator('html')).toHaveAttribute('lang', 'en');
	await expect(page.locator('body')).toHaveAttribute('data-theme', 'light');
	await expect(page.locator('.rail-nav button').first()).toContainText('New transcript');
	expect(await page.evaluate(() => localStorage.getItem('voxsten-locale'))).toBe('en');
	expect(await page.evaluate(() => localStorage.getItem('theme'))).toBe('light');

	await page.getByRole('button', { name: 'Change language' }).click();
	await expect(page.locator('html')).toHaveAttribute('lang', 'ru');
	await expect(page.locator('body')).toHaveAttribute('data-theme', 'light');
});

test('transcript edit persists through the mocked desktop callback', async ({ page }) => {
	await installReforgedMock(page, { locale: 'ru', theme: 'dark', sentenceView: false });
	await gotoDesktop(page);
	await openLibrary(page, 'ru');
	await openFirstRecording(page);
	await resetCalls(page);

	const segment = page.locator('.transcript .segment').first();
	const textWidth = await segment.locator('.seg-body').evaluate((element) => element.getBoundingClientRect().width);
	const rowWidth = await segment.evaluate((element) => element.getBoundingClientRect().width);
	expect(textWidth).toBeGreaterThan(rowWidth * 0.65);
	await expect(segment.locator('.seg-text')).toContainText('памятью продукта');
	await segment.locator('.seg-text').click();
	const editor = segment.locator('textarea');
	await expect(editor).toBeVisible();
	const edited = 'Мы называем это памятью продукта — и проверяем, приходит ли она вовремя.';
	await editor.fill(edited);
	await segment.locator('.edit-actions button.primary').click();

	await expect(segment.locator('.seg-text')).toHaveText(edited);
	const recorded = await calls(page);
	const editCall = recorded.find((entry) => entry.cmd === 'update_segment_text');
	expect(editCall, 'update_segment_text must be invoked by the desktop route').toBeTruthy();
	expect(editCall!.args).toMatchObject({
		transcriptionId: 'research-product-memory',
		index: 0,
		text: edited
	});
	expect(await unknownCommands(page)).toEqual([]);

	await page.reload();
	await expect(page.locator('.app-rail')).toBeVisible();
	await openLibrary(page, 'ru');
	await openFirstRecording(page);
	await expect(page.locator('.transcript .segment').first().locator('.seg-text')).toHaveText(edited);
});

test('custom player loads the mocked asset URL, plays and seeks', async ({ page }) => {
	await installReforgedMock(page, { locale: 'en', theme: 'dark' });
	await routeFixtureAudio(page);
	await gotoDesktop(page);
	await openLibrary(page, 'en');
	await openFirstRecording(page);

	const audio = page.locator('.document-head audio');
	await expect.poll(() => audio.evaluate((element: HTMLAudioElement) => element.duration), { timeout: 10_000 }).toBeGreaterThan(2);
	await expect(page.locator('.document-player .total')).toHaveText('00:02');

	await page.locator('.play-control').click();
	await expect.poll(() => audio.evaluate((element: HTMLAudioElement) => element.paused)).toBe(false);

	await page.locator('.seek-slider').evaluate((element: HTMLInputElement) => {
		element.value = '1.4';
		element.dispatchEvent(new Event('input', { bubbles: true }));
	});
	await expect.poll(() => audio.evaluate((element: HTMLAudioElement) => element.currentTime)).toBeGreaterThan(1.2);
	await expect(page.locator('.document-player .elapsed')).toHaveText('00:01');
	await expect(page.locator('.document-player .player-error')).toHaveCount(0);
});

test('export uses the mocked save dialog and save_export command', async ({ page }) => {
	await installReforgedMock(page, { locale: 'en', theme: 'dark' });
	await gotoDesktop(page);
	await openLibrary(page, 'en');
	await openFirstRecording(page);
	await resetCalls(page);

	await page.locator('summary[aria-label="Export"]').click();
	await page.getByRole('button', { name: 'To file' }).click();

	await expect.poll(async () => (await calls(page)).some((entry) => entry.cmd === 'save_export')).toBe(true);
	const recorded = await calls(page);
	const exportCall = recorded.find((entry) => entry.cmd === 'save_export');
	expect(exportCall!.args).toMatchObject({ id: 'research-product-memory', format: 'txt' });
	expect(String(exportCall!.args.path)).toContain('/mock/exports/');
	expect(await unknownCommands(page)).toEqual([]);
});

test('audio export passes the chosen codec and save path to the desktop', async ({ page }) => {
	await installReforgedMock(page, { locale: 'en', theme: 'dark' });
	await routeFixtureAudio(page);
	await gotoDesktop(page);
	await openLibrary(page, 'en');
	await openFirstRecording(page);
	await resetCalls(page);
	await page.locator('summary[aria-label="Export audio"]').click();
	await page.getByRole('button', { name: 'Ogg/Opus', exact: true }).click();
	await expect.poll(async () => (await calls(page)).find(entry => entry.cmd === 'export_session_audio')?.args).toMatchObject({
		id: 'research-product-memory', format: 'ogg', path: expect.stringMatching(/^\/mock\/exports\/.*\.ogg$/)
	});
	await expect(page.getByText('Audio exported', { exact: true })).toBeVisible();
});

test('settings navigate, save and cancel without leaking a second UI', async ({ page }) => {
	await installReforgedMock(page, { locale: 'ru', theme: 'dark' });
	await gotoDesktop(page);
	await openSettingsSection(page, 'appearance', 'ru');
	await expect(page.locator('.settings-workspace')).toHaveCount(1);

	await expect(page.locator('.settings-workspace .rail-item').filter({ hasText: 'Модели распознавания' })).toHaveCount(0);
	await expect(page.locator('.settings-workspace .rail-item').filter({ hasText: 'Среда выполнения' })).toHaveCount(0);
	await page.locator('.settings-workspace .rail-item').filter({ hasText: 'Запись и поведение' }).click();
	await expect(page.locator('.settings-heading h2')).toHaveText('Запись и поведение');
	await page.locator('.app-rail .rail-nav').getByRole('button', { name: 'Модели', exact: true }).click();
	await expect(page.locator('.settings-heading h2')).toHaveText('Модели распознавания');
	await expect(page.locator('.settings-workspace.standalone .settings-rail')).toHaveCount(0);
	await page.locator('.app-rail .rail-nav').getByRole('button', { name: 'Среда выполнения', exact: true }).click();
	await expect(page.locator('.settings-heading h2')).toHaveText('Среда выполнения');
	await expect(page.locator('.settings-workspace.standalone .settings-rail')).toHaveCount(0);
	await expect(page.locator('.settings-footer .btn.primary')).toBeVisible();
	await expect(page.locator('.settings-footer .btn.ghost')).toBeVisible();

	await resetCalls(page);
	await page.locator('.settings-footer .btn.primary').click();
	await expect(page.locator('.settings-workspace')).toBeHidden();
	const saved = (await calls(page)).map((entry) => entry.cmd);
	expect(saved.some((cmd) => ['save_summary_settings', 'save_workstation_settings', 'save_external_stt_config'].includes(cmd))).toBe(true);
	expect(await unknownCommands(page)).toEqual([]);

	await openSettings(page);
	await resetCalls(page);
	await page.locator('.settings-footer .btn.ghost').click();
	await expect(page.locator('.settings-workspace')).toBeHidden();
	const cancelled = (await calls(page)).map((entry) => entry.cmd);
	expect(cancelled.some((cmd) => cmd.startsWith('save_'))).toBe(false);
	expect(await unknownCommands(page)).toEqual([]);
});

test('settings scalar fields reach persistence and cancel survives rail navigation', async ({ page }) => {
	await installReforgedMock(page, { locale: 'en', theme: 'dark' });
	await gotoDesktop(page);
	await openSettings(page);
	const workspace = page.locator('.settings-workspace');
	await workspace.getByRole('button', { name: 'Summarization', exact: true }).click();
	await workspace.getByLabel('Summary source', { exact: true }).click();
	await workspace.getByRole('button', { name: 'OpenAI-compatible API', exact: true }).click();
	await workspace.getByLabel('API URL', { exact: true }).fill('https://example.test/v1');
	await workspace.getByLabel('Temperature', { exact: true }).fill('0.4');
	await workspace.getByLabel('Max tokens', { exact: true }).fill('2048');
	await workspace.getByLabel('Timeout (s)', { exact: true }).fill('180');
	await resetCalls(page);
	await workspace.locator('.settings-footer .btn.primary').click();
	await expect(workspace).toBeHidden();
	const saveCall = (await calls(page)).find((entry) => entry.cmd === 'save_summary_settings');
	expect(saveCall?.args.settings).toMatchObject({ endpoint: 'https://example.test/v1', temperature: 0.4, max_tokens: 2048, timeout_secs: 180 });
	await openSettings(page);
	await workspace.getByRole('button', { name: 'Summarization', exact: true }).click();
	await workspace.getByLabel('API URL', { exact: true }).fill('https://cancelled.example.test/v1');
	await workspace.getByLabel('Temperature', { exact: true }).fill('0.9');
	await page.locator('.app-rail .rail-nav').getByRole('button', { name: 'Models', exact: true }).click();
	await page.locator('.rail-settings').click();
	await workspace.getByRole('button', { name: 'Summarization', exact: true }).click();
	await expect(workspace.getByLabel('API URL', { exact: true })).toHaveValue('https://cancelled.example.test/v1');
	await resetCalls(page);
	await workspace.locator('.settings-footer .btn.ghost').click();
	expect((await calls(page)).some((entry) => entry.cmd === 'save_summary_settings')).toBe(false);
	await openSettings(page);
	await workspace.getByRole('button', { name: 'Summarization', exact: true }).click();
	await expect(workspace.getByLabel('API URL', { exact: true })).toHaveValue('https://example.test/v1');
	await expect(workspace.getByLabel('Temperature', { exact: true })).toHaveValue('0.4');
	expect(await unknownCommands(page)).toEqual([]);
});

test('comparison fixture never presents synthetic WER/CER evidence', async ({ page }) => {
	await installReforgedMock(page, { locale: 'ru', theme: 'dark' });
	await gotoDesktop(page);
	await page.locator('.rail-nav button').filter({ hasText: 'Сравнение' }).click();
	await expect(page.locator('.compare .report .run')).toHaveCount(2);
	const matrix = page.locator('.compare .matrix');
	await page.locator('.compare .metrics-details > summary').click();
	await expect(matrix).toBeVisible();
	const werRow = matrix.locator('tr').filter({ hasText: 'WER' });
	await expect(werRow.locator('td').first()).toHaveText('—');
	const details = page.locator('.compare .run-details').first();
	await details.locator('summary').click();
	await expect(details).toContainText('WER/CER не рассчитаны');
	expect(await unknownCommands(page)).toEqual([]);
});
