/// <reference types="node" />
import { mkdirSync } from 'node:fs';
import path from 'node:path';
import { expect, type Locator, type Page } from '@playwright/test';
import type { Locale } from './mock-tauri';

export type Theme = 'dark' | 'light';

export const ROOT = process.cwd();
export const SHOWCASE_DIR = path.join(ROOT, 'artifacts', 'reforged', 'showcase');

const railLabels: Record<'home' | 'history' | 'compare', Record<Locale, RegExp>> = {
	home: { ru: /Новая расшифровка/, en: /New transcript/ },
	history: { ru: /^История$/, en: /^Library$/ },
	compare: { ru: /^Сравнение$/, en: /^Compare$/ }
};

export async function gotoDesktop(page: Page): Promise<void> {
	await page.goto('/');
	await expect(page.locator('.app-rail')).toBeVisible();
	await expect(page.locator('.app-shell')).toBeVisible();
}

export async function setPreferences(page: Page, prefs: { locale?: Locale; theme?: Theme; sentenceView?: boolean }): Promise<void> {
	await page.evaluate((next) => {
		if (next.locale) localStorage.setItem('voxsten-locale', next.locale);
		if (next.theme) localStorage.setItem('theme', next.theme);
		if (typeof next.sentenceView === 'boolean') localStorage.setItem('gigaam-sentence-view', String(next.sentenceView));
	}, prefs);
	await page.reload();
	await expect(page.locator('.app-rail')).toBeVisible();
	await settle(page);
}

export async function settle(page: Page): Promise<void> {
	await page.evaluate(async () => {
		try { await document.fonts.ready; } catch { /* fonts are optional in CI */ }
	});
	await page.waitForTimeout(200);
}

export async function stabilize(page: Page): Promise<void> {
	await page.emulateMedia({ reducedMotion: 'reduce' });
	await page.addStyleTag({
		content: '*,*::before,*::after{animation:none!important;transition:none!important;caret-color:transparent!important}'
	});
}

export function railButton(page: Page, view: 'home' | 'history' | 'compare', locale: Locale): Locator {
	return page.locator('.rail-nav button').filter({ hasText: railLabels[view][locale] });
}

export async function openLibrary(page: Page, locale: Locale): Promise<void> {
	await railButton(page, 'history', locale).click();
	await expect(page.locator('.library-workspace')).toBeVisible();
	await expect(page.getByTestId('library-recording')).toHaveCount(3);
}

export async function openCompare(page: Page, locale: Locale): Promise<void> {
	await railButton(page, 'compare', locale).click();
	await expect(page.locator('.compare-view')).toBeVisible();
	await expect(page.locator('.compare .report .run')).toHaveCount(2);
}

export async function openFirstRecording(page: Page): Promise<void> {
	await page.getByTestId('library-recording').first().click();
	await expect(page.locator('.document-head')).toBeVisible();
	await expect(page.locator('.transcript .segment').first()).toBeVisible();
}

export async function openSettings(page: Page): Promise<Locator> {
	await page.locator('.rail-settings').click();
	const workspace = page.locator('.settings-workspace');
	await expect(workspace).toBeVisible();
	return workspace;
}

const sectionLabels: Record<'appearance' | 'recognition' | 'runtime', Record<Locale, RegExp>> = {
	appearance: { ru: /Оформление/, en: /Appearance/ },
	recognition: { ru: /Модели распознавания/, en: /Recognition models/ },
	runtime: { ru: /Среда выполнения/, en: /Runtime/ }
};

export async function openSettingsSection(page: Page, section: 'appearance' | 'recognition' | 'runtime', locale: Locale): Promise<Locator> {
	const workspace = await openSettings(page);
	if (section === 'recognition') await page.locator('.app-rail .rail-nav').getByRole('button', { name: locale === 'ru' ? 'Модели' : 'Models', exact: true }).click();
	else if (section === 'runtime') await page.locator('.app-rail .rail-nav').getByRole('button', { name: locale === 'ru' ? 'Среда выполнения' : 'Runtime', exact: true }).click();
	else await workspace.locator('.rail-item').filter({ hasText: sectionLabels[section][locale] }).click();
	await expect(workspace.locator('.settings-heading h2')).toHaveText(sectionLabels[section][locale]);
	return workspace;
}

export async function screenshot(page: Page, theme: Theme, locale: Locale, file: string): Promise<void> {
	const dir = path.join(SHOWCASE_DIR, theme, locale);
	mkdirSync(dir, { recursive: true });
	await page.screenshot({ path: path.join(dir, file), animations: 'disabled' });
}

export async function expectNoHorizontalOverflow(page: Page): Promise<void> {
	const metrics = await page.evaluate(() => ({
		scrollWidth: document.documentElement.scrollWidth,
		innerWidth: window.innerWidth,
		bodyScrollWidth: document.body.scrollWidth
	}));
	expect(metrics.scrollWidth, `document scrollWidth ${metrics.scrollWidth} exceeds viewport ${metrics.innerWidth}`).toBeLessThanOrEqual(metrics.innerWidth + 1);
	expect(metrics.bodyScrollWidth, `body scrollWidth ${metrics.bodyScrollWidth} exceeds viewport ${metrics.innerWidth}`).toBeLessThanOrEqual(metrics.innerWidth + 1);
}

export async function calls(page: Page): Promise<Array<{ cmd: string; args: any }>> {
	return page.evaluate(() => (window as any).__reforged_calls ?? []);
}

export async function unknownCommands(page: Page): Promise<string[]> {
	return page.evaluate(() => (window as any).__reforged_unknown ?? []);
}

export async function resetCalls(page: Page): Promise<void> {
	await page.evaluate(() => (window as any).__reforged_reset_calls?.());
}

/** Drive the mocked native live-capture backend (test-only). */
export const live = {
	reset(page: Page): Promise<void> {
		return page.evaluate(() => (window as any).__reforged_live.reset());
	},
	/** Model a native capture failure reported by the next live_status poll. */
	fail(page: Page, message: string): Promise<void> {
		return page.evaluate((text: string) => (window as any).__reforged_live.fail(text), message);
	},
	/** Model the native auto-stop finishing (live_finalizing -> false). */
	settle(page: Page): Promise<void> {
		return page.evaluate(() => (window as any).__reforged_live.settle());
	},
	/** Force model_status polling to fail or hang independently of the recorder. */
	modelStatus(page: Page, mode: 'ok' | 'fail' | 'hang'): Promise<void> {
		return page.evaluate((next: 'ok' | 'fail' | 'hang') => (window as any).__reforged_live.modelStatus(next), mode);
	},
	snapshot(page: Page): Promise<{ started: boolean; stopping: boolean; failure: string | null; stopCalls: number; startedMs: number; modelStatusMode: 'ok' | 'fail' | 'hang' }> {
		return page.evaluate(() => (window as any).__reforged_live.snapshot());
	}
};
