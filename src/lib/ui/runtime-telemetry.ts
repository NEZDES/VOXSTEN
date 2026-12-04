import type { RuntimeTelemetry } from '../contracts';

/**
 * Single-flight 2 s poller for the cached `runtime_telemetry` command.
 *
 * - one request at a time, so a slow call can never pile up;
 * - paused while the document is hidden and resumed immediately on show;
 * - remote/browser modes disable it through `isEnabled`;
 * - `stop()` clears the interval/listener and drops any late result, so an
 *   unmounted page never receives a stale write.
 *
 * It deliberately knows nothing about Tauri: the caller supplies `fetch`, so
 * the same unit is testable and no probe is ever issued here.
 */
export type RuntimeTelemetryPollerOptions = {
	fetch: () => Promise<RuntimeTelemetry | null>;
	onSample: (sample: RuntimeTelemetry | null) => void;
	intervalMs?: number;
	isEnabled?: () => boolean;
	documentRef?: VisibilityDocument | null;
	windowRef?: WindowLike | null;
};

type IntervalHandle = number;

type WindowLike = {
	setInterval: (handler: () => void, timeout: number) => IntervalHandle;
	clearInterval: (handle: IntervalHandle) => void;
};

type VisibilityDocument = {
	readonly hidden: boolean;
	addEventListener: (type: string, listener: () => void) => void;
	removeEventListener: (type: string, listener: () => void) => void;
};

export type RuntimeTelemetryPoller = {
	start: () => void;
	stop: () => void;
	tick: () => Promise<void>;
	readonly running: boolean;
};

export function createRuntimeTelemetryPoller(options: RuntimeTelemetryPollerOptions): RuntimeTelemetryPoller {
	const intervalMs = options.intervalMs ?? 2_000;
	const doc: VisibilityDocument | null =
		options.documentRef === undefined
			? typeof document === 'undefined'
				? null
				: (document as unknown as VisibilityDocument)
			: options.documentRef;
	const win: WindowLike | null =
		options.windowRef === undefined
			? typeof window === 'undefined'
				? null
				: (window as unknown as WindowLike)
			: options.windowRef;
	let timer: IntervalHandle | null = null;
	let inFlight = false;
	let stopped = true;

	const tick = async (): Promise<void> => {
		if (stopped || inFlight) return;
		if (doc?.hidden) return;
		if (options.isEnabled && !options.isEnabled()) return;
		inFlight = true;
		try {
			const sample = await options.fetch();
			// A late result after stop() must not overwrite unmounted state.
			if (!stopped) options.onSample(sample && typeof sample === 'object' ? sample : null);
		} catch {
			// Errors are honest "no data", never a fabricated sample.
			if (!stopped) options.onSample(null);
		} finally {
			inFlight = false;
		}
	};

	const onVisibilityChange = (): void => {
		if (!doc?.hidden) void tick();
	};

	return {
		start(): void {
			if (!stopped) return;
			stopped = false;
			doc?.addEventListener('visibilitychange', onVisibilityChange);
			void tick();
			timer = win ? win.setInterval(() => void tick(), intervalMs) : null;
		},
		stop(): void {
			stopped = true;
			if (timer !== null) {
				win?.clearInterval(timer);
				timer = null;
			}
			doc?.removeEventListener('visibilitychange', onVisibilityChange);
		},
		tick,
		get running(): boolean {
			return !stopped;
		}
	};
}
