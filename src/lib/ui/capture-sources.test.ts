import { describe, expect, it } from 'vitest';
import {
	CAPTURE_SOURCES,
	captureSourceDetail,
	captureSourceLabel,
	isCaptureSource,
	sourceHasMicrophone,
	sourceHasSystem,
	sourceUsesApplication
} from './capture-sources';

const ids = CAPTURE_SOURCES.map((source) => source.id);

describe('capture-sources', () => {
	it('defines exactly the five explicit capture modes in a stable order', () => {
		expect(ids).toEqual([
			'microphone',
			'system',
			'system_and_microphone',
			'application',
			'application_and_microphone'
		]);
		expect(new Set(ids).size).toBe(5);
	});

	it('accepts only the five capture modes, not the file import pseudo-source', () => {
		for (const id of ids) expect(isCaptureSource(id)).toBe(true);
		expect(isCaptureSource('file')).toBe(false);
		expect(isCaptureSource('')).toBe(false);
		expect(isCaptureSource(undefined)).toBe(false);
	});

	it('keeps descriptors and channel helpers in sync', () => {
		for (const source of CAPTURE_SOURCES) {
			expect(sourceHasMicrophone(source.id)).toBe(source.hasMicrophone);
			expect(sourceHasSystem(source.id)).toBe(source.hasSystem);
			expect(sourceUsesApplication(source.id)).toBe(source.usesApplication);
		}
		expect(sourceHasMicrophone('application_and_microphone')).toBe(true);
		expect(sourceHasSystem('application_and_microphone')).toBe(false);
		expect(sourceUsesApplication('application_and_microphone')).toBe(true);
		expect(sourceUsesApplication('system_and_microphone')).toBe(false);
	});

	it('labels every mode in RU and EN without dropping the mixed identity', () => {
		expect(captureSourceLabel('microphone', 'ru')).toBe('Микрофон');
		expect(captureSourceLabel('system', 'en')).toBe('System audio');
		expect(captureSourceLabel('system_and_microphone', 'ru')).toBe('Система + микрофон');
		expect(captureSourceLabel('application_and_microphone', 'en')).toBe(
			'Application + microphone'
		);
		expect(captureSourceLabel('file', 'ru')).toBe('Файл');
	});

	it('reports app and system details separately from the mode label', () => {
		expect(captureSourceDetail('application_and_microphone', 'ru', 'Zoom')).toBe('Zoom');
		expect(captureSourceDetail('application', 'en')).toBe('No application selected');
		expect(captureSourceDetail('system_and_microphone', 'ru')).toBe(
			'Устройство вывода по умолчанию'
		);
		expect(captureSourceDetail('microphone', 'en', 'Zoom')).toBe('');
	});
});