import { beforeEach, describe, expect, it } from 'vitest';
import {
	UI_SCALE_STORAGE_KEY,
	applyUiScale,
	loadUiScale,
	normalizeUiScale,
	saveUiScale
} from './ui-scale.ts';

describe('ui scale persistence', () => {
	beforeEach(() => {
		localStorage.clear();
		delete document.documentElement.dataset.uiScale;
	});

	it('normalizes unknown values to auto', () => {
		expect(normalizeUiScale('110')).toBe('110');
		expect(normalizeUiScale('150')).toBe('150');
		expect(normalizeUiScale('115')).toBe('auto');
		expect(normalizeUiScale(null)).toBe('auto');
		expect(normalizeUiScale(125)).toBe('auto');
	});

	it('defaults to auto when nothing is stored', () => {
		expect(loadUiScale()).toBe('auto');
	});

	it('round-trips through localStorage', () => {
		expect(saveUiScale('125')).toBe('125');
		expect(localStorage.getItem(UI_SCALE_STORAGE_KEY)).toBe('125');
		expect(loadUiScale()).toBe('125');
	});

	it('publishes the scale on the document element', () => {
		expect(applyUiScale('150')).toBe('150');
		expect(document.documentElement.dataset.uiScale).toBe('150');
		applyUiScale('bogus' as never);
		expect(document.documentElement.dataset.uiScale).toBe('auto');
	});
});
