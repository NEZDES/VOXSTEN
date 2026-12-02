import { describe, expect, it } from 'vitest';
import { recordingCount } from './plural.js';

describe('recording count wording', () => {
	it('uses correct Russian plural forms', () => {
		expect(recordingCount(1, 'ru')).toBe('1 запись');
		expect(recordingCount(2, 'ru')).toBe('2 записи');
		expect(recordingCount(4, 'ru')).toBe('4 записи');
		expect(recordingCount(5, 'ru')).toBe('5 записей');
		expect(recordingCount(11, 'ru')).toBe('11 записей');
		expect(recordingCount(12, 'ru')).toBe('12 записей');
		expect(recordingCount(21, 'ru')).toBe('21 запись');
		expect(recordingCount(22, 'ru')).toBe('22 записи');
		expect(recordingCount(0, 'ru')).toBe('0 записей');
	});
	it('uses English singular and plural', () => {
		expect(recordingCount(1, 'en')).toBe('1 recording');
		expect(recordingCount(2, 'en')).toBe('2 recordings');
		expect(recordingCount(0, 'en')).toBe('0 recordings');
	});
});
