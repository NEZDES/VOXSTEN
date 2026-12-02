import { afterEach, describe, expect, it, vi } from 'vitest';
import { WebSession } from './web-session';
import * as storage from './browser-storage';
import {
	createRecorderFailure,
	describeError,
	formatRecorderFailure,
	isVisibleRecorderFailure
} from './recorder-failure';

const ARCHIVE = { content_hash: '', duration_samples: 0 };

describe('recorder failure details', () => {
	it('keeps the message short and the cause chain in technical detail', () => {
		const failure = createRecorderFailure(
			'capture',
			new Error('Browser recorder failed', {
				cause: new Error('NotReadableError: device unplugged')
			}),
			1_700_000_000_000
		);
		expect(failure.message).toBe('Browser recorder failed');
		expect(failure.detail).toContain('Error: Browser recorder failed');
		expect(failure.detail).toContain('Caused by: Error: NotReadableError: device unplugged');
	});

	it('describes DOMException-style platform errors', () => {
		const failure = createRecorderFailure('archive', new DOMException('quota', 'QuotaExceededError'), 1);
		expect(failure.message).toBe('quota');
		expect(failure.detail).toContain('QuotaExceededError: quota');
	});

	it('accepts non-Error throws without printing undefined', () => {
		const failure = createRecorderFailure('start', 'Permission denied', 1_700_000_000_000);
		expect(failure.message).toBe('Permission denied');
		expect(failure.detail).toBe('Permission denied');
		expect(formatRecorderFailure(failure)).not.toContain('undefined');
	});

	it('produces a copyable report with kind, timestamp and details', () => {
		const failure = createRecorderFailure('archive', new Error('QuotaExceededError: quota'), 0);
		const report = formatRecorderFailure(failure);
		expect(report).toContain('Voxsten recording failure');
		expect(report).toContain('Kind: archive');
		expect(report).toContain('Time: 1970-01-01T00:00:00.000Z');
		expect(report).toContain('Message: QuotaExceededError: quota');
		expect(report).toContain('Technical details:');
		expect(report).toContain('Error: QuotaExceededError: quota');
	});

	it('stops describing cyclic or deeply nested causes', () => {
		const outer = new Error('outer');
		Object.defineProperty(outer, 'cause', { value: outer });
		expect(describeError(outer).detail).toContain('Error: outer');
	});

	it('keeps a dismissed failure dismissed until a newer one arrives', () => {
		const first = createRecorderFailure('capture', new Error('first'), 100);
		const second = createRecorderFailure('capture', new Error('second'), 200);
		expect(isVisibleRecorderFailure(first, 0)).toBe(true);
		expect(isVisibleRecorderFailure(first, 100)).toBe(false);
		expect(isVisibleRecorderFailure(second, 100)).toBe(true);
		expect(isVisibleRecorderFailure(undefined, 0)).toBe(false);
	});
});

describe('WebSession recorder failures', () => {
	afterEach(() => vi.restoreAllMocks());

	it('retains the capture failure through auto-stop and the final status change', async () => {
		vi.spyOn(storage, 'putSessionState').mockResolvedValue();
		const session = new WebSession('durable-capture-failure');
		vi.spyOn(session.capture, 'start').mockResolvedValue();
		vi.spyOn(session.capture, 'stop').mockResolvedValue();
		vi.spyOn(session.archive, 'finalize').mockResolvedValue(ARCHIVE);
		await session.start();

		const cause = new Error('Browser recorder failed', {
			cause: new Error('NotReadableError: device unplugged')
		});
		(session.capture as unknown as { report(error: Error): void }).report(cause);
		expect(session.status().recording).toBe('failed');
		const failure = session.failure();
		expect(failure?.kind).toBe('capture');
		expect(failure?.detail).toContain('NotReadableError: device unplugged');

		// Auto-stop/finalize fails with the stored capture error, then the state
		// moves again. The structured failure must stay identical.
		await expect(session.stop()).rejects.toThrow('Browser recorder failed');
		expect(session.status().recording).toBe('failed');
		expect(session.failure()).toBe(failure);
	});

	it('records archive write failures instead of only a generic status', async () => {
		vi.spyOn(storage, 'putSessionState').mockResolvedValue();
		const session = new WebSession('durable-archive-failure');
		let listener: Parameters<typeof session.capture.onBlock>[0] | undefined;
		vi.spyOn(session.capture, 'onBlock').mockImplementation((callback) => { listener = callback; return () => {}; });
		vi.spyOn(session.capture, 'start').mockResolvedValue();
		vi.spyOn(session.capture, 'stop').mockResolvedValue();
		vi.spyOn(session.archive, 'append').mockRejectedValue(new Error('QuotaExceededError: quota'));
		await session.start();

		listener?.({
			version: 1, session_id: 'durable-archive-failure', track_id: 'microphone', seq: 0,
			sample_rate: 48_000, absolute_sample_start: 0, duration_samples: 480, codec: 'opus',
			flags: { final: false, discontinuity: false },
			idempotency_key: 'durable-archive-failure:microphone:0', payload: new Uint8Array([1])
		});
		await vi.waitFor(() => expect(session.failure()?.kind).toBe('archive'));
		expect(session.failure()?.message).toContain('QuotaExceededError');
		expect(session.status().recording).toBe('failed');
	});

	it('records start failures with their own kind', async () => {
		vi.spyOn(storage, 'putSessionState').mockResolvedValue();
		const session = new WebSession('start-failure');
		vi.spyOn(session.capture, 'start').mockRejectedValue(new Error('Display capture was not granted'));
		vi.spyOn(session.capture, 'stop').mockResolvedValue();
		await expect(session.start()).rejects.toThrow('Display capture was not granted');
		expect(session.failure()?.kind).toBe('start');
		expect(session.failure()?.message).toBe('Display capture was not granted');
	});
});
