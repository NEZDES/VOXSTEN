import { afterEach, describe, expect, it, vi } from 'vitest';
import { createRuntimeTelemetryPoller } from './runtime-telemetry';
import type { RuntimeTelemetry } from '../contracts';

const sample: RuntimeTelemetry = {
	sampled_at_ms: 1,
	cpu_utilization_percent: 10,
	process_ram_mb: 100,
	gpu_utilization_percent: 20,
	gpu_vram_used_mb: 1024,
	gpu_vram_total_mb: 8192,
	gpu_device: 'GPU',
	selected_mode: 'auto',
	selected_model: null,
	active_model: null,
	execution_provider: null,
	execution_backend: null,
	execution_device: null,
	hybrid_execution: null,
	vad_provider: null,
	fallback_reason: null,
	execution_state: 'idle'
};

function fakeDocument(hidden = false) {
	const listeners = new Set<() => void>();
	return {
		hidden,
		addEventListener: (_type: string, listener: () => void) => { listeners.add(listener); },
		removeEventListener: (_type: string, listener: () => void) => { listeners.delete(listener); },
		fireVisibilityChange() { for (const listener of [...listeners]) listener(); },
		get listenerCount() { return listeners.size; }
	};
}

describe('runtime telemetry poller', () => {
	afterEach(() => {
		vi.useRealTimers();
	});

	it('polls once every 2 s without overlapping in-flight requests', async () => {
		vi.useFakeTimers();
		let resolve!: (value: RuntimeTelemetry | null) => void;
		const fetch = vi.fn(() => new Promise<RuntimeTelemetry | null>((done) => { resolve = done; }));
		const onSample = vi.fn();
		const poller = createRuntimeTelemetryPoller({ fetch, onSample, documentRef: fakeDocument() });

		poller.start();
		await vi.advanceTimersByTimeAsync(4_000);
		expect(fetch).toHaveBeenCalledTimes(1);

		resolve(sample);
		await Promise.resolve();
		expect(onSample).toHaveBeenCalledWith(sample);

		await vi.advanceTimersByTimeAsync(2_000);
		expect(fetch).toHaveBeenCalledTimes(2);
		poller.stop();
	});

	it('pauses while hidden and resumes on visibilitychange', async () => {
		vi.useFakeTimers();
		const doc = fakeDocument(true);
		const fetch = vi.fn(async () => sample);
		const onSample = vi.fn();
		const poller = createRuntimeTelemetryPoller({ fetch, onSample, documentRef: doc });

		poller.start();
		await vi.advanceTimersByTimeAsync(4_000);
		expect(fetch).not.toHaveBeenCalled();

		doc.hidden = false;
		doc.fireVisibilityChange();
		await vi.advanceTimersByTimeAsync(0);
		expect(fetch).toHaveBeenCalledTimes(1);
		expect(onSample).toHaveBeenCalledWith(sample);
		poller.stop();
	});

	it('honours the remote/disabled predicate without calling IPC', async () => {
		vi.useFakeTimers();
		const fetch = vi.fn(async () => sample);
		const poller = createRuntimeTelemetryPoller({ fetch, onSample: vi.fn(), documentRef: fakeDocument(), isEnabled: () => false });

		poller.start();
		await vi.advanceTimersByTimeAsync(4_000);
		expect(fetch).not.toHaveBeenCalled();
		poller.stop();
	});

	it('reports errors as null instead of fabricating a sample', async () => {
		vi.useFakeTimers();
		const onSample = vi.fn();
		const poller = createRuntimeTelemetryPoller({
			fetch: async () => { throw new Error('backend unavailable'); },
			onSample,
			documentRef: fakeDocument()
		});

		poller.start();
		await vi.advanceTimersByTimeAsync(0);
		expect(onSample).toHaveBeenCalledWith(null);
		poller.stop();
	});

	it('stop() clears the interval and drops a late in-flight result', async () => {
		vi.useFakeTimers();
		let resolve!: (value: RuntimeTelemetry | null) => void;
		const fetch = vi.fn(() => new Promise<RuntimeTelemetry | null>((done) => { resolve = done; }));
		const onSample = vi.fn();
		const doc = fakeDocument();
		const poller = createRuntimeTelemetryPoller({ fetch, onSample, documentRef: doc });

		poller.start();
		poller.stop();
		expect(doc.listenerCount).toBe(0);
		resolve(sample);
		await Promise.resolve();
		expect(onSample).not.toHaveBeenCalled();

		await vi.advanceTimersByTimeAsync(4_000);
		expect(fetch).toHaveBeenCalledTimes(1);
	});
});
