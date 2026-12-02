import { describe, expect, it } from 'vitest';
import { modelDescription, modelTitle, profileLabel } from './catalog-copy.js';

describe('built-in catalogue presentation', () => {
	it('localizes every existing ASR variant without changing its identifier', () => {
		for (const id of ['v3_e2e_ctc.int8', 'v3_e2e_ctc.fp32', 'v3_ctc.int8', 'v3_ctc.fp32', 'multilingual_ctc.int8', 'multilingual_large_ctc.int8', 'v3_rnnt.fp32', 'v3_e2e_rnnt.fp32']) {
			expect(modelDescription(id, 'en', 'Русское описание')).not.toMatch(/[А-Яа-яЁё]/);
			expect(modelDescription(id, 'ru', 'Русское описание')).toBe('Русское описание');
		}
	});
	it('translates built-ins and preserves unknown or user-authored names', () => {
		expect(profileLabel('russian_fast', 'en', 'Быстрый русский')).toBe('Russian · fast');
		expect(profileLabel('custom-session', 'en', 'Мой профиль')).toBe('Мой профиль');
		expect(modelDescription('future-model', 'en', 'Provided description')).toBe('Provided description');
	});
	it('provides human-readable localized titles while keeping identifiers untouched', () => {
		expect(modelTitle('v3_e2e_ctc.int8', 'ru', 'fallback')).toBe('Стандарт · Русский E2E CTC (INT8)');
		expect(modelTitle('v3_e2e_ctc.int8', 'en', 'fallback')).toBe('Standard · Russian E2E CTC (INT8)');
		expect(modelTitle('v3_e2e_ctc.int8', 'en', 'fallback')).not.toMatch(/[А-Яа-яЁё]/);
		expect(modelTitle('future-model', 'en', 'Provided name')).toBe('Provided name');
		expect(modelTitle('future-model', 'ru')).toBe('future-model');
	});
});
