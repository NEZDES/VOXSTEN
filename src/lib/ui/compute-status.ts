import type { RuntimeExecutionState, RuntimeTelemetry } from '../contracts';

export type { RuntimeExecutionState, RuntimeTelemetry } from '../contracts';

/**
 * Honest presentation of one `runtime_telemetry` sample.
 *
 * The helper is pure and total: it never throws, never prints NaN/undefined,
 * and never turns a missing, invalid or stale sample into a plausible number.
 * Selected policy/model come from the sample's `selected_*` fields and are
 * always described as selected; only `active_model` / `execution_provider`
 * describe what is actually running.
 */
export type ComputeStatusTone =
	| 'active'
	| 'ready'
	| 'fallback'
	| 'cpu'
	| 'remote'
	| 'idle'
	| 'stale'
	| 'unknown';

export type ComputeStatusInput = {
	telemetry?: RuntimeTelemetry | null;
	/** Device-settings policy chosen by the user (may also arrive as selected_mode). */
	cpuOnly?: boolean;
	/** Browser / external STT: local CPU, GPU and VRAM are out of scope. */
	remote?: boolean;
};

export type ComputeStatus = {
	tone: ComputeStatusTone;
	state: RuntimeExecutionState | 'unknown';
	/** Actual execution provider and state marker, never the selected model. */
	mode: string;
	device: string;
	memory: string;
	load: string;
	ram: string;
	/** Non-empty only for an explicit hybrid CUDA/GPU ASR + CPU VAD sample. */
	hybrid: string;
	tooltip: string;
};

/** Four missed 2 s samples: keep the last values, but stop calling them current. */
export const RUNTIME_TELEMETRY_STALE_MS = 8_000;
const MAX_FUTURE_SKEW_MS = 60_000;
const MAX_TOOLTIP = 600;

const EXECUTION_STATES: readonly RuntimeExecutionState[] = ['idle', 'loading', 'running', 'last_run', 'unavailable'];

function finite(value: unknown): number | null {
	return typeof value === 'number' && Number.isFinite(value) ? value : null;
}

function percent(value: unknown): number | null {
	const number = finite(value);
	return number !== null && number >= 0 && number <= 100 ? Math.round(number) : null;
}

function megabytes(value: unknown): number | null {
	const number = finite(value);
	return number !== null && number >= 0 ? Math.round(number) : null;
}

/** Collapse technical multi-line dumps into one bounded line. */
function text(value: unknown, max = 80): string {
	if (typeof value !== 'string') return '';
	const collapsed = value.replace(/\s+/g, ' ').trim();
	return collapsed.length > max ? `${collapsed.slice(0, max - 1)}…` : collapsed;
}

function clip(value: string, max: number): string {
	return value.length > max ? `${value.slice(0, max - 1)}…` : value;
}

function normalizeTelemetry(input: ComputeStatusInput | null | undefined, nowMs: number): RuntimeTelemetry | null {
	const raw = input?.telemetry;
	if (!raw || typeof raw !== 'object') return null;
	const source = raw as unknown as Record<string, unknown>;
	const sampledAt = finite(source.sampled_at_ms);
	// Without a believable timestamp freshness cannot be judged; refuse the sample.
	if (sampledAt === null || sampledAt <= 0 || sampledAt > nowMs + MAX_FUTURE_SKEW_MS) return null;
	const state = typeof source.execution_state === 'string' && (EXECUTION_STATES as readonly string[]).includes(source.execution_state)
		? (source.execution_state as RuntimeExecutionState)
		: null;
	if (!state) return null;
	return {
		sampled_at_ms: sampledAt,
		cpu_utilization_percent: percent(source.cpu_utilization_percent),
		process_ram_mb: megabytes(source.process_ram_mb),
		gpu_utilization_percent: percent(source.gpu_utilization_percent),
		gpu_vram_used_mb: megabytes(source.gpu_vram_used_mb),
		gpu_vram_total_mb: megabytes(source.gpu_vram_total_mb),
		gpu_device: text(source.gpu_device, 80) || null,
		selected_mode: text(source.selected_mode, 32),
		selected_model: text(source.selected_model, 120) || null,
		active_model: text(source.active_model, 120) || null,
		execution_provider: text(source.execution_provider, 80) || null,
		execution_backend: text(source.execution_backend, 40) || null,
		execution_device: text(source.execution_device, 80) || null,
		hybrid_execution: typeof source.hybrid_execution === 'boolean' ? source.hybrid_execution : null,
		vad_provider: text(source.vad_provider, 80) || null,
		fallback_reason: text(source.fallback_reason, 300) || null,
		execution_state: state
	};
}

type ProviderKind = 'cuda' | 'dml' | 'cpu' | 'other' | 'none';

function providerKind(provider: string | null): ProviderKind {
	if (!provider) return 'none';
	if (/cuda/i.test(provider)) return 'cuda';
	if (/dml|directml/i.test(provider)) return 'dml';
	if (/cpu/i.test(provider)) return 'cpu';
	return 'other';
}

function providerName(provider: string | null): string {
	if (!provider) return '';
	return text(provider.replace(/ExecutionProvider$/i, ''), 16) || 'GPU';
}

function shortDevice(value: string | null): string {
	const name = text(value, 64);
	if (!name || /^cpu$/i.test(name)) return '';
	return text(name.replace(/^NVIDIA\s+(?:GeForce\s+)?/i, ''), 28);
}

function policyLabel(mode: string, ru: boolean): string {
	if (mode === 'auto') return ru ? 'Авто' : 'Auto';
	if (mode === 'gpu_only') return 'GPU';
	if (mode === 'cpu_only') return 'CPU';
	return text(mode, 24);
}

export function buildComputeStatus(
	input: ComputeStatusInput | null | undefined,
	locale: 'ru' | 'en' = 'en',
	nowMs: number = Date.now()
): ComputeStatus {
	const ru = locale === 'ru';
	const l = (ruText: string, enText: string) => (ru ? ruText : enText);
	const naVram = l('VRAM н/д', 'VRAM n/a');
	const naLoad = l('Нагрузка н/д', 'Load n/a');
	const naRam = l('RAM н/д', 'RAM n/a');

	// Remote ASR: no local compute value belongs to this session.
	if (input?.remote === true) {
		return {
			tone: 'remote',
			state: 'unknown',
			mode: l('Внешний ASR', 'Remote ASR'),
			device: '',
			memory: naVram,
			load: naLoad,
			ram: naRam,
			hybrid: '',
			tooltip: l(
				'Удалённый режим: локальные CPU, GPU и VRAM не относятся к этой сессии.',
				'Remote mode: local CPU, GPU and VRAM do not apply to this session.'
			)
		};
	}

	const telemetry = normalizeTelemetry(input, nowMs);

	// First sample (or a structurally invalid one): explicit n/a, never zeroes.
	if (!telemetry) {
		return {
			tone: 'unknown',
			state: 'unknown',
			mode: l('Ожидание данных', 'Awaiting data'),
			device: '',
			memory: naVram,
			load: naLoad,
			ram: naRam,
			hybrid: '',
			tooltip: l(
				'Телеметрия ещё не получена; значения появятся после первого корректного снимка.',
				'Telemetry has not arrived yet; values appear after the first valid sample.'
			)
		};
	}

	if (telemetry.execution_state === 'unavailable') {
		return {
			tone: 'unknown',
			state: telemetry.execution_state,
			mode: l('Недоступно', 'Unavailable'),
			device: '',
			memory: naVram,
			load: naLoad,
			ram: naRam,
			hybrid: '',
			tooltip: l('Телеметрия недоступна в этой сборке.', 'Telemetry is unavailable in this build.')
		};
	}

	const ageMs = Math.max(0, nowMs - telemetry.sampled_at_ms);
	const stale = ageMs > RUNTIME_TELEMETRY_STALE_MS;
	if (stale) {
		const seconds = Math.max(1, Math.round(ageMs / 1000));
		const selected = [policyLabel(telemetry.selected_mode, ru), telemetry.selected_model].filter(Boolean).join(' · ');
		const tooltip = [
			l(
				`Последний снимок ${seconds} с назад; значения не выдаются за текущие.`,
				`Last sample ${seconds}s ago; values are not presented as current.`
			),
			selected ? `${l('Выбрано', 'Selected')}: ${selected}` : ''
		].filter(Boolean).join(' ');
		return {
			tone: 'stale',
			state: telemetry.execution_state,
			mode: l('Данные устарели', 'Stale data'),
			device: '',
			memory: naVram,
			load: naLoad,
			ram: naRam,
			hybrid: '',
			tooltip: clip(tooltip, MAX_TOOLTIP)
		};
	}

	const provider = providerKind(telemetry.execution_provider);
	const policyCpu = provider === 'none' && (input?.cpuOnly === true || telemetry.selected_mode === 'cpu_only');
	const fallback = Boolean(telemetry.fallback_reason) && provider === 'cpu';
	const accelerated = provider === 'cuda' || provider === 'dml';
	const state = telemetry.execution_state;
	const marker =
		state === 'running'
			? l('идёт', 'running')
			: state === 'loading'
				? l('загрузка', 'loading')
				: state === 'last_run'
					? l('посл.', 'last run')
					: state === 'idle'
						? l('простой', 'idle')
						: '';

	const hasGpuSignal =
		Boolean(telemetry.gpu_device) ||
		telemetry.gpu_utilization_percent !== null ||
		telemetry.gpu_vram_total_mb !== null ||
		telemetry.gpu_vram_used_mb !== null;
	const gpuRelevant =
		!policyCpu &&
		!fallback &&
		provider !== 'cpu' &&
		hasGpuSignal &&
		(accelerated || provider === 'other' || state === 'idle' || state === 'last_run' || state === 'loading');

	let mode: string;
	if (policyCpu) {
		mode = fallback ? l('CPU · откат', 'CPU · fallback') : 'CPU';
	} else if (fallback) {
		mode = l('CPU · откат', 'CPU · fallback');
	} else if (accelerated || provider === 'other') {
		const base = provider === 'cuda' ? 'CUDA' : provider === 'dml' ? 'DirectML' : providerName(telemetry.execution_provider);
		mode = marker ? `${base} · ${marker}` : base;
	} else if (provider === 'cpu') {
		mode = state === 'idle' ? 'CPU' : marker ? `CPU · ${marker}` : 'CPU';
	} else {
		mode = state === 'idle' ? l('Простой', 'Idle') : state === 'loading' ? l('Загрузка', 'Loading') : l('Ожидание данных', 'Awaiting data');
	}
	mode = text(mode, 40);

	const cpu = telemetry.cpu_utilization_percent;
	const gpu = telemetry.gpu_utilization_percent;
	const loadParts: string[] = [];
	if (cpu !== null) loadParts.push(`CPU ${cpu}%`);
	if (gpuRelevant && gpu !== null) loadParts.push(`GPU ${gpu}%`);
	const load = loadParts.length ? loadParts.join(' · ') : naLoad;

	const unit = ru ? 'МБ' : 'MB';
	let memory = naVram;
	if (gpuRelevant) {
		const used = telemetry.gpu_vram_used_mb;
		const total = telemetry.gpu_vram_total_mb;
		if (used !== null && total !== null && total > 0 && used <= total) memory = `VRAM ${used}/${total} ${unit}`;
		else if (used !== null && total === null) memory = `VRAM ${used} ${unit}`;
		else if (total !== null && total > 0 && used === null) memory = `VRAM ${total} ${unit}`;
	}

	const ram = telemetry.process_ram_mb !== null ? `RAM ${telemetry.process_ram_mb} ${unit}` : naRam;
	const device = gpuRelevant ? shortDevice(telemetry.gpu_device || telemetry.execution_device) : '';

	const hybrid = telemetry.hybrid_execution === true;
	const hybridLabel = hybrid
		? accelerated && /cpu/i.test(telemetry.vad_provider ?? '')
			? provider === 'cuda'
				? 'CUDA ASR · CPU VAD'
				: 'GPU ASR · CPU VAD'
			: l('гибрид', 'hybrid')
		: '';

	let tone: ComputeStatusTone;
	if (policyCpu) tone = fallback ? 'fallback' : 'cpu';
	else if (fallback) tone = 'fallback';
	else if (accelerated || provider === 'other') tone = state === 'running' || state === 'last_run' ? 'active' : 'ready';
	else if (provider === 'cpu') tone = 'cpu';
	else if (state === 'running' || state === 'last_run' || state === 'loading') tone = 'unknown';
	else tone = 'idle';

	const tooltipParts: string[] = [];
	if (policyCpu) {
		tooltipParts.push(l('Принудительный CPU-режим; GPU не используется приложением.', 'Forced CPU mode; the app does not use the GPU.'));
	}
	if (state === 'running') tooltipParts.push(l('Текущий запуск.', 'Current run.'));
	else if (state === 'last_run') tooltipParts.push(l('Снимок последнего запуска, не текущая сессия.', 'Last-run snapshot, not the current session.'));
	else if (state === 'idle') tooltipParts.push(l('Нет активного запуска.', 'No active run.'));
	else if (state === 'loading') tooltipParts.push(l('Модель загружается.', 'Model is loading.'));

	const selectedBits = [policyLabel(telemetry.selected_mode, ru), telemetry.selected_model].filter(Boolean);
	if (selectedBits.length) tooltipParts.push(`${l('Выбрано', 'Selected')}: ${selectedBits.join(' · ')}`);

	if (telemetry.active_model) {
		tooltipParts.push(
			`${state === 'last_run' ? l('Модель последнего запуска', 'Last-run model') : l('Активная модель', 'Active model')}: ${telemetry.active_model}`
		);
	}

	const factBits = [telemetry.execution_provider, telemetry.execution_backend, telemetry.execution_device].filter(Boolean) as string[];
	if (factBits.length) tooltipParts.push(`${l('Факт', 'Actual')}: ${factBits.join(' · ')}`);
	if (hybrid) tooltipParts.push(l('Гибрид: ASR на GPU, VAD на CPU.', 'Hybrid: ASR on GPU, VAD on CPU.'));
	if (fallback) tooltipParts.push(`${l('Причина отката', 'Fallback reason')}: ${telemetry.fallback_reason}`);
	if (gpuRelevant) tooltipParts.push(l('Загрузка GPU и VRAM — устройство целиком, не приложение.', 'GPU load and VRAM are device-wide, not per app.'));
	if (cpu !== null) tooltipParts.push(l('CPU% — доля всей системы.', 'CPU% is system-wide.'));
	if (telemetry.process_ram_mb !== null) tooltipParts.push(l('ОЗУ процесса, не всей системы.', 'Process RAM, not system RAM.'));
	if (!loadParts.length) tooltipParts.push(l('Нагрузка недоступна в снимке.', 'Load is unavailable in this sample.'));
	if (provider === 'none' && state !== 'idle') tooltipParts.push(l('Провайдер не указан в снимке.', 'Provider is not present in the sample.'));

	return {
		tone,
		state,
		mode,
		device,
		memory,
		load,
		ram,
		hybrid: hybridLabel,
		tooltip: clip(tooltipParts.join(' '), MAX_TOOLTIP)
	};
}
