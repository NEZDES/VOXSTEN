import { describe, expect, it } from 'vitest';
import { buildComputeStatus, type ComputeStatus, type ComputeStatusInput, type RuntimeTelemetry } from './compute-status';

const NOW = 1_700_000_000_000;

/** Every emitted value must be bounded, finite, dump-free text. */
function expectFinite(status: ComputeStatus): void {
	expect(status.tone).toMatch(/^(active|ready|fallback|cpu|remote|idle|stale|unknown)$/);
	expect(typeof status.mode).toBe('string');
	expect(status.mode.length).toBeGreaterThan(0);
	expect(status.mode.length).toBeLessThanOrEqual(40);
	expect(typeof status.memory).toBe('string');
	expect(status.memory.length).toBeGreaterThan(0);
	expect(status.load.length).toBeGreaterThan(0);
	expect(status.ram.length).toBeGreaterThan(0);
	expect(status.tooltip.length).toBeGreaterThan(0);
	expect(status.tooltip.length).toBeLessThanOrEqual(600);
	for (const value of [status.mode, status.device, status.memory, status.load, status.ram, status.hybrid, status.tooltip]) {
		expect(value).not.toContain('NaN');
		expect(value).not.toContain('undefined');
		expect(value).not.toContain('\n');
	}
}

function sample(overrides: Partial<RuntimeTelemetry> = {}): RuntimeTelemetry {
	return {
		sampled_at_ms: NOW,
		cpu_utilization_percent: 34.4,
		process_ram_mb: 820.2,
		gpu_utilization_percent: 12.6,
		gpu_vram_used_mb: 4112,
		gpu_vram_total_mb: 12288,
		gpu_device: 'NVIDIA GeForce RTX 4070',
		selected_mode: 'auto',
		selected_model: 'GigaAM v3 CTC · INT8',
		active_model: 'GigaAM v3 CTC · INT8',
		execution_provider: 'CUDAExecutionProvider',
		execution_backend: 'onnx',
		execution_device: 'NVIDIA GeForce RTX 4070',
		hybrid_execution: true,
		vad_provider: 'CPUExecutionProvider',
		fallback_reason: null,
		execution_state: 'running',
		...overrides
	};
}

describe('buildComputeStatus', () => {
	it('first sample is explicit n/a, never zeroes', () => {
		for (const input of [undefined, null, {}, { telemetry: null }] as Array<ComputeStatusInput | null | undefined>) {
			const status = buildComputeStatus(input, 'ru', NOW);
			expectFinite(status);
			expect(status.tone).toBe('unknown');
			expect(status.state).toBe('unknown');
			expect(status.mode).toBe('Ожидание данных');
			expect(status.device).toBe('');
			expect(status.memory).toBe('VRAM н/д');
			expect(status.load).toBe('Нагрузка н/д');
			expect(status.ram).toBe('RAM н/д');
			expect(status.hybrid).toBe('');
		}
	});

	it('invalid samples are rejected instead of being repaired', () => {
		for (const sampled_at_ms of [Number.NaN, 0, -5, NOW + 120_000]) {
			const status = buildComputeStatus({ telemetry: sample({ sampled_at_ms }) }, 'ru', NOW);
			expectFinite(status);
			expect(status.tone).toBe('unknown');
			expect(status.mode).toBe('Ожидание данных');
			expect(status.load).toBe('Нагрузка н/д');
		}
		const badState = buildComputeStatus(
			{ telemetry: sample({ execution_state: 'weird' as unknown as RuntimeTelemetry['execution_state'] }) },
			'en',
			NOW
		);
		expectFinite(badState);
		expect(badState.tone).toBe('unknown');
		expect(badState.mode).toBe('Awaiting data');

		const junk = buildComputeStatus(
			{
				telemetry: sample({
					execution_state: 'idle',
					execution_provider: 42 as unknown as string,
					execution_device: {} as unknown as string,
					active_model: null,
					gpu_device: null,
					cpu_utilization_percent: 150,
					gpu_utilization_percent: -2,
					process_ram_mb: Number.NaN,
					gpu_vram_used_mb: Number.NaN,
					gpu_vram_total_mb: -5,
					selected_model: null
				})
			},
			'en',
			NOW
		);
		expectFinite(junk);
		expect(junk.tone).toBe('idle');
		expect(junk.mode).toBe('Idle');
		expect(junk.memory).toBe('VRAM n/a');
		expect(junk.load).toBe('Load n/a');
		expect(junk.ram).toBe('RAM n/a');
	});

	it('running sample shows actual CPU/GPU/RAM/VRAM and hybrid CUDA ASR + CPU VAD', () => {
		const status = buildComputeStatus({ telemetry: sample() }, 'ru', NOW);
		expectFinite(status);
		expect(status.tone).toBe('active');
		expect(status.state).toBe('running');
		expect(status.mode).toBe('CUDA · идёт');
		expect(status.device).toBe('RTX 4070');
		expect(status.memory).toBe('VRAM 4112/12288 МБ');
		expect(status.load).toBe('CPU 34% · GPU 13%');
		expect(status.ram).toBe('RAM 820 МБ');
		expect(status.hybrid).toBe('CUDA ASR · CPU VAD');
		expect(status.tooltip).toContain('Текущий запуск');
		expect(status.tooltip).toContain('Выбрано: Авто · GigaAM v3 CTC · INT8');
		expect(status.tooltip).toContain('Активная модель: GigaAM v3 CTC · INT8');
		expect(status.tooltip).toContain('CUDAExecutionProvider');
		expect(status.tooltip).toContain('устройство целиком');
		expect(status.tooltip).toContain('ОЗУ процесса');
		expect(buildComputeStatus({ telemetry: sample() }, 'en', NOW).mode).toBe('CUDA · running');
	});

	it('last-run snapshot is labelled, not passed off as the current session', () => {
		const status = buildComputeStatus({ telemetry: sample({ execution_state: 'last_run' }) }, 'ru', NOW);
		expectFinite(status);
		expect(status.tone).toBe('active');
		expect(status.mode).toBe('CUDA · посл.');
		expect(status.tooltip).toContain('не текущая сессия');
		expect(status.tooltip).toContain('Модель последнего запуска');
	});

	it('idle keeps the selected model selected and never invents an active one', () => {
		const status = buildComputeStatus({ telemetry: sample({ execution_state: 'idle', active_model: null }) }, 'ru', NOW);
		expectFinite(status);
		expect(status.tone).toBe('ready');
		expect(status.mode).toBe('CUDA · простой');
		expect(status.tooltip).toContain('Нет активного запуска');
		expect(status.tooltip).toContain('Выбрано: Авто · GigaAM v3 CTC · INT8');
		expect(status.tooltip).not.toContain('Активная модель');
		// Device-wide numbers stay real while idle.
		expect(status.load).toBe('CPU 34% · GPU 13%');
	});

	it('stale samples drop every numeric value and say so', () => {
		const status = buildComputeStatus({ telemetry: sample({ sampled_at_ms: NOW - 20_000 }) }, 'ru', NOW);
		expectFinite(status);
		expect(status.tone).toBe('stale');
		expect(status.mode).toBe('Данные устарели');
		expect(status.memory).toBe('VRAM н/д');
		expect(status.load).toBe('Нагрузка н/д');
		expect(status.ram).toBe('RAM н/д');
		expect(status.tooltip).toContain('20 с');
		const dump = JSON.stringify(status);
		expect(dump).not.toContain('4112');
		expect(dump).not.toContain('34%');
		expect(dump).not.toContain('820');
	});

	it('selected CPU policy never overwrites the actual accelerated execution', () => {
		const status = buildComputeStatus({ telemetry: sample(), cpuOnly: true }, 'ru', NOW);
		expectFinite(status);
		expect(status.tone).toBe('active');
		expect(status.mode).toBe('CUDA · идёт');
		expect(status.device).toBe('RTX 4070');
		expect(status.memory).toBe('VRAM 4112/12288 МБ');
		expect(status.load).toBe('CPU 34% · GPU 13%');
		expect(status.ram).toBe('RAM 820 МБ');

		expect(status.tooltip).toContain('CUDAExecutionProvider');
		expect(
			buildComputeStatus({ telemetry: sample({ selected_mode: 'cpu_only' }) }, 'en', NOW).mode
		).toBe('CUDA · running');
	});

	it('CPU fallback keeps the reason in the tooltip and values explicit n/a', () => {
		const status = buildComputeStatus(
			{
				telemetry: sample({
					execution_provider: 'CPUExecutionProvider',
					execution_device: 'CPU',
					execution_state: 'last_run',
					hybrid_execution: false,
					fallback_reason: 'CUDA init failed:\n  at ep::cuda::prepare'
				})
			},
			'ru',
			NOW
		);
		expectFinite(status);
		expect(status.tone).toBe('fallback');
		expect(status.mode).toBe('CPU · откат');
		expect(status.device).toBe('');
		expect(status.memory).toBe('VRAM н/д');
		expect(status.load).toBe('CPU 34%');
		expect(status.mode).not.toContain('CUDA init failed');
		expect(status.tooltip).toContain('Причина отката: CUDA init failed: at ep::cuda::prepare');
	});

	it('remote mode suppresses every local value', () => {
		const status = buildComputeStatus({ telemetry: sample(), remote: true }, 'ru', NOW);
		expectFinite(status);
		expect(status.tone).toBe('remote');
		expect(status.mode).toBe('Внешний ASR');
		expect(status.device).toBe('');
		expect(status.memory).toBe('VRAM н/д');
		expect(status.load).toBe('Нагрузка н/д');
		expect(status.ram).toBe('RAM н/д');
		const dump = JSON.stringify(status);
		expect(dump).not.toContain('RTX 4070');
		expect(dump).not.toContain('4112');
		expect(dump).not.toContain('CUDAExecutionProvider');
		expect(buildComputeStatus({ remote: true }, 'en', NOW).mode).toBe('Remote ASR');
	});

	it('hybrid is shown only when the sample says so', () => {
		expect(buildComputeStatus({ telemetry: sample({ hybrid_execution: null }) }, 'ru', NOW).hybrid).toBe('');
		expect(buildComputeStatus({ telemetry: sample({ hybrid_execution: false }) }, 'ru', NOW).hybrid).toBe('');
		const dml = buildComputeStatus(
			{ telemetry: sample({ execution_provider: 'DmlExecutionProvider', execution_state: 'last_run' }) },
			'ru',
			NOW
		);
		expect(dml.hybrid).toBe('GPU ASR · CPU VAD');
	});

	it('unavailable telemetry is an explicit state, not a zeroed sample', () => {
		const status = buildComputeStatus({ telemetry: sample({ execution_state: 'unavailable' }) }, 'ru', NOW);
		expectFinite(status);
		expect(status.tone).toBe('unknown');
		expect(status.mode).toBe('Недоступно');
		expect(status.load).toBe('Нагрузка н/д');
	});
});
