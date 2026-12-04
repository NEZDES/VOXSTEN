/// <reference types="node" />
/**
 * Bounded frontend verification + screenshots for the recording UX reforging.
 *
 * Everything runs through the REAL Svelte desktop shell. The only substitution
 * is the existing tests/web/reforged/mock-tauri.ts IPC fixture, which models
 * the DESKTOP Tauri surface with deterministic data. This is a SYNTHETIC
 * FRONTEND fixture: no real native audio is captured anywhere in this run.
 *
 * Contract under verification (parent wires the new controls):
 *   - global capture toolbar: role=region name 'Панель записи'/'Recording
 *     toolbar', data-testid=capture-bar, data-state=idle|recording|paused|finalizing
 *   - toolbar buttons: Записать/Record, Пауза/Pause, Продолжить/Resume,
 *     Стоп/Stop, К тексту/Open transcript, Параметры записи/Recording options
 *   - Home: primary Начать запись/Start recording, active К расшифровке/Open
 *     transcript while recording, source cards.
 *
 * Selectors deliberately tolerate the pre-reforged shell (where the toolbar
 * lives in .capture-drawer with Russian labels such as 'Пульт записи'): the
 * central bar() helper resolves both shapes, and all button assertions are
 * scoped to that one region — never a duplicated text getter on the page.
 */
import { expect, test, type Locator, type Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { installReforgedMock, routeFixtureAudio, type Locale } from '../reforged/mock-tauri';
import { settle, stabilize, railButton, live as reforgedLive } from '../reforged/ui';

async function gotoDesktop(page: Page) {
	await page.goto('/');
	await expect(page.locator('.app-rail')).toBeVisible({ timeout: 60_000 });
	await expect(page.locator('.app-shell')).toBeVisible();
}

type Theme = 'dark' | 'light';
type ShotState = 'idle' | 'recording' | 'paused' | 'finalizing';

const SHOT_DIR = process.env.RECORDING_UX_SHOTS ?? path.join(tmpdir(), 'voxsten-recording-ux-shots');
mkdirSync(SHOT_DIR, { recursive: true });

const labels: Record<Locale, Record<string, RegExp>> = {
	ru: {
		record: /Записать|Запись$/,
		pause: /Пауза/,
		resume: /Продолжить/,
		stop: /Остановить запись|Стоп/,
		transcript: /К тексту|К расшифровке/,
		options: /Параметры записи/
	},
	en: {
		record: /Record$/,
		pause: /Pause/,
		resume: /Resume/,
		stop: /Stop/,
		transcript: /Open transcript/,
		options: /Recording options/
	}
};

/** Resolve the ONE global capture toolbar without duplicating text getters. */
async function bar(page: Page, locale: Locale): Promise<Locator> {
	const testId = page.getByTestId('capture-bar');
	if (await testId.count()) return testId.first();
	const named = page.getByRole('region', {
		name: locale === 'ru' ? /Панель записи/ : /Recording toolbar/
	});
	if (await named.count()) return named.first();
	return page.locator('#workstation-capture').first(); // legacy pre-reforged shell
}

async function state(page: Page, locale: Locale): Promise<string> {
	const node = await bar(page, locale);
	return (await node.getAttribute('data-state')) ?? '';
}

async function shot(page: Page, file: string): Promise<void> {
	await page.screenshot({ path: path.join(SHOT_DIR, file), animations: 'disabled' });
}

async function shotBar(page: Page, locale: Locale, file: string): Promise<void> {
	await stabilize(page);
	const node = await bar(page, locale);
	await node.screenshot({ path: path.join(SHOT_DIR, file), animations: 'disabled' });
}

async function barBox(page: Page, locale: Locale) {
	const node = await bar(page, locale);
	const box = await node.boundingBox();
	expect(box, 'capture toolbar must be laid out (non-null bounding box)').not.toBeNull();
	return box!;
}

function closeIn(a: { x: number; y: number }, b: { x: number; y: number }, tolerance = 2): boolean {
	return Math.abs(a.x - b.x) <= tolerance && Math.abs(a.y - b.y) <= tolerance;
}

async function startRecording(page: Page, locale: Locale): Promise<void> {
	// Prefer the restored v0.3.2 Home primary action; legacy shells use the
	// toolbar's record transport. Both take the same IPC path (start_live).
	const home = page.locator('.home-workspace').getByRole('button', {
		name: locale === 'ru' ? /Начать запись/ : /Start recording/
	});
	if (await home.count()) await home.first().click();
	else await (await bar(page, locale)).getByRole('button', { name: labels[locale].record }).first().click();
	await expect.poll(async () => state(page, locale)).toBe('recording');
}

test.describe('recording UX — synthetic DESKTOP IPC frontend (no real native audio)', () => {
	test('idle / recording / paused: Home + cropped bar, stable position, popover, global bar on History', async ({ page }) => {
		const locale: Locale = 'ru'; // default; optional EN light variant runs in the same file below
		await page.setViewportSize({ width: 1440, height: 960 });
		await stabilize(page);
		await installReforgedMock(page, { locale, theme: 'dark' });
		await routeFixtureAudio(page);
		await gotoDesktop(page);
		await expect(page.locator('.recent-item')).toHaveCount(3);
		await settle(page);

		// --- idle ------------------------------------------------------------
		const idleBar = await bar(page, locale);
		await expect(idleBar).toBeVisible();
		const idleBox = await barBox(page, locale);
		const idleStage = await page.locator('.capture-stage').boundingBox();
		await shot(page, '01-home-idle-dark-ru.png');
		await shotBar(page, locale, '01-bar-idle-dark-ru.png');

		// Home primary action + source cards (restored v0.3.2 contract).
		const home = page.locator('.home-workspace');
		await expect(home.getByRole('button', { name: /Начать запись/ })).toBeVisible();
		await expect(home.locator('.source-option')).toHaveCount(3);
		await expect(home.getByRole('button', { name: /Параметры записи/ })).toBeVisible();

		// Popover must not shift the main/Home layout. Escape must dismiss it.
		const trigger = (await bar(page, locale)).getByRole('button', { name: labels[locale].options }).first();
		if (await trigger.count()) {
			const mainBox = await page.locator('main').boundingBox();
			await trigger.click();
			await expect(trigger).toHaveAttribute('aria-expanded', 'true');
			await settle(page);
			const shifted = await barBox(page, locale);
			expect(closeIn({ x: shifted.x, y: shifted.y }, { x: idleBox.x, y: idleBox.y }),
				'opening recording options must not move the capture toolbar').toBe(true);
			const mainAfter = await page.locator('main').boundingBox();
			if (mainBox && mainAfter) {
				expect(closeIn({ x: mainAfter.x, y: mainAfter.y }, { x: mainBox.x, y: mainBox.y }),
					'opening recording options must not shift the main workspace').toBe(true);
			}
			await shot(page, '05-options-popover-dark-ru.png');
			await page.getByRole('dialog', { name: 'Параметры записи' }).getByRole('combobox', { name: 'Тип источника' }).selectOption('system_and_microphone');
			await page.keyboard.press('Escape');
			await expect(trigger).toHaveAttribute('aria-expanded', 'false');
			await expect(page.locator('main')).toBeVisible();
		}

		// --- recording -------------------------------------------------------
		await startRecording(page, locale);
		if ((await state(page, locale)) === 'idle') {
			// Legacy shell: state is expressed by the Home primary swapping to
			// 'К расшифровке'; the assertion below still verifies the contract.
			await expect(home.getByRole('button', { name: /К расшифровке/ })).toBeVisible();
		}
		await settle(page);
		const recordingBox = await barBox(page, locale);
		const recordingStage = await page.locator('.capture-stage').boundingBox();
		expect(recordingStage!.y).toBeCloseTo(idleStage!.y, 0);
		expect(recordingStage!.height).toBeCloseTo(idleStage!.height, 0);
		expect(closeIn({ x: recordingBox.x, y: recordingBox.y }, { x: idleBox.x, y: idleBox.y }),
			'toolbar must keep the same main/Home position across idle -> recording').toBe(true);
		await shot(page, '02-home-recording-dark-ru.png');
		await shotBar(page, locale, '02-bar-recording-dark-ru.png');
		if ((await state(page, locale)) === 'recording') {
			await expect((await bar(page, locale)).getByRole('button', { name: labels[locale].pause }).first()).toBeVisible();
			await expect((await bar(page, locale)).getByRole('button', { name: labels[locale].stop }).first()).toBeVisible();
		}

		// --- global bar survives navigation to History ------------------------
		await railButton(page, 'history', locale).click();
		await expect(page.locator('.library-workspace')).toBeVisible();
		await expect(page.getByTestId('library-recording')).toHaveCount(4);
		await expect(await bar(page, locale)).toBeVisible();
		const historyBox = await barBox(page, locale);
		expect(closeIn({ x: historyBox.x, y: historyBox.y }, { x: idleBox.x, y: idleBox.y }),
			'global toolbar must be available in the same place on History').toBe(true);
		await shot(page, '06-history-recording-dark-ru.png');
		await railButton(page, 'home', locale).click();
		await settle(page);

		// --- paused -----------------------------------------------------------
		await (await bar(page, locale)).getByRole('button', { name: labels[locale].pause }).first().click();
		await expect.poll(async () => state(page, locale)).toBe('paused');
		await settle(page);
		const pausedBox = await barBox(page, locale);
		expect(closeIn({ x: pausedBox.x, y: pausedBox.y }, { x: idleBox.x, y: idleBox.y }),
			'toolbar must keep the same main/Home position across states').toBe(true);
		await shot(page, '03-home-paused-dark-ru.png');
		await shotBar(page, locale, '03-bar-paused-dark-ru.png');
		await expect((await bar(page, locale)).getByRole('button', { name: labels[locale].resume }).first()).toBeVisible();

		// Resume via the toolbar, verifying the reverse transition too.
		await (await bar(page, locale)).getByRole('button', { name: labels[locale].resume }).first().click();
		await expect.poll(async () => state(page, locale)).toBe('recording');

		// --- finalizing smoke -------------------------------------------------
		// The existing fixture models finalizing via __reforged_live: stop_live
		// sets stopping=true, and live_finalizing stays true until the fixture's
		// own settle() is called, so the UI's 1.5s poll can observe it. Capture
		// that state, then release with settle(). Whether the toolbar exposes
		// data-state=finalizing depends on the parent's wiring.
		await (await bar(page, locale)).getByRole('button', { name: labels[locale].stop }).first().click();
		await expect.poll(async () => (await bar(page, locale)).getAttribute('data-state')).toBe('finalizing');
		await shotBar(page, locale, '04-bar-finalizing-dark-ru.png');
		await reforgedLive.settle(page);
		await expect.poll(async () => (await bar(page, locale)).getAttribute('data-state'), { timeout: 10_000 }).not.toBe('finalizing');
	});

	test('optional EN light idle variant in the same run', async ({ page }) => {
		const locale: Locale = 'en';
		await page.setViewportSize({ width: 1440, height: 960 });
		await stabilize(page);
		await installReforgedMock(page, { locale, theme: 'light' });
		await routeFixtureAudio(page);
		await gotoDesktop(page);
		await expect(page.locator('.recent-item')).toHaveCount(3);
		await settle(page);
		await expect(await bar(page, locale)).toBeVisible();
		await expect(page.locator('.home-workspace').getByRole('button', { name: /Start recording/ })).toBeVisible();
		await shot(page, '07-home-idle-light-en.png');
		await shotBar(page, locale, '07-bar-idle-light-en.png');
	});
});
