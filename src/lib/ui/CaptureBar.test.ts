import { cleanup, fireEvent, render, screen } from '@testing-library/svelte';
import { afterEach, describe, expect, it, vi } from 'vitest';
import CaptureBar from './CaptureBar.svelte';

const base = {
	locale: 'ru' as const,
	recording: false,
	paused: false,
	finalizing: false,
	busy: false,
	elapsedMs: 0,
	micLevel: 0,
	systemLevel: 0,
	showMicrophone: true,
	showSystem: true,
	sourceLabel: 'Система + микрофон',
	ready: true,
	hasSession: false,
	optionsOpen: false,
	onrecord: vi.fn(),
	onpause: vi.fn(),
	onstop: vi.fn(),
	onopen: vi.fn(),
	onoptions: vi.fn()
};

afterEach(cleanup);

describe('CaptureBar', () => {
	it('idle: calm ready state, source summary and primary record action', () => {
		render(CaptureBar, base);
		const bar = screen.getByTestId('capture-bar');
		expect(bar).toHaveAttribute('data-state', 'idle');
		expect(screen.getByRole('region', { name: 'Панель записи' })).toBe(bar);
		expect(screen.getByRole('status')).toHaveTextContent('Ожидание');
		expect(screen.getByText('Система + микрофон')).toBeInTheDocument();
		expect(screen.getByRole('button', { name: 'Записать' })).toBeEnabled();
		expect(screen.getAllByRole('meter')).toHaveLength(2);
		for (const meter of screen.getAllByRole('meter')) expect(meter).toHaveAttribute('aria-valuenow', '-60');
		expect(bar.querySelectorAll('.signal-track i')).toHaveLength(48);
		expect(bar.querySelectorAll('.signal-track i.lit')).toHaveLength(0);
	});

	it('recording: timer, labelled track levels and transport actions', () => {
		render(CaptureBar, {
			...base,
			recording: true,
			elapsedMs: 65_000,
			micLevel: 0.42,
			systemLevel: 0.8,
			micRms: 0.1,
			systemRms: 0.5,
			hasSession: true
		});
		expect(screen.getByTestId('capture-bar')).toHaveAttribute('data-state', 'recording');
		expect(screen.getByText('00:01:05')).toBeInTheDocument();
		expect(screen.getByRole('meter', { name: 'Уровень микрофона' })).toHaveAttribute(
			'aria-valuenow',
			String(Math.round(20 * Math.log10(0.1)))
		);
		expect(screen.getByRole('meter', { name: 'Уровень системы' })).toHaveAttribute(
			'aria-valuenow',
			String(Math.round(20 * Math.log10(0.5)))
		);
		expect(screen.getByRole('button', { name: 'Пауза' })).toBeEnabled();
		expect(screen.getByRole('button', { name: 'Остановить запись' })).toBeEnabled();
		expect(screen.getByRole('button', { name: 'К тексту' })).toBeEnabled();
		expect(screen.getByRole('button', { name: 'Параметры записи' })).toBeDisabled();
		expect(screen.getByRole('meter', { name: 'Уровень микрофона' }).querySelectorAll('i.lit')).toHaveLength(16);
		expect(screen.getByRole('meter', { name: 'Уровень системы' }).querySelectorAll('i.lit')).toHaveLength(22);
	});

	it('paused: resume replaces pause and the timer stays readable', () => {
		render(CaptureBar, { ...base, recording: true, paused: true, elapsedMs: 12_000 });
		expect(screen.getByTestId('capture-bar')).toHaveAttribute('data-state', 'paused');
		expect(screen.getByRole('status')).toHaveTextContent('Пауза');
		expect(screen.getByText('00:00:12')).toBeInTheDocument();
		expect(screen.getByTestId('capture-bar').querySelectorAll('.signal-track i.lit')).toHaveLength(0);
		for (const meter of screen.getAllByRole('meter')) expect(meter).toHaveAttribute('aria-valuenow', '-60');
		expect(screen.getByRole('button', { name: 'Продолжить' })).toBeEnabled();
		expect(screen.queryByRole('button', { name: 'Пауза' })).not.toBeInTheDocument();
	});

	it('finalizing: explicit label and disabled capture actions', () => {
		render(CaptureBar, {
			...base,
			locale: 'en',
			recording: true,
			finalizing: true,
			elapsedMs: 3_000,
			hasSession: true
		});
		expect(screen.getByTestId('capture-bar')).toHaveAttribute('data-state', 'finalizing');
		expect(screen.getByRole('status')).toHaveTextContent('Finishing…');
		expect(screen.getByRole('button', { name: 'Pause' })).toBeDisabled();
		expect(screen.getByRole('button', { name: 'Stop recording' })).toBeDisabled();
		expect(screen.getByRole('button', { name: 'Recording options' })).toBeDisabled();
	});

	it('keeps real model and provider labels on the instrument', () => {
		render(CaptureBar, { ...base, modelLabel: 'GigaAM v3 · INT8', gpuLabel: 'CUDA · RTX', gpuActive: true });
		expect(screen.getByText('GigaAM v3 · INT8')).toBeInTheDocument();
		expect(screen.getByText('CUDA · RTX')).toBeInTheDocument();
	});

	it('options trigger exposes popover wiring and delegates clicks', async () => {
		const onoptions = vi.fn();
		render(CaptureBar, { ...base, optionsOpen: true, onoptions });
		const trigger = document.querySelector('[data-capture-options-trigger]') as HTMLElement;
		expect(trigger).toHaveAttribute('aria-expanded', 'true');
		expect(trigger).toHaveAttribute('aria-controls', 'recording-options-popover');
		expect(trigger).toHaveAttribute('aria-label', 'Параметры записи');
		await fireEvent.click(trigger);
		expect(onoptions).toHaveBeenCalledTimes(1);
	});
});
