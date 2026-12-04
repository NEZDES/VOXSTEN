import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import Page from './+page.svelte';
import * as browserStorage from '../lib/browser-storage';

function drawing(svg: string): string {
	return svg
		.replace(/<!--[\s\S]*?-->/g, '')
		.replace(/\s(?:width|height)="[^"]*"/g, '')
		.replace(/>\s+</g, '><')
		.replace(/\s+/g, ' ')
		.trim();
}

const { invoke, open, save, revealItemInDir, openUrl, onDragDropEvent, listen } = vi.hoisted(() => ({
	invoke: vi.fn(),
	listen: vi.fn().mockResolvedValue(() => {}),
	open: vi.fn(),
	save: vi.fn(),
	revealItemInDir: vi.fn(),
	openUrl: vi.fn(),
	onDragDropEvent: vi.fn().mockResolvedValue(() => {})
}));

vi.mock('@tauri-apps/api/core', () => ({
	invoke,
	convertFileSrc: (path: string) => `asset://${path}`
}));
vi.mock('@tauri-apps/api/webview', () => ({
	getCurrentWebview: () => ({ onDragDropEvent })
}));
vi.mock('@tauri-apps/api/event', () => ({ listen }));
vi.mock('@tauri-apps/plugin-dialog', () => ({ open, save }));
vi.mock('@tauri-apps/plugin-opener', () => ({ revealItemInDir, openUrl }));

type Item = {
	id: string;
	kind: 'file' | 'live';
	source_filename: string;
	source_path: string;
	created_ms: number;
	status: string;
	completed_chunks: number;
};

const historyItem: Item = {
	id: 'tx-1',
	kind: 'file',
	source_filename: 'meeting.wav',
	source_path: 'C:\\audio\\meeting.wav',
	created_ms: 1_700_000_000_000,
	status: 'completed',
	completed_chunks: 1
};

function mockBackend(options: { installed?: boolean; items?: Item[] } = {}) {
	const installed = options.installed ?? true;
	const items = options.items ?? [];
	invoke.mockImplementation(async (command: string) => {
		switch (command) {
			case 'list_history': return items;
			case 'load_organization': return [];
			case 'list_queue': return [];
			case 'model_status': return { installed, downloading: false, downloaded_bytes: 0, total_bytes: 227_222_878, error: null };
			case 'list_microphones': return ['Test microphone'];
			case 'live_status': return null;
			case 'runtime_telemetry': return null;
			case 'get_segments': return [{ id: 'tx-1:0', index: 0, start_seconds: 1.25, end_seconds: 2.5, text: 'Проверочный текст', source_track: 'file' }];
			case 'session_audio_files': return [];
			default: return undefined;
		}
	});
}

describe('GigaAM page', () => {
	async function openCaptureOptions() {
		const bar = await screen.findByRole('region', { name: 'Панель записи' });
		await fireEvent.click(within(bar).getByRole('button', { name: 'Параметры записи' }));
		return screen.getByRole('dialog', { name: 'Параметры записи' });
	}
	it('shows the compiled release version in the workstation rail', () => {
		mockBackend();
		render(Page);
		expect(document.querySelector('.app-rail .rail-version')).toHaveTextContent(__APP_VERSION__);
	});
	it('starts and health-checks the sidecar automatically when selecting its model', async () => {
		mockBackend();
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => {
			if (command === 'list_asr_models') return { selected: 'v3_e2e_ctc.int8', variants: [
				{ id: 'v3_e2e_ctc.int8', precision: 'int8', backend: 'native', installed: true, total_bytes: 1 },
				{ id: 'v3_e2e_rnnt', precision: 'fp32', backend: 'onnx-asr-sidecar', installed: true, total_bytes: 1 }
			] };
			if (command === 'install_asr_sidecar') return { installed: true, running: true, providers: ['CPUExecutionProvider'], sidecar_dir: 'sidecar', python_path: 'python', error: null };
			return backend(command, ...args);
		});
		render(Page);
		await openSettingsTab('Модели распознавания');
		const modelCard = (await screen.findByText('v3_e2e_rnnt', { selector: 'code.tech' })).closest<HTMLElement>('.module')!;
		await fireEvent.click(within(modelCard).getByRole('button', { name: /^Выбрать/ }));
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('install_asr_sidecar'));
		expect(invoke).toHaveBeenCalledWith('select_asr_model', { variant: 'v3_e2e_rnnt' });
	});
	it('keeps restored Home scenarios and one global toolbar with shared options', async () => {
		mockBackend();
		render(Page);
		const homeCapture = await screen.findByRole('region', { name: 'Запись и импорт' });
		expect(screen.getByRole('region', { name: 'Панель записи' })).toHaveAttribute('data-state', 'idle');
		expect(within(homeCapture).getByRole('button', { name: /^Системный звук/ })).toBeInTheDocument();
		expect(screen.queryByRole('combobox', { name: 'Тип источника' })).not.toBeInTheDocument();
		await fireEvent.click(within(homeCapture).getByRole('button', { name: 'Параметры записи' }));
		expect(screen.getAllByRole('dialog', { name: 'Параметры записи' })).toHaveLength(1);
		expect(screen.getAllByRole('combobox', { name: 'Тип источника' })).toHaveLength(1);
	});
	it('keeps raw recording errors inside collapsed diagnostics', async () => {
		mockBackend();
		const backend = invoke.getMockImplementation()!;
		const dump = 'CUDAExecutionProvider failure\nC:\\private\\runtime\\cudnn64_9.dll\nStack backtrace: 0xDEADBEEF';
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => {
			if (command === 'start_live') throw new Error(dump);
			return backend(command, ...args);
		});
		render(Page);
		await waitFor(() => expect(screen.queryByText('Требуется модель распознавания')).not.toBeInTheDocument());
		await fireEvent.click(await screen.findByRole('button', { name: 'Записать' }));
		await screen.findByText('Запись не началась.');
		const details = screen.getByText(/0xDEADBEEF/).closest('details');
		expect(details).not.toBeNull();
		expect(details).not.toHaveAttribute('open');
		expect(screen.queryByText(dump, { selector: '.recorder-failure-message' })).not.toBeInTheDocument();
	});
	it('bulk deletes with one confirmation without leaving the filtered library', async () => {
		const items = [historyItem, { ...historyItem, id: 'tx-2', source_filename: 'meeting-two.wav' }, { ...historyItem, id: 'tx-3', source_filename: 'keep.wav' }];
		mockBackend({ items });
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, args: { id?: string; query?: string } = {}) => {
			if (command === 'search_history') return items.filter(item => item.source_filename.includes(args.query ?? ''));
			if (command === 'delete_history') { const index = items.findIndex(item => item.id === args.id); if (index >= 0) items.splice(index, 1); return; }
			return backend(command, args);
		});
		render(Page);
		await fireEvent.click(await screen.findByRole('button', { name: 'История' }));
		const search = await screen.findByRole('textbox', { name: 'Поиск в истории' });
		await fireEvent.input(search, { target: { value: 'meeting' } });
		const main = document.querySelector('main')!;
		main.scrollTop = 180;
		await fireEvent.click(screen.getByRole('checkbox', { name: 'Выбрать запись: meeting.wav' }));
		await fireEvent.click(screen.getByRole('checkbox', { name: 'Выбрать запись: meeting-two.wav' }));
		await fireEvent.click(screen.getByRole('button', { name: 'Удалить выбранные (2)' }));
		const dialog = screen.getByRole('dialog', { name: 'Удалить' });
		await fireEvent.click(within(dialog).getByRole('button', { name: 'Удалить' }));
		await waitFor(() => expect(invoke.mock.calls.filter(([command]) => command === 'delete_history')).toHaveLength(2));
		await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Удалить' })).not.toBeInTheDocument());
		expect(search).toHaveValue('meeting');
		expect(main.scrollTop).toBe(180);
		expect(screen.getByRole('region', { name: 'История записей' })).toBeInTheDocument();
		expect(items.map(item => item.id)).toEqual(['tx-3']);
	});
	it('keeps failed bulk-deletion entries selected for retry and never deletes active rows', async () => {
		const items = [{ ...historyItem, status: 'failed' }, { ...historyItem, id: 'tx-2', source_filename: 'failed-two.wav' }, { ...historyItem, id: 'active', source_filename: 'active.wav', status: 'transcribing' }];
		mockBackend({ items });
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, args: { id?: string } = {}) => {
			if (command === 'delete_history') {
				if (args.id === 'tx-2') throw new Error('Deletion failed');
				items.splice(items.findIndex(item => item.id === args.id), 1); return;
			}
			return backend(command, args);
		});
		render(Page);
		await fireEvent.click(await screen.findByRole('button', { name: 'История' }));
		await fireEvent.click(await screen.findByRole('checkbox', { name: 'Выбрать все доступные записи' }));
		expect(screen.getByRole('checkbox', { name: 'Выбрать запись: active.wav' })).toBeDisabled();
		await fireEvent.click(screen.getByRole('button', { name: 'Удалить выбранные (2)' }));
		await fireEvent.click(within(screen.getByRole('dialog', { name: 'Удалить' })).getByRole('button', { name: 'Удалить' }));
		await waitFor(() => expect(screen.queryByRole('dialog', { name: 'Удалить' })).not.toBeInTheDocument());
		expect(screen.getByRole('checkbox', { name: 'Выбрать запись: failed-two.wav' })).toBeChecked();
		expect(invoke).not.toHaveBeenCalledWith('delete_history', { id: 'active' });
		expect(items.map(item => item.id)).toEqual(['tx-2', 'active']);
	});
	it("downloads an optional ASR variant without implicitly selecting it", async () => {
		mockBackend();
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => {
			if (command === "list_asr_models") return { selected: "v3_e2e_ctc.int8", variants: [
				{ id: "v3_e2e_ctc.int8", precision: "int8", total_bytes: 227222878, installed: true },
				{ id: "v3_e2e_ctc.fp32", precision: "fp32", total_bytes: 888279610, installed: false }
			] };
			return backend(command, ...args);
		});
		render(Page);
		await openSettingsTab('Модели распознавания');
		await fireEvent.click(await screen.findByRole("button", { name: /^Загрузить .*FP32/ }));
		expect(invoke).toHaveBeenCalledWith("download_model", { variant: "v3_e2e_ctc.fp32" });
		expect(invoke).not.toHaveBeenCalledWith("select_asr_model", expect.anything());
	});
	it('shows human model guidance separately from technical specifications', async () => {
		mockBackend();
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => {
			if (command === 'list_asr_models') return { selected: 'v3_e2e_ctc.int8', variants: [
				{ id: 'v3_e2e_ctc.int8', precision: 'int8', recommended_use: 'Для повседневных русских записей.', vram_hint_mb: 450, total_bytes: 227222878, installed: true },
				{ id: 'v3_e2e_ctc.fp32', precision: 'fp32', recommended_use: 'Для сравнения на той же записи.', vram_hint_mb: 1400, total_bytes: 888279610, installed: false }
			] };
			return backend(command, ...args);
		});
		render(Page);
		await openSettingsTab('Модели распознавания');
		expect(await screen.findByText('Для повседневных русских записей.')).toHaveClass('module-purpose');
		expect(screen.getByText('Для сравнения на той же записи.')).toHaveClass('module-purpose');
		const compact = within(screen.getByText('v3_e2e_ctc.int8', { selector: 'code.tech' }).closest<HTMLElement>('.module')!);
		const full = within(screen.getByText('v3_e2e_ctc.fp32', { selector: 'code.tech' }).closest<HTMLElement>('.module')!);
		expect(compact.getByText('227 МБ')).toBeInTheDocument();
		expect(compact.getByText('~450 МБ')).toBeInTheDocument();
		expect(full.getByText('888 МБ')).toBeInTheDocument();
		expect(full.getByText('~1,4 ГБ')).toBeInTheDocument();
		expect(compact.getByText('VRAM · оценка')).toBeInTheDocument();
		expect(full.getByText('VRAM · оценка')).toBeInTheDocument();
		expect(screen.queryByText('Максимум точности (FP32)')).not.toBeInTheDocument();
	});
	it('runs both installed models for a selected history item and shows the saved comparison', async () => {
		mockBackend({ items: [historyItem] }); const backend = invoke.getMockImplementation()!;
		const variants = [{ id: 'v3_e2e_ctc.int8', precision: 'int8', installed: true }, { id: 'v3_e2e_ctc.fp32', precision: 'fp32', installed: true }];
		const report = { audio_seconds: 5, runs: variants.map((m, index) => ({
			variant_id: m.id, load_seconds: 1, process_seconds: 2, real_time_factor: 0.4,
			transcript: `Модель вариант ${index}`, word_error_rate: null, character_error_rate: null
		})) };
		let saved: typeof report | null = null;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => {
			if (command === 'list_asr_models') return {_selected: '', variants};
			if (command === 'load_asr_comparison') return saved;
			if (command === 'compare_asr_models') return saved = report;
			return backend(command, ...args);
		});
		render(Page);
		await fireEvent.click(await screen.findByTestId('recording-item'));
		await fireEvent.click(await screen.findByRole('button', { name: 'Сравнить модели' }));
		const run = await screen.findByRole('button', { name: 'Начать сравнение' });
		await waitFor(() => expect(run).toBeEnabled());
		await fireEvent.click(run);
		await screen.findByText('Модель вариант 1');
		expect(screen.getByText('Модель вариант 0')).toBeInTheDocument();
		expect(screen.getByText('Проверочный текст')).toBeInTheDocument();
		expect(screen.queryByText(/WER.+%/)).not.toBeInTheDocument();
		expect(invoke).toHaveBeenCalledWith('compare_asr_models', { id: historyItem.id, variants: variants.map(m => m.id), referenceText: null });
		await fireEvent.click(screen.getByRole('button', { name: 'Закрыть сравнение' }));
		await fireEvent.click(screen.getByRole('button', { name: 'Сравнить модели' }));
		expect(await screen.findByText('Модель вариант 1')).toBeInTheDocument();
		expect(invoke.mock.calls.filter(([command]) => command === 'compare_asr_models')).toHaveLength(1);
	});
	it("jumps to a timed transcript passage without starting audio", async () => {
		mockBackend({ items: [historyItem] }); render(Page);
		await fireEvent.click(await screen.findByTestId("recording-item"));
		await screen.findByRole("button", { name: "Проверочный текст" });
		const section = screen.getByRole("navigation", { name: "Навигация по расшифровке" });
		const marker = section.querySelector("a")!;
		const passage = document.getElementById(marker.hash.slice(1));
		expect(passage).toHaveTextContent("Проверочный текст");
		const play = vi.spyOn(document.querySelector("audio")!, "play").mockResolvedValue();
		await fireEvent.click(marker);
		expect(passage).toHaveFocus();
		expect(play).not.toHaveBeenCalled();
	});
	it("keeps the selected transcript and history visible while opening capture controls", async () => {
		mockBackend({ items: [historyItem] }); render(Page);
		const history = await screen.findByRole("tree", { name: "Записи и папки" });
		await fireEvent.click(await screen.findByTestId("recording-item"));
		const transcript = await screen.findByRole("button", { name: "Проверочный текст" });
		await fireEvent.click(within(screen.getByRole('region', { name: 'Панель записи' })).getByRole('button', { name: 'Параметры записи' }));
		expect(history).toBeVisible();
		expect(transcript).toBeVisible();
		const panel = screen.getByRole("dialog", { name: "Параметры записи" });
		await fireEvent.keyDown(panel, { key: "Escape" });
		expect(panel).not.toBeInTheDocument();
		expect(transcript).toBeVisible();
	});
	it('Escape closes phrase editing without deselecting the recording', async () => {
		mockBackend({ items: [historyItem] }); render(Page);
		await fireEvent.click(await screen.findByText('meeting.wav'));
		await fireEvent.click(await screen.findByRole('button', { name: 'Проверочный текст' }));
		const editor = screen.getByRole('textbox', { name: '' });
		await fireEvent.keyDown(editor, { key: 'Escape' });
		expect(screen.getByRole('button', { name: 'Проверочный текст' })).toBeTruthy();
		expect(screen.getByRole('button', { name: 'meeting.wav' })).toBeTruthy();
	});
	it('resumes a paused segment without seeking back to its start', async () => {
		mockBackend({ items: [historyItem] }); render(Page);
		await fireEvent.click(await screen.findByText('meeting.wav'));
		const button = await screen.findByRole('button', { name: 'Слушать / пауза' });
		const audio = document.querySelector('audio')!;
		Object.defineProperty(audio, 'currentTime', { value: 1.8, writable: true, configurable: true });
		let paused = false;
		Object.defineProperty(audio, 'paused', { get: () => paused, configurable: true });
		vi.spyOn(audio, 'pause').mockImplementation(() => { paused = true; });
		const play = vi.spyOn(audio, 'play').mockResolvedValue();
		await fireEvent.click(button);
		await fireEvent.click(button);
		expect(audio.currentTime).toBe(1.8); expect(play).toHaveBeenCalled();
	});
	it('imports an opus extension from native drag and drop', async () => {
		mockBackend(); render(Page); await waitFor(() => expect(onDragDropEvent).toHaveBeenCalled());
		Object.defineProperty(document, 'elementFromPoint', { configurable: true, value: () => null });
		onDragDropEvent.mock.calls.at(-1)![0]({ payload: { type: 'drop', paths: ['C:\\audio\\sample.opus'], position: { x: 1, y: 1 } } });
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('enqueue_files', { paths: ['C:\\audio\\sample.opus'] }));
	});
	it('highlights a grouped transcript while its audio is playing', async () => {
		mockBackend({ items: [historyItem] });
		render(Page);
		await fireEvent.click(await screen.findByText('meeting.wav'));
		const text = await screen.findByRole('button', { name: 'Проверочный текст' });
		const audio = document.querySelector('audio')!;
		Object.defineProperty(audio, 'currentTime', { value: 1.5, configurable: true });
		await fireEvent.timeUpdate(audio);
		expect(text.closest('.segment')).toHaveClass('playing');
	});
	it('opens model settings when transcription with diarization has no model', async () => {
		mockBackend({ items: [historyItem] });
		render(Page);
		await fireEvent.click(await screen.findByText('meeting.wav'));
		await fireEvent.click(screen.getByText('Распознать с диаризацией', { selector: 'button' }));
		await fireEvent.click(screen.getByRole('button', { name: 'Продолжить' }));
		const settings = await screen.findByRole('region', { name: 'Настройки рабочей станции' });
		await fireEvent.click(screen.getByRole('button', { name: 'Модели' }));
		expect(await screen.findByRole('button', { name: /Загрузить модель говорящих/ })).toBeTruthy();
		expect(invoke).not.toHaveBeenCalledWith('retry_transcription', expect.anything());
	});
	it('passes a chosen speaker count without retranscribing a completed recording', async () => {
		mockBackend({ items: [historyItem] }); const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => command === 'installed_diarization_model' ? 'model.onnx' : backend(command, ...args));
		render(Page); await fireEvent.click(await screen.findByText('meeting.wav'));
		await screen.findByText('Проверочный текст');
		await fireEvent.click(screen.getByText('Распознать с диаризацией', { selector: 'button' }));
		await fireEvent.click(document.querySelector('summary[aria-label="Количество говорящих"]')!);
		await fireEvent.click(screen.getByRole('button', { name: '4', hidden: true }));
		await fireEvent.click(screen.getByRole('button', { name: 'Продолжить' }));
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('diarize_recording', { id: historyItem.id, modelPath: 'model.onnx', speakerCount: 4 }));
		expect(invoke).not.toHaveBeenCalledWith('retry_transcription', expect.anything());
	});
	it('keeps microphone and system labels alongside speaker labels', async () => {
		mockBackend({ items: [historyItem] });
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => command === 'get_segments' ? [
			{ id: 'm', index: 0, start_seconds: 0, end_seconds: 1, text: 'Привет.', source_track: 'microphone', speaker_id: 'Speaker 1' },
			{ id: 's', index: 1, start_seconds: 1, end_seconds: 2, text: 'Здравствуйте.', source_track: 'system', speaker_id: 'Speaker 2' }
		] : backend(command, ...args));
		render(Page);
		await fireEvent.click(await screen.findByText('meeting.wav'));
		expect(await screen.findByText('Speaker 1')).toBeTruthy();
		expect(screen.getByText('Speaker 2')).toBeTruthy();
	});
	it('shows speaker labels on imported files', async () => {
		mockBackend({ items: [historyItem] });
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => command === 'get_segments' ? [
			{ id: 'a', index: 0, start_seconds: 0, end_seconds: 1, text: 'Привет.', source_track: 'file', speaker_id: 'Speaker 1' }
		] : backend(command, ...args));
		render(Page);
		await fireEvent.click(await screen.findByText('meeting.wav'));
		expect(await screen.findByText('Speaker 1')).toBeTruthy();
	});
	it('groups phrase fragments without changing their editable segments', async () => {
		mockBackend({ items: [historyItem] });
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => command === 'get_segments' ? [
			{ id: 'a', index: 0, start_seconds: 1, end_seconds: 2, text: 'Начало фразы', source_track: 'file' },
			{ id: 'b', index: 1, start_seconds: 2, end_seconds: 3, text: 'её окончание.', source_track: 'file' },
			{ id: 'c', index: 2, start_seconds: 3, end_seconds: 4, text: 'Другая фраза.', source_track: 'file' }
		] : backend(command, ...args));
		render(Page);
		await fireEvent.click(await screen.findByText('meeting.wav'));
		await fireEvent.click(await screen.findByRole('button', { name: 'Начало фразы её окончание. Другая фраза.' }));
		expect((document.querySelector('textarea') as HTMLTextAreaElement).value).toBe('Начало фразы её окончание. Другая фраза.');
	});
	it('does not show one recording’s summary duration on another recording', async () => {
		const second = { ...historyItem, id: 'tx-2', source_filename: 'second.wav' };
		mockBackend({ items: [historyItem, second] }); const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => {
			if (command === 'summarize_ollama') return 'Summary';
			if (command === 'load_summary') return '';
			return backend(command, ...args);
		});
		render(Page); await fireEvent.click(await screen.findByText('meeting.wav'));
		await fireEvent.click(await screen.findByRole('switch'));
		await fireEvent.click(await screen.findByRole('button', { name: 'Суммаризовать' }));
		expect(await screen.findByText(/Время суммаризации/)).toBeTruthy();
		await fireEvent.click(await screen.findByText('second.wav'));
		await waitFor(() => expect(screen.queryByText(/Время суммаризации/)).toBeNull());
	});
	it('uses the meeting preset without replacing the raw transcript', async () => {
		mockBackend({ items: [historyItem] }); const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => command === 'summarize_ollama' ? 'Тестовый протокол' : backend(command, ...args));
		render(Page);
		await fireEvent.click(await screen.findByText('meeting.wav'));
		await screen.findByText('Проверочный текст');
		await fireEvent.click(await screen.findByRole('switch'));
		await fireEvent.change(screen.getByRole('combobox', { name: 'Обработка текста' }), { target: { value: 'meeting' } });
		await fireEvent.click(screen.getByRole('button', { name: 'Суммаризовать' }));
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('summarize_ollama', expect.objectContaining({ id: 'tx-1', prompt: expect.stringContaining('протокол совещания') })));
		await fireEvent.click(screen.getByRole('switch'));
		expect(await screen.findByText('Проверочный текст')).toBeInTheDocument();
	});
	it('persists the prompt and sends it to the selected summary runtime', async () => {
		localStorage.removeItem('gigaam-summary-prompt');
		mockBackend({ items: [historyItem] }); const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => command === 'summarize_ollama' ? 'Summary' : backend(command, ...args));
		const first = render(Page); await fireEvent.click(await screen.findByText('meeting.wav'));
		await fireEvent.click(await screen.findByRole('switch'));
		await fireEvent.click(screen.getByRole('button', { name: 'Промпт' }));
		await fireEvent.input(screen.getByLabelText('Промпт суммаризации'), { target: { value: 'Составь план' } });
		await fireEvent.click(screen.getByRole('button', { name: 'Суммаризовать' }));
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('summarize_ollama', expect.objectContaining({ prompt: 'Составь план' })));
		first.unmount(); render(Page); await fireEvent.click(await screen.findByText('meeting.wav'));
		await fireEvent.click(await screen.findByRole('switch')); await fireEvent.click(screen.getByRole('button', { name: 'Промпт' }));
		expect((screen.getByLabelText('Промпт суммаризации') as HTMLTextAreaElement).value).toBe('Составь план');
		localStorage.removeItem('gigaam-summary-prompt');
	});
	it('stops the summary belonging to the active recording', async () => {
		mockBackend({ items: [historyItem] }); const backend = invoke.getMockImplementation()!;
		let rejectSummary!: (error: Error) => void;
		invoke.mockImplementation((command: string, ...args: unknown[]) => {
			if (command === 'summarize_ollama') return new Promise((_resolve, reject) => { rejectSummary = reject; });
			if (command === 'cancel_summary') { rejectSummary(new Error('cancelled')); return Promise.resolve(); }
			return backend(command, ...args);
		});
		render(Page); await fireEvent.click(await screen.findByText('meeting.wav')); await fireEvent.click(await screen.findByRole('switch'));
		await fireEvent.click(await screen.findByRole('button', { name: 'Суммаризовать' }));
		await fireEvent.click(await screen.findByRole('button', { name: 'Стоп' }));
		expect(invoke).toHaveBeenCalledWith('cancel_summary', { id: historyItem.id });
		await waitFor(() => expect(screen.queryByRole('button', { name: 'Стоп' })).toBeNull());
	});
	it('clears the current summary without clearing the transcript', async () => {
		mockBackend({ items: [historyItem] }); const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => command === 'load_summary' ? 'Existing summary' : backend(command, ...args));
		render(Page); await fireEvent.click(await screen.findByText('meeting.wav'));
		await fireEvent.click(await screen.findByRole('switch')); await screen.findByText('Existing summary');
		await fireEvent.click(screen.getByRole('button', { name: 'Очистить' }));
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('save_summary', { id: historyItem.id, text: '' }));
		expect(invoke).not.toHaveBeenCalledWith('clear_transcript', expect.anything());
	});
	it('restores a saved Ollama model without replacing it when the list loads', async () => {
		localStorage.setItem('gigaam-summary-settings', JSON.stringify({ source: 'ollama', endpoint: 'https://example.invalid/v1', model: '', ollama: 'custom:latest', gguf: '' }));
		mockBackend();
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => command === 'list_summary_models' ? ['other:latest', 'custom:latest'] : backend(command, ...args));
		render(Page);
		await openSettingsTab('Саммаризация');
		const picker = screen.getByLabelText('Модель Ollama');
		expect(picker.textContent).toContain('custom:latest');
		await fireEvent.click(screen.getByRole('button', { name: 'Обновить' }));
		await waitFor(() => expect(screen.getByText('other:latest')).toBeTruthy());
		expect(picker.textContent).toContain('custom:latest');
		await fireEvent.input(screen.getByPlaceholderText('Поиск модели'), { target: { value: 'other' } });
		expect(picker.textContent).toContain('custom:latest');
		localStorage.removeItem('gigaam-summary-settings');
	});
	it('saves the selected Ollama model and restores it after remount', async () => {
		localStorage.removeItem('gigaam-summary-settings');
		mockBackend(); const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => command === 'list_summary_models' ? ['model-one', 'model-two'] : backend(command, ...args));
		const first = render(Page);
		await openSettingsTab('Саммаризация');
		await fireEvent.click(screen.getByRole('button', { name: 'Обновить' }));
		await waitFor(() => expect(screen.getByText('model-two')).toBeTruthy());
		await fireEvent.click(screen.getByLabelText('Модель Ollama')); await fireEvent.click(screen.getByText('model-two'));
		await fireEvent.click(screen.getByRole('button', { name: 'Сохранить' }));
		expect(JSON.parse(localStorage.getItem('gigaam-summary-settings')!).ollama).toBe('model-two');
		first.unmount(); render(Page);
		await openSettingsTab('Саммаризация');
		expect(screen.getByLabelText('Модель Ollama').textContent).toContain('model-two');
		localStorage.removeItem('gigaam-summary-settings');
	});
	it('preserves the saved Ollama model if refresh returns no models', async () => {
		localStorage.setItem('gigaam-summary-settings', JSON.stringify({ source: 'ollama', endpoint: 'https://example.invalid/v1', model: '', ollama: 'saved:latest', gguf: '' }));
		mockBackend(); const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => command === 'list_summary_models' ? [] : backend(command, ...args));
		render(Page);
		await openSettingsTab('Саммаризация');
		await fireEvent.click(screen.getByRole('button', { name: 'Обновить' }));
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('list_summary_models'));
		expect(screen.getByLabelText('Модель Ollama').textContent).toContain('saved:latest');
	});
	it('restores API settings and cancels edits without storing a secret', async () => {
		localStorage.setItem('gigaam-summary-settings', JSON.stringify({ source: 'api', endpoint: 'https://example.invalid/v1', model: 'saved-model', ollama: 'local-model', gguf: 'local.gguf' }));
		mockBackend(); render(Page);
		await openSettingsTab('Саммаризация');
		const endpoint = screen.getByLabelText('Адрес API') as HTMLInputElement;
		expect(endpoint.value).toBe('https://example.invalid/v1');
		await fireEvent.input(endpoint, { target: { value: 'https://changed.invalid/v1' } });
		await fireEvent.input(screen.getByLabelText('Ключ API'), { target: { value: 'example-secret-value' } });
		await fireEvent.click(screen.getByRole('button', { name: 'Отмена' }));
		expect(localStorage.getItem('gigaam-summary-settings')).not.toContain('example-secret-value');
		await openSettingsTab('Саммаризация');
		expect((screen.getByLabelText('Адрес API') as HTMLInputElement).value).toBe('https://example.invalid/v1');
		localStorage.removeItem('gigaam-summary-settings');
	});
	it('saves a selected GGUF path and restores it after remount', async () => {
		mockBackend(); open.mockResolvedValueOnce('C:\\models\\example.gguf');
		const first = render(Page);
		await openSettingsTab('Саммаризация');
		await fireEvent.click(screen.getByLabelText('Источник суммаризации')); await fireEvent.click(screen.getByText('GGUF · локально'));
		await fireEvent.click(screen.getByRole('button', { name: 'Выбрать' }));
		await waitFor(() => expect((screen.getByLabelText('Файл модели') as HTMLInputElement).value).toBe('C:\\models\\example.gguf'));
		await fireEvent.click(screen.getByRole('button', { name: 'Сохранить' }));
		first.unmount(); render(Page);
		await openSettingsTab('Саммаризация');
		expect((screen.getByLabelText('Файл модели') as HTMLInputElement).value).toBe('C:\\models\\example.gguf');
	});
	it('cancels GGUF selection without changing persisted model', async () => {
		localStorage.setItem('gigaam-summary-settings', JSON.stringify({ source: 'gguf', endpoint: 'https://example.invalid/v1', model: '', ollama: 'local-model', gguf: 'C:\\models\\original.gguf' }));
		mockBackend(); open.mockResolvedValueOnce('C:\\models\\replacement.gguf'); render(Page);
		await openSettingsTab('Саммаризация');
		await fireEvent.click(screen.getByRole('button', { name: 'Выбрать' }));
		await waitFor(() => expect((screen.getByLabelText('Файл модели') as HTMLInputElement).value).toBe('C:\\models\\replacement.gguf'));
		await fireEvent.click(screen.getByRole('button', { name: 'Отмена' }));
		expect(JSON.parse(localStorage.getItem('gigaam-summary-settings')!).gguf).toBe('C:\\models\\original.gguf');
		await openSettingsTab('Саммаризация');
		expect((screen.getByLabelText('Файл модели') as HTMLInputElement).value).toBe('C:\\models\\original.gguf');
	});
	it('keeps the settings dialog open when credential storage fails', async () => {
		localStorage.setItem('gigaam-summary-settings', JSON.stringify({ source: 'api', endpoint: 'https://example.invalid/v1', model: 'saved-model', ollama: 'local', gguf: '' }));
		mockBackend(); const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => { if (command === 'set_summary_api_key') throw new Error('store unavailable'); return backend(command, ...args); });
		render(Page);
		await openSettingsTab('Саммаризация');
		await fireEvent.input(screen.getByLabelText('Ключ API'), { target: { value: 'test-key' } });
		await fireEvent.click(screen.getByRole('button', { name: 'Сохранить' }));
		await waitFor(() => expect(screen.getByText('Не удалось сохранить настройки')).toBeTruthy());
		expect(screen.getByLabelText('Ключ API')).toBeTruthy();
		expect(localStorage.getItem('gigaam-summary-settings')).not.toContain('test-key');
	});
	it('saves an API model without persisting its key in browser storage', async () => {
		mockBackend();
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => command === 'list_summary_api_models' ? ['demo-model'] : backend(command, ...args));
		const first = render(Page);
		await openSettingsTab('Саммаризация');
		await fireEvent.click(screen.getByLabelText('Источник суммаризации')); await fireEvent.click(screen.getByText('OpenAI-совместимый API'));
		await fireEvent.input(screen.getByLabelText('Адрес API'), { target: { value: 'https://example.invalid/v1' } });
		await fireEvent.input(screen.getByLabelText('Ключ API'), { target: { value: 'test-secret' } });
		await fireEvent.click(screen.getByRole('button', { name: 'Проверить подключение и получить модели' }));
		await waitFor(() => expect(screen.getByText('demo-model')).toBeTruthy());
		await fireEvent.click(screen.getByLabelText('Модель API')); await fireEvent.click(screen.getByRole('button', { name: 'demo-model', hidden: true }));
		await fireEvent.click(screen.getByRole('button', { name: 'Сохранить' }));
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('set_summary_api_key', { key: 'test-secret', endpoint: 'https://example.invalid/v1' }));
		expect(localStorage.getItem('gigaam-summary-settings')).not.toContain('test-secret');
		first.unmount(); render(Page);
		await openSettingsTab('Саммаризация');
		expect((screen.getByLabelText('Адрес API') as HTMLInputElement).value).toBe('https://example.invalid/v1');
		expect(screen.getByLabelText('Модель API').textContent).toContain('demo-model');
	});
	it('filters API models without changing the selected model', async () => {
		localStorage.setItem('gigaam-summary-settings', JSON.stringify({ source: 'api', endpoint: 'https://example.invalid/v1', model: 'model-a', ollama: 'local', gguf: '' }));
		mockBackend();
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => command === 'list_summary_api_models' ? ['model-a', 'model-b'] : backend(command, ...args));
		render(Page);
		await openSettingsTab('Саммаризация');
		await fireEvent.click(screen.getByRole('button', { name: 'Проверить подключение и получить модели' }));
		await waitFor(() => expect(screen.getByText('model-b')).toBeTruthy());
		await fireEvent.input(screen.getByPlaceholderText('Поиск модели'), { target: { value: 'model-b' } });
		expect(screen.getByLabelText('Модель API').textContent).toContain('model-a');
	});
	it('does not replace a saved API model missing from a refreshed list', async () => {
		localStorage.setItem('gigaam-summary-settings', JSON.stringify({ source: 'api', endpoint: 'https://example.invalid/v1', model: 'previous-model', ollama: 'local', gguf: '' }));
		mockBackend(); const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => command === 'list_summary_api_models' ? ['another-model'] : backend(command, ...args));
		render(Page);
		await openSettingsTab('Саммаризация');
		await fireEvent.click(screen.getByRole('button', { name: 'Проверить подключение и получить модели' }));
		await waitFor(() => expect(screen.getByText('another-model')).toBeTruthy());
		expect(screen.getByLabelText('Модель API').textContent).toContain('previous-model');
	});
	it('ignores a late API model response after settings are cancelled', async () => {
		localStorage.setItem('gigaam-summary-settings', JSON.stringify({ source: 'api', endpoint: 'https://example.invalid/v1', model: 'saved-model', ollama: 'local', gguf: '' }));
		mockBackend(); const backend = invoke.getMockImplementation()!;
		let resolveModels!: (models: string[]) => void;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => command === 'list_summary_api_models' ? new Promise<string[]>((resolve) => { resolveModels = resolve; }) : backend(command, ...args));
		render(Page);
		await openSettingsTab('Саммаризация');
		await fireEvent.click(screen.getByRole('button', { name: 'Проверить подключение и получить модели' }));
		await fireEvent.click(screen.getByRole('button', { name: 'Отмена' }));
		resolveModels(['late-model']);
		await openSettingsTab('Саммаризация');
		expect(screen.queryByText('late-model')).toBeNull();
		expect(screen.getByLabelText('Модель API').textContent).toContain('saved-model');
	});
	it('shows both concurrent Drive branches without overwriting automatically', async () => {
		vi.spyOn(window, 'confirm').mockReturnValue(true);
		mockBackend({ items: [historyItem] });
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => {
			if (command === 'google_drive_tree') return { snapshots: await invoke('google_drive_snapshots'), branches: await invoke('google_drive_branches') };
			if (command === 'google_drive_connected') return true;
			if (command === 'google_drive_restore') return 'tx-1';
			if (command === 'google_drive_snapshots') return [{ id: 'left-file', name: 'Left snapshot' }, { id: 'right-file', name: 'Right snapshot' }];
			if (command === 'google_drive_branches') return [{ file_id: 'left-file', original_id: 'original', revision: 'left', concurrent: true }, { file_id: 'right-file', original_id: 'original', revision: 'right', concurrent: true }];
			return backend(command, ...args);
		});
		render(Page);
		await fireEvent.click(await screen.findByText('meeting.wav'));
		await fireEvent.click(await screen.findByRole('button', { name: 'Google Drive' }));
		expect(await screen.findAllByText('Конкурирующие версии — обе сохранены')).toHaveLength(2);
		expect(screen.getAllByRole('button', { name: 'Восстановить эту версию отдельно' })).toHaveLength(2);
		expect(invoke).not.toHaveBeenCalledWith('google_drive_restore', expect.anything());
		await fireEvent.click(screen.getAllByRole('button', { name: 'Восстановить эту версию отдельно' })[0]);
		await fireEvent.click(await screen.findByRole('button', { name: 'Опубликовать как решение конфликта' }));
		expect(invoke).not.toHaveBeenCalledWith('google_drive_resolve', expect.anything());
		await fireEvent.click(screen.getByRole('button', { name: /^Опубликовать$/ }));
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('google_drive_resolve', { id: 'tx-1', parents: ['left', 'right'] }));
	});
	it('does not keep stale Drive snapshots after a failed refresh', async () => {
		mockBackend({ items: [historyItem] });
		const backend = invoke.getMockImplementation()!;
		let fail = false;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => {
			if (command === 'google_drive_tree') return { snapshots: await invoke('google_drive_snapshots'), branches: await invoke('google_drive_branches') };
			if (command === 'google_drive_connected') return true;
			if (command === 'google_drive_snapshots') { if (fail) throw new Error('discovery failed'); return [{ id: 'snapshot', name: 'old-backup.json' }]; }
			if (command === 'google_drive_branches') return [];
			return backend(command, ...args);
		});
		render(Page);
		await fireEvent.click(await screen.findByRole('button', { name: 'Google Drive' }));
		expect(await screen.findByText(/old-backup\.json/)).toBeTruthy();
		fail = true;
		await fireEvent.click(screen.getByRole('button', { name: 'Обновить' }));
		await waitFor(() => expect(screen.queryByText(/old-backup\.json/)).toBeNull());
		expect(screen.getAllByText(/discovery failed/).length).toBeGreaterThan(0);
		expect(screen.queryByText('Резервных копий не найдено')).toBeNull();
	});
	it('queues selected local recordings through the durable Drive command', async () => {
		mockBackend({ items: [historyItem] }); const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => {
			if (command === 'google_drive_connected') return true;
			if (command === 'google_drive_tree') return { snapshots: [], branches: [] };
			if (command === 'google_drive_restored_ids' || command === 'google_drive_local_lineage') return {};
			return backend(command, ...args);
		});
		render(Page); await fireEvent.click(await screen.findByText('meeting.wav')); await fireEvent.click(await screen.findByRole('button', { name: 'Google Drive' }));
		await fireEvent.click(await screen.findByRole('checkbox', { name: /meeting\.wav/ }));
		await fireEvent.click(screen.getByRole('button', { name: 'Отправить выбранное' }));
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('google_drive_upload', { id: 'tx-1' }));
	});
	it('shows empty remote folders from a validated snapshot organization', async () => {
		mockBackend({ items: [historyItem] }); const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => {
			if (command === 'google_drive_tree') return { snapshots: await invoke('google_drive_snapshots'), branches: await invoke('google_drive_branches') };
			if (command === 'google_drive_connected') return true;
			if (command === 'google_drive_snapshots') return [{ id: 'snapshot', name: 'backup.json' }];
			if (command === 'google_drive_branches') return [{ file_id: 'snapshot', original_id: 'original', revision: 'r1', concurrent: false, name: 'audio', organization_recording_id: 'original', organization: [{ id: 'folder', kind: 'folder', parent_id: null, name: 'Empty folder', position: 0 }] }];
			if (command === 'google_drive_restored_ids' || command === 'google_drive_local_lineage') return {};
			return backend(command, ...args);
		});
		render(Page); await fireEvent.click(await screen.findByText('meeting.wav')); await fireEvent.click(await screen.findByRole('button', { name: 'Google Drive' }));
		expect(await screen.findByText(/Empty folder/)).toBeTruthy();
	});
	it('keeps an empty nested folder visible alongside conflicting snapshots', async () => {
		mockBackend({ items: [historyItem] }); const backend = invoke.getMockImplementation()!;
		const organization = [
			{ id: 'parent', kind: 'folder', parent_id: null, name: 'Parent', position: 0 },
			{ id: 'empty', kind: 'folder', parent_id: 'parent', name: 'Empty nested', position: 0 }
		];
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => {
			if (command === 'google_drive_connected') return true;
			if (command === 'google_drive_tree') return {
				snapshots: [{ id: 'left', name: 'left.json' }, { id: 'right', name: 'right.json' }],
				branches: ['left', 'right'].map((id) => ({ file_id: id, original_id: 'original', revision: id, concurrent: true, is_head: true, organization }))
			};
			if (command === 'google_drive_restored_ids' || command === 'google_drive_local_lineage') return {};
			return backend(command, ...args);
		});
		render(Page); await fireEvent.click(await screen.findByRole('button', { name: 'Google Drive' }));
		expect(await screen.findAllByText('Конкурирующие версии — обе сохранены')).toHaveLength(2);
		expect(screen.getAllByText(/Parent \/ Empty nested/)).toHaveLength(2);
		expect(invoke).not.toHaveBeenCalledWith('google_drive_restore', expect.anything());
	});
	it('opens Drive as a screen and returns to recordings', async () => {
		mockBackend({ items: [historyItem] }); const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => {
			if (command === 'google_drive_connected') return true;
			if (command === 'google_drive_tree') return { snapshots: [], branches: [] };
			if (command === 'google_drive_restored_ids' || command === 'google_drive_local_lineage') return {};
			return backend(command, ...args);
		});
		render(Page);
		await fireEvent.click(await screen.findByRole('button', { name: 'Google Drive' }));
		expect(await screen.findByRole('region', { name: 'Google Drive backups' })).toBeTruthy();
		expect(screen.queryByRole('dialog', { name: 'Google Drive backups' })).toBeNull();
		await fireEvent.click(screen.getByRole('button', { name: /К записям/ }));
		expect(screen.queryByRole('region', { name: 'Google Drive backups' })).toBeNull();
		const library = screen.getByRole('tree', { name: 'Записи и папки' });
		expect(within(library).getByText('meeting.wav')).toBeTruthy();
	});
	it('combines a local recording and its exact Drive revision in one row', async () => {
		mockBackend({ items: [historyItem] }); const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => {
			if (command === 'google_drive_connected') return true;
			if (command === 'google_drive_tree') return { snapshots: [{ id: 'file-1', name: 'snapshot.json' }], branches: [{ file_id: 'file-1', original_id: 'original', revision: 'rev', concurrent: false }] };
			if (command === 'google_drive_local_lineage') return { 'tx-1': { original_id: 'original', revision: 'rev' } };
			if (command === 'google_drive_restored_ids') return {};
			return backend(command, ...args);
		});
		render(Page); await fireEvent.click(await screen.findByText('meeting.wav')); await fireEvent.click(await screen.findByRole('button', { name: 'Google Drive' }));
		expect(await screen.findByLabelText('Версия найдена в Drive, актуальность неизвестна')).toBeTruthy();
		expect(screen.getByRole('checkbox', { name: /Выбрать снимок Drive: snapshot.json/ })).toBeTruthy();
		expect(screen.queryByText(/snapshot.json · снимок Drive/)).toBeNull();
	});
	it('continues a bulk restore after a failure and skips successful copies on retry', async () => {
		vi.spyOn(window, 'confirm').mockReturnValue(true);
		mockBackend({ items: [historyItem] }); const backend = invoke.getMockImplementation()!; let fail = true;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => {
			if (command === 'google_drive_connected') return true;
			if (command === 'google_drive_tree') return { snapshots: [{ id: 'one', name: 'one.json' }, { id: 'two', name: 'two.json' }], branches: [] };
			if (command === 'google_drive_restored_ids' || command === 'google_drive_local_lineage') return {};
			if (command === 'google_drive_restore') { const id = (args[0] as { fileId: string }).fileId; if (id === 'one' && fail) throw new Error('network'); return `local-${id}`; }
			return backend(command, ...args);
		});
		render(Page); await fireEvent.click(await screen.findByRole('button', { name: 'Google Drive' }));
		await fireEvent.click(await screen.findByRole('checkbox', { name: /one\.json/ }));
		await fireEvent.click(screen.getByRole('checkbox', { name: /two\.json/ }));
		await fireEvent.click(screen.getByRole('button', { name: 'Скачать выбранное' }));
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('google_drive_restore', { fileId: 'two' }));
		expect(await screen.findByText(/Восстановлено: 1, ошибок: 1/)).toBeTruthy();
		fail = false; await fireEvent.click(screen.getByRole('button', { name: 'Скачать выбранное' }));
		await waitFor(() => expect(invoke.mock.calls.filter(([command, args]) => command === 'google_drive_restore' && args?.fileId === 'one')).toHaveLength(2));
		expect(invoke.mock.calls.filter(([command, args]) => command === 'google_drive_restore' && args?.fileId === 'two')).toHaveLength(1);
	});
	it('restores a saved selection without letting an empty SQLite fallback overwrite it', async () => {
		localStorage.setItem('gigaam-drive-selection', JSON.stringify(['tx-1']));
		mockBackend({ items: [historyItem] }); const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => {
			if (command === 'google_drive_selection') return { local: [], remote: [] };
			if (command === 'google_drive_tree') return { snapshots: [], branches: [] };
			if (command === 'google_drive_restored_ids' || command === 'google_drive_local_lineage') return {};
			return backend(command, ...args);
		});
		render(Page);
		await fireEvent.click(await screen.findByRole('button', { name: 'Google Drive' }));
		expect((await screen.findByRole('checkbox', { name: /meeting\.wav/ }) as HTMLInputElement).checked).toBe(true);
	});
	it('does not report 100 percent while upload verification is incomplete', async () => {
		mockBackend({ items: [historyItem] }); const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => {
			if (command === 'google_drive_connected') return true;
			if (command === 'google_drive_tree') return { snapshots: [], branches: [] };
			if (command === 'google_drive_restored_ids' || command === 'google_drive_local_lineage') return {};
			return backend(command, ...args);
		});
		render(Page); await fireEvent.click(await screen.findByRole('button', { name: 'Google Drive' }));
		await fireEvent.click(await screen.findByRole('checkbox', { name: /meeting\.wav/ }));
		await fireEvent.click(screen.getByRole('button', { name: 'Отправить выбранное' }));
		await waitFor(() => expect(screen.queryByText(/100%/)).toBeNull());
	});
	it('rejects branch data from a different Drive listing', async () => {
		mockBackend({ items: [historyItem] }); const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => {
			if (command === 'google_drive_tree') return { snapshots: await invoke('google_drive_snapshots'), branches: await invoke('google_drive_branches') };
			if (command === 'google_drive_connected') return true;
			if (command === 'google_drive_snapshots') return [{ id: 'old', name: 'old.json' }];
			if (command === 'google_drive_branches') return [{ file_id: 'new', original_id: 'id', revision: 'rev', concurrent: false }];
			return backend(command, ...args);
		});
		render(Page); await fireEvent.click(await screen.findByRole('button', { name: 'Google Drive' }));
		expect((await screen.findAllByText(/Список Drive изменился/)).length).toBeGreaterThan(0);
		expect(screen.queryByText(/old\.json/)).toBeNull();
	});
	beforeEach(() => {
		vi.useFakeTimers({ shouldAdvanceTime: true });
		localStorage.clear();
		// Desktop tests run with the Tauri IPC bridge present.
		Object.defineProperty(window, '__TAURI_INTERNALS__', { configurable: true, value: {} });
		listen.mockResolvedValue(() => {});
		mockBackend();
	});

	afterEach(() => {
		cleanup();
	});

	// The redesign exposes settings as a region with its own rail instead of a dialog.
	async function openSettings() {
		await fireEvent.click(await screen.findByRole('button', { name: 'Настройки' }));
		return screen.findByRole('region', { name: 'Настройки рабочей станции' });
	}

	async function openSettingsTab(name: string) {
		const settings = await openSettings();
		if (name === 'Модели распознавания') await fireEvent.click(screen.getByRole('button', { name: 'Модели' }));
		else if (name === 'Среда выполнения') await fireEvent.click(screen.getByRole('button', { name }));
		else await fireEvent.click(within(settings).getByRole('button', { name }));
		return settings;
	}

	it.each(['browser', 'native'] as const)('restores numeric summary preferences from %s persistence after mount', async (storage) => {
		mockBackend();
		const preferences = { source: 'ollama', ollama: 'test-local-model', temperature: 0.4, max_tokens: 2048, timeout_secs: 180 };
		if (storage === 'browser') localStorage.setItem('gigaam-summary-settings', JSON.stringify(preferences));
		else {
			const backend = invoke.getMockImplementation()!;
			invoke.mockImplementation(async (command: string, ...args: unknown[]) => command === 'load_summary_settings' ? preferences : backend(command, ...args));
		}
		render(Page);
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('load_summary_settings'));
		await openSettingsTab('Саммаризация');
		expect(screen.getByLabelText('Температура')).toHaveValue(0.4);
		expect(screen.getByLabelText('Максимум токенов')).toHaveValue(2048);
		expect(screen.getByLabelText('Таймаут (с)')).toHaveValue(180);
	});

	it('shows the first-run model download and invokes the downloader', async () => {
		mockBackend({ installed: false });
		render(Page);

		const download = await screen.findByRole('button', { name: 'Загрузить' });
		expect(screen.getByText('Требуется модель распознавания')).toBeInTheDocument();
		await waitFor(() => expect(screen.getByText('217 MB')).toBeInTheDocument());
		await fireEvent.click(download);
		expect(invoke).toHaveBeenCalledWith('download_model');
	});

	it('switches the visible UI language', async () => {
		render(Page);
		await screen.findByPlaceholderText('Поиск');

		await fireEvent.click(screen.getByRole('button', { name: 'Сменить язык' }));
		expect(screen.getByRole('tree', { name: 'Recordings and folders' })).toBeInTheDocument();
		expect(screen.getByPlaceholderText('Search')).toBeInTheDocument();
	});

	it('creates a folder through the desktop organization contract', async () => {
		render(Page);
		await screen.findByPlaceholderText('Поиск');
		await fireEvent.click(screen.getByRole('button', { name: 'Создать папку' }));
		await fireEvent.input(screen.getByRole('textbox', { name: 'Название папки' }), { target: { value: 'Folder' } });
		await fireEvent.click(screen.getByRole('button', { name: /^Создать$/ }));
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('save_organization', {
			nodes: [expect.objectContaining({ kind: 'folder', name: 'Folder', parent_id: null })], previous: []
		}));
		expect(await screen.findByRole('button', { name: '📁 Folder' })).toBeInTheDocument();
	});

	it('browser shell loads history without invoking Desktop IPC', async () => {
		Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
		const metadata = vi.spyOn(browserStorage, 'listBrowserMetadata').mockResolvedValue([]);
		const organization = vi.spyOn(browserStorage, 'loadBrowserOrganization').mockResolvedValue([]);
		try {
			render(Page);
			await screen.findByTestId('web-mode-banner');
			await waitFor(() => expect(metadata).toHaveBeenCalled());
			expect(invoke).not.toHaveBeenCalled();
		} finally { cleanup(); metadata.mockRestore(); organization.mockRestore(); }
	});

	it('renders history and loads a selected transcript', async () => {
		mockBackend({ items: [historyItem] });
		render(Page);

		await fireEvent.click(await screen.findByText('meeting.wav'));
		expect(await screen.findByText('Проверочный текст')).toBeInTheDocument();
		expect(invoke).toHaveBeenCalledWith('get_segments', { id: 'tx-1' });
	});

	it('renames a recording by double click in the tree', async () => {
		mockBackend({ items: [historyItem] });
		render(Page);
		await screen.findByText('meeting.wav');
		await fireEvent.dblClick(screen.getByTestId('recording-item'));
		await waitFor(() => expect(document.querySelector('input[data-place="list"]')).not.toBeNull());
	});

	it('uses the native hotkey only after opt-in and explicit source selection', async () => {
		mockBackend({ installed: true });
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation((command: string, ...args: unknown[]) => {
			if (command === 'supports_application_capture') return Promise.resolve(true);
			if (command === 'start_live') return Promise.resolve({ started_ms: Date.now() });
			if (command === 'live_status') return Promise.resolve({ paused: false, model_ready: true, microphone_level: 0, system_level: 0 });
			if (command === 'record_shortcut_set') return Promise.resolve({ enabled: true, accelerator: 'Ctrl+Shift+R', warning: null });
			if (command === 'record_shortcut_status') return Promise.resolve({ enabled: false, accelerator: null });
			return backend(command, ...args);
		});
		render(Page);
		const settings = await openSettings();
		await fireEvent.click(within(settings).getByRole('button', { name: 'Запись и поведение' }));
		await fireEvent.click(await screen.findByRole('button', { name: 'Включить хоткей' }));
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('record_shortcut_set', { enabled: true, accelerator: 'Ctrl+Shift+R' }));
		await screen.findByRole('button', { name: 'Выключить хоткей' });
		await fireEvent.keyDown(window, { key: 'Escape' });
		const shortcut = listen.mock.calls.findLast(([event]) => event === 'workstation-record-shortcut')![1];
		shortcut();
		await screen.findByRole('dialog', { name: 'Параметры записи' });
		expect(invoke).not.toHaveBeenCalledWith('start_live', expect.anything());
		await waitFor(() => expect(screen.queryByText('Требуется модель распознавания')).not.toBeInTheDocument());
		await fireEvent.change(screen.getByRole('combobox', { name: 'Тип источника' }), { target: { value: 'microphone' } });
		shortcut();
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('start_live', expect.objectContaining({ source: 'microphone' })));
		await waitFor(() => expect(screen.getByRole('button', { name: 'Остановить запись' })).toBeEnabled());
		shortcut();
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('stop_live'));
	});

	it('requires an explicit Windows application and passes its identity to capture', async () => {
		mockBackend({ installed: true });
		const backend = invoke.getMockImplementation()!;
		const app = { pid: 421, started: 77, exe: 'F:/AyuGram/AyuGram.exe', name: 'AyuGram.exe' };
		localStorage.removeItem('gigaam-last-capture-app');
		invoke.mockImplementation((command: string, ...args: unknown[]) => {
			if (command === 'supports_application_capture') return Promise.resolve(true);
			if (command === 'list_capture_apps') return Promise.resolve([app]);
			return backend(command, ...args);
		});
		render(Page);
		await openCaptureOptions();
		await screen.findByRole('option', { name: 'Приложение + микрофон' });
		await fireEvent.change(screen.getByRole('combobox', { name: 'Тип источника' }), { target: { value: 'application_and_microphone' } });
		const select = await screen.findByRole('combobox', { name: 'Приложение' });
		await screen.findByRole('option', { name: /AyuGram.exe.*421/ });
		await waitFor(() => expect(screen.queryByText('Требуется модель распознавания')).not.toBeInTheDocument());
		const start = screen.getByRole('button', { name: 'Записать' });
		await fireEvent.change(select, { target: { value: '421' } });
		await waitFor(() => expect(start).toBeEnabled());
		await fireEvent.click(start);
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('start_live', expect.objectContaining({
			source: 'application_and_microphone', application: { pid: 421, started: 77, exe: app.exe }
		})));
	});

	it('keeps both mixed capture modes identical across Home, options and transport', async () => {
		mockBackend({ installed: true });
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation((command: string, ...args: unknown[]) => command === 'supports_application_capture' ? Promise.resolve(true) : backend(command, ...args));
		render(Page);
		const home = within(await screen.findByRole('region', { name: 'Запись и импорт' }));
		const appMixed = await home.findByRole('button', { name: /^Приложение \+ микрофон$/ });
		await waitFor(() => expect(appMixed).toBeEnabled());
		await fireEvent.click(home.getByRole('button', { name: /^Система \+ микрофон$/ }));
		expect(home.getByRole('button', { name: /^Система \+ микрофон$/ })).toHaveAttribute('aria-pressed', 'true');
		await openCaptureOptions();
		expect(screen.getByRole('combobox', { name: 'Тип источника' })).toHaveValue('system_and_microphone');
		expect(within(screen.getByTestId('capture-bar')).getAllByRole('meter')).toHaveLength(2);
		await fireEvent.change(screen.getByRole('combobox', { name: 'Тип источника' }), { target: { value: 'application_and_microphone' } });
		expect(appMixed).toHaveAttribute('aria-pressed', 'true');
		expect(screen.getByRole('combobox', { name: /^Приложение$/ })).toBeInTheDocument();
		expect(screen.getByRole('combobox', { name: /^Микрофон$/ })).toBeInTheDocument();
		expect(within(screen.getByTestId('capture-bar')).getAllByRole('meter')).toHaveLength(2);
		expect(screen.getByTestId('capture-bar')).toHaveTextContent('Приложение + микрофон');
	});

	it('passes explicitly selected Ogg format to native recording', async () => {
		mockBackend({ installed: true });
		render(Page);
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('model_status'));
		await openCaptureOptions();
		await fireEvent.change(screen.getByRole('combobox', { name: 'Формат записи' }), { target: { value: 'ogg' } });
		await fireEvent.click(screen.getByRole('button', { name: 'Записать' }));
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('start_live', expect.objectContaining({ archiveFormat: 'ogg' })));
	});

	it('keeps a saved lossless preference instead of replacing it with compact default', async () => {
		localStorage.setItem('gigaam.archive-format', 'flac');
		mockBackend({ installed: true });
		try {
			render(Page);
			await openCaptureOptions();
			expect(screen.getByRole('combobox', { name: 'Формат записи' })).toHaveValue('flac');
		} finally { localStorage.removeItem('gigaam.archive-format'); }
	});

	it('exports the selected transcript using the extension chosen in the save dialog', async () => {
		mockBackend({ items: [historyItem] });
		save.mockResolvedValue('C:\\exports\\meeting.srt');
		render(Page);

		await fireEvent.click(await screen.findByText('meeting.wav'));
		await screen.findByText('Проверочный текст');
		await fireEvent.click(screen.getByText('Экспорт', { selector: 'summary' }));
        await fireEvent.click(screen.getByRole('button', { name: 'В файл' }));
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('save_export', {
			id: 'tx-1',
			format: 'srt',
			path: 'C:\\exports\\meeting.srt'
		}));
	});

	it('imports selected media through the Tauri commands', async () => {
		open.mockResolvedValue('C:\\audio\\sample.wav');
		render(Page);
		const add = await screen.findByRole('button', { name: 'Открыть', hidden: false });
		await waitFor(() => expect(add).toBeEnabled());

		await fireEvent.click(add);
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('enqueue_files', { paths: ['C:\\audio\\sample.wav'] }));
		expect(open).toHaveBeenCalledWith(expect.objectContaining({ multiple: true, directory: false }));
	});
	it('accepts a native dropped media file even when the model is not installed', async () => {
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation((command: string, ...args: unknown[]) => command === 'model_status' ? Promise.resolve({ installed: false, downloading: false, downloaded_bytes: 0, total_bytes: 0 }) : backend(command, ...args));
		render(Page);
		await waitFor(() => expect(onDragDropEvent).toHaveBeenCalled());
		const handler = onDragDropEvent.mock.calls.at(-1)![0];
		Object.defineProperty(document, 'elementFromPoint', { configurable: true, value: () => null });
		handler({ payload: { type: 'drop', paths: ['C:\\audio\\sample.wav'], position: { x: 1, y: 1 } } });
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('enqueue_files', { paths: ['C:\\audio\\sample.wav'] }));
	});

	it('starts live recording with the chosen source and archive format', async () => {
		render(Page);
		await waitFor(() => expect(screen.queryByText('Требуется модель распознавания')).not.toBeInTheDocument());
		await openCaptureOptions();
		await fireEvent.change(screen.getByRole('combobox', { name: 'Тип источника' }), { target: { value: 'system_and_microphone' } });
		await fireEvent.click(screen.getByRole('button', { name: 'Записать' }));
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('start_live', expect.objectContaining({
			source: 'system_and_microphone',
			microphone: 'Test microphone',
			archiveFormat: 'ogg',
			micGain: 1
		})));
	});
	it('updates microphone gain from the shared recording options', async () => {
		render(Page);
		await openCaptureOptions();
		const gain = screen.getByRole('slider', { name: 'Усиление микрофона' });
		await fireEvent.input(gain, { target: { value: '2' } });
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('set_mic_gain', { micGain: 2 }));
	});

	it('keeps the UI responsive while stop acknowledgement is pending', async () => {
		let resolveStop!: () => void;
		let stopping = false;
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation((command: string, ...args: unknown[]) => {
			if (command === 'start_live') return Promise.resolve({ started_ms: Date.now() });
			if (command === 'live_status') return Promise.resolve({ microphone_level: 0, system_level: 0, model_ready: true, paused: false });
			if (command === 'stop_live') { stopping = true; return new Promise<void>((resolve) => { resolveStop = resolve; }); }
			if (command === 'live_finalizing') return Promise.resolve(stopping);
			return backend(command, ...args);
		});
		render(Page);
		await waitFor(() => expect(screen.queryByText('Требуется модель распознавания')).not.toBeInTheDocument());
		await fireEvent.click(await screen.findByRole('button', { name: 'Записать' }));
		const stop = await screen.findByRole('button', { name: 'Остановить запись' });
		await waitFor(() => expect(stop).toBeEnabled());
		await fireEvent.click(stop);
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('stop_live'));
		expect(stop).toBeDisabled();
		// A pending native acknowledgement must not freeze unrelated UI controls.
		await fireEvent.click(screen.getByRole('button', { name: 'Сменить язык' }));
		expect(screen.getByRole('button', { name: 'Change language' }).textContent).toContain('EN');
		resolveStop();
	});

	it('exports Markdown format and opens proofread tab without altering raw transcript', async () => {
		mockBackend();
		const backend = invoke.getMockImplementation()!;
		const rec = {
			id: 'rec-md',
			status: 'completed',
			source_kind: 'file',
			source_filename: 'call.wav',
			created_ms: 1_700_000_000_000,
			duration_seconds: 12,
			error_message: null,
			model_id: 'v3_e2e_ctc.int8',
			audio_path: null,
		};
		invoke.mockImplementation((command: string, ...args: unknown[]) => {
			if (command === 'list_history') {
				return Promise.resolve([rec]);
			}
			if (command === 'get_segments') {
				return Promise.resolve([{ id: 's-1', index: 0, start_seconds: 0, end_seconds: 2, text: 'сырой текст протокола', source_track: 'file' }]);
			}
			if (command === 'proofread_transcription') {
				return Promise.resolve('Исправленный текст протокола.');
			}
			return backend(command, ...args);
		});
		save.mockResolvedValueOnce('C:\\exports\\call.md');
		render(Page);
		await fireEvent.click(await screen.findByText('call.wav'));
		await screen.findByText('сырой текст протокола');
		await fireEvent.click(screen.getByRole('button', { name: 'Корректура' }));
		await fireEvent.click(screen.getAllByRole('button', { name: 'Выполнить корректуру' })[0]);
		expect(await screen.findByDisplayValue('Исправленный текст протокола.')).toBeInTheDocument();
		await fireEvent.click(screen.getByRole('button', { name: 'Текст' }));
		expect(screen.getByText('сырой текст протокола')).toBeInTheDocument();
		await fireEvent.click(screen.getByText('Экспорт', { selector: 'summary' }));
		await fireEvent.click(screen.getByRole('button', { name: 'В файл' }));
		await waitFor(() => expect(invoke).toHaveBeenCalledWith('save_export', expect.objectContaining({
			id: 'rec-md',
			format: 'md',
			path: 'C:\\exports\\call.md',
		})));
	});

	it('drives the capture strip from runtime_telemetry, not the last GPU report', async () => {
		mockBackend();
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => {
			if (command === 'runtime_telemetry') return {
				sampled_at_ms: Date.now(),
				cpu_utilization_percent: 34,
				process_ram_mb: 820,
				gpu_utilization_percent: 12,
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
				execution_state: 'running'
			};
			return backend(command, ...args);
		});
		render(Page);
		const status = await screen.findByTestId('compute-status');
		await waitFor(() => expect(status).toHaveTextContent('CPU 34%'));
		expect(status).toHaveTextContent('GPU 12%');
		expect(status).toHaveTextContent('RAM 820 МБ');
		expect(status).toHaveTextContent('VRAM 4112/12288 МБ');
		expect(status).toHaveTextContent('CUDA ASR · CPU VAD');
		expect(status).toHaveAttribute('data-tone', 'active');
	});

	it('keeps GPU telemetry available in runtime settings', async () => {
		mockBackend();
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation((command: string, ...args: unknown[]) => {
			if (command === 'gpu_status') {
				return Promise.resolve({
					config: { mode: 'auto', preferred_gpu: 'auto', simulate_gpu_unavailable: false },
					gpus: [{ index: 0, name: 'NVIDIA GeForce RTX 2060', total_vram_mb: 6144, used_vram_mb: 512, free_vram_mb: 5632, cuda_driver_version: '13.0' }],
					directml_available_now: true,
					cuda_available_now: false,
					cuda_runtime_installed: false,
					cuda_runtime_dir: '',
					active_provider: 'DmlExecutionProvider',
					active_device_name: 'NVIDIA GeForce RTX 2060',
					recommended_model: 'v3_e2e_ctc.int8',
					warning: null,
				});
			}
			return backend(command, ...args);
		});
		render(Page);
		await openSettingsTab('Среда выполнения');
		await waitFor(() => expect(screen.getAllByText(/DirectML/).length).toBeGreaterThan(0));
		expect(await screen.findByText('NVIDIA GeForce RTX 2060')).toBeInTheDocument();
	});

	it('shows CUDA stages and progress, keeps errors visible, and retries installation', async () => {
		let cudaInstalled = false;
		let installAttempts = 0;
		let rejectFirstInstall!: (reason: Error) => void;
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation((command: string) => {
			if (command === 'gpu_status') return Promise.resolve({
				config: { mode: 'auto', preferred_gpu: 'auto', simulate_gpu_unavailable: false },
				gpus: [{ name: 'NVIDIA GeForce RTX 2060', free_vram_mb: 5000, total_vram_mb: 6144 }],
				recommended_variant: 'v3_e2e_ctc.int8', active_provider: null, warning: null,
				cuda_available_now: cudaInstalled, directml_available_now: true,
				cuda_runtime_installed: cudaInstalled, cuda_runtime_dir: 'C:/cuda', cuda_error: null
			});
			if (command === 'install_cuda_runtime') {
				installAttempts += 1;
				if (installAttempts === 1) return new Promise((_, reject) => { rejectFirstInstall = reject; });
				cudaInstalled = true;
				return Promise.resolve({ install_dir: 'C:/cuda', extracted_dlls: [] });
			}
			return backend(command);
		});
		render(Page);
		await openSettingsTab('Среда выполнения');
		await fireEvent.click(await screen.findByRole('button', { name: 'Установить CUDA 13 + cuDNN 9 runtime' }));
		await waitFor(() => expect(listen).toHaveBeenCalledWith('cuda-runtime-progress', expect.any(Function)));
		const progressListener = listen.mock.calls.findLast(([event]) => event === 'cuda-runtime-progress')![1];
		progressListener({ payload: { stage: 'Проверка SHA-256 nvidia-cublas', downloaded: 50, total: 100 } });
		expect(await screen.findByText('Проверка SHA-256 nvidia-cublas')).toBeInTheDocument();
		expect(screen.getByRole('progressbar')).toHaveAttribute('value', '50');
		rejectFirstInstall(new Error('network unavailable'));
		expect(await screen.findByRole('alert')).toHaveTextContent('network unavailable');
		const retry = await screen.findByRole('button', { name: 'Повторить установку CUDA' });
		await fireEvent.click(retry);
		expect(await screen.findByText('CUDA: GPU-инференс проверен')).toBeInTheDocument();
		expect(installAttempts).toBe(2);
		expect(screen.queryByText(/network unavailable/)).not.toBeInTheDocument();
	});

	it('does not call an installed but stopped sidecar ready and retries health verification', async () => {
		let ready = false;
		let installAttempts = 0;
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation((command: string) => {
			if (command === 'get_sidecar_status') return Promise.resolve({
				installed: true, running: ready, sidecar_dir: 'C:/sidecar', python_path: 'C:/python.exe',
				providers: ready ? ['CPUExecutionProvider'] : [], error: null
			});
			if (command === 'install_asr_sidecar') {
				installAttempts += 1;
				if (installAttempts === 1) return Promise.reject(new Error('health check failed'));
				ready = true;
				return Promise.resolve({ installed: true, running: true, sidecar_dir: 'C:/sidecar', python_path: 'C:/python.exe', providers: ['CPUExecutionProvider'], error: null });
			}
			if (command === 'gpu_status') return Promise.resolve({
				config: { mode: 'auto', preferred_gpu: 'auto', simulate_gpu_unavailable: false }, gpus: [],
				recommended_variant: 'v3_e2e_ctc.int8', cuda_available_now: false, directml_available_now: false,
				cuda_runtime_installed: false, cuda_runtime_dir: '', warning: null, cuda_error: null
			});
			return backend(command);
		});
		render(Page);
		await openSettingsTab('Среда выполнения');
		expect(await screen.findByText('Sidecar установлен, но не запущен')).toBeInTheDocument();
		expect(screen.queryByText(/CPU\/DML/)).not.toBeInTheDocument();
		await fireEvent.click(screen.getByRole('button', { name: 'Запустить и проверить sidecar' }));
		expect(await screen.findByRole('alert')).toHaveTextContent('health check failed');
		await fireEvent.click(await screen.findByRole('button', { name: 'Повторить запуск sidecar' }));
		expect(await screen.findByText('Sidecar запущен, health-check пройден')).toBeInTheDocument();
		expect(screen.getByText('CPUExecutionProvider')).toBeInTheDocument();
		expect(installAttempts).toBe(2);
		expect(screen.queryByText(/health check failed/)).not.toBeInTheDocument();
	});

	it('presents task-based navigation with Home selected and the VØXSTEN identity', async () => {
		mockBackend();
		render(Page);
		const nav = await screen.findByRole('navigation', { name: 'Разделы приложения' });
		const home = within(nav).getByRole('button', { name: 'Новая расшифровка' });
		expect(home).toHaveAttribute('aria-current', 'page');
		expect(within(nav).getByRole('button', { name: 'История' })).toBeInTheDocument();
		expect(within(nav).getByRole('button', { name: 'Сравнение' })).toBeInTheDocument();
		expect(screen.getByRole('button', { name: 'Настройки' })).toBeInTheDocument();
		expect(screen.getByRole('heading', { name: 'Запись и импорт' })).toBeInTheDocument();
		expect(screen.getAllByText('VØXSTEN').length).toBeGreaterThan(0);
		expect(screen.getByRole('region', { name: 'Запись и импорт' })).toBeInTheDocument();
		expect(screen.queryByText(/VØXTRACE/)).toBeNull();
		const capture = screen.getByRole('region', { name: 'Запись и импорт' });
		expect(within(capture).getByRole('button', { name: /^Микрофон/ })).toBeInTheDocument();
		expect(within(capture).getByRole('button', { name: /^Системный звук/ })).toBeInTheDocument();
		expect(screen.getByRole('region', { name: 'Панель записи' })).toBeInTheDocument();
	});

	it('signs the product VØXSTEN by NZDS/SOFTWARE in About and keeps the upstream credit', async () => {
		mockBackend();
		render(Page);
		await openSettings();
		await fireEvent.click(screen.getByRole('button', { name: 'Данные и о программе' }));
		const about = screen.getByRole('heading', { name: /^VØXSTEN$/ });
		expect(about).toBeInTheDocument();
		const card = within(about.closest('section')!);
		expect(card.getByText('by NZDS/SOFTWARE')).toBeInTheDocument();
		expect(card.getByText(/Издатель: NZDS\/SOFTWARE/)).toBeInTheDocument();
		expect(card.getByText('Sound into substance.')).toBeInTheDocument();
		expect(screen.getByText(/Independent fork of GigaAM Desktop, originally developed by kwexz/)).toBeInTheDocument();
		expect(screen.getByRole('button', { name: 'github.com/kwexz/GigaAM-Desktop' })).toBeInTheDocument();
	});

	it('ships the VØXSTEN shell metadata and one shared logo source for favicon and Tauri', async () => {
		const root = process.cwd();
		const shell = readFileSync(join(root, 'src/app.html'), 'utf8');
		expect(shell).toContain('VØXSTEN');
		expect(shell).toContain('Sound into substance');
		expect(shell).toMatch(/<meta name="theme-color" content="#121014"/);

		const favicon = readFileSync(join(root, 'src/lib/assets/favicon.svg'), 'utf8');
		const tauriSource = readFileSync(join(root, 'src-tauri/icons/voxsten.svg'), 'utf8');
		for (const svg of [favicon, tauriSource]) {
			expect(svg).toContain('aria-label="VØXSTEN"');
			expect(svg).toContain('viewBox="0 0 1024 1024"');
			expect(svg).not.toContain('VØXTRACE');
			expect(svg).toContain('#121014');
			expect(svg).toContain('#8F2445');
			expect(svg).toContain('#B63B60');
		}
		expect(drawing(favicon)).toBe(drawing(tauriSource));
	});

	it('treats a file as a first-class source and opens the picker from Home', async () => {
		mockBackend();
		open.mockResolvedValue(null);
		render(Page);
		await fireEvent.click(await screen.findByRole('button', { name: 'Открыть файл' }));
		await waitFor(() => expect(open).toHaveBeenCalledWith(expect.objectContaining({ multiple: true, directory: false })));
		expect(screen.getByRole('button', { name: /Перетащите аудио сюда/ })).toBeInTheDocument();
	});

	it('navigates to History without losing the recordings list', async () => {
		mockBackend({ items: [historyItem] });
		render(Page);
		const nav = await screen.findByRole('navigation', { name: 'Разделы приложения' });
		await fireEvent.click(within(nav).getByRole('button', { name: 'История' }));
		expect(screen.queryByRole('heading', { name: 'Запись и импорт' })).toBeNull();
		expect(screen.getByRole('tree', { name: 'Записи и папки' })).toBeInTheDocument();
	});

	it('navigates to Compare as a first-class view over completed recordings', async () => {
		mockBackend({ items: [historyItem] });
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => {
			if (command === 'list_asr_models') return { selected: '', variants: [
				{ id: 'v3_e2e_ctc.int8', precision: 'int8', installed: true },
				{ id: 'v3_e2e_ctc.fp32', precision: 'fp32', installed: true }
			] };
			return backend(command, ...args);
		});
		render(Page);
		const nav = await screen.findByRole('navigation', { name: 'Разделы приложения' });
		await fireEvent.click(within(nav).getByRole('button', { name: 'Сравнение' }));
		expect(await screen.findByRole('heading', { name: 'Сравнение моделей', level: 1 })).toBeInTheDocument();
		const picker = screen.getByRole('combobox', { name: 'Запись для сравнения' });
		await fireEvent.change(picker, { target: { value: historyItem.id } });
		expect(await screen.findByRole('button', { name: 'Начать сравнение' })).toBeInTheDocument();
	});

	it('keeps application capture explicit and never substitutes system sound', async () => {
		mockBackend({ installed: true });
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => {
			if (command === 'supports_application_capture') return true;
			if (command === 'list_capture_apps') return [{ pid: 421, started: 77, exe: 'F:/AyuGram/AyuGram.exe', name: 'AyuGram.exe' }];
			return backend(command, ...args);
		});
		render(Page);
		await openCaptureOptions();
		await screen.findByRole('option', { name: /^Приложение$/ });
		await fireEvent.change(screen.getByRole('combobox', { name: 'Тип источника' }), { target: { value: 'application' } });
		expect(await screen.findByRole('dialog', { name: 'Параметры записи' })).toBeInTheDocument();
		expect(screen.getByText(/Системный звук не подменяет приложение/)).toBeInTheDocument();
	});

	it('does not check the upstream GitHub releases and credits the origin in About', async () => {
		const fetchSpy = vi.fn().mockResolvedValue({ ok: true, json: async () => ({ tag_name: 'v99.0.0', prerelease: false, draft: false }) });
		vi.stubGlobal('fetch', fetchSpy);
		try {
			mockBackend();
			render(Page);
			await openSettings();
			expect(await screen.findByRole('region', { name: 'Настройки рабочей станции' })).toBeInTheDocument();
			expect(fetchSpy.mock.calls.some(([url]) => String(url).includes('api.github.com'))).toBe(false);
			expect(screen.queryByText('Есть обновление')).toBeNull();
			await fireEvent.click(screen.getByRole('button', { name: 'Данные и о программе' }));
			expect(screen.getByText(/Independent fork of GigaAM Desktop, originally developed by kwexz/)).toBeInTheDocument();
		} finally {
			vi.unstubAllGlobals();
		}
	});

	it('hides processing metadata behind a disclosure in the transcript workspace', async () => {
		mockBackend({ items: [historyItem] });
		const backend = invoke.getMockImplementation()!;
		invoke.mockImplementation(async (command: string, ...args: unknown[]) => {
			if (command === 'get_transcription_telemetry') return {
				transcription_id: 'tx-1', variant_id: 'v3_e2e_ctc.int8', backend: 'onnx', provider: 'CPUExecutionProvider',
				device_name: 'CPU', precision: 'int8', device_mode: 'cpu_only', audio_duration_s: 5, cold_load_ms: 10,
				process_ms: 20, rtf: 0.2, gpu_nodes: 0, cpu_nodes: 8, hybrid_execution: false, vad_provider: 'silero'
			};
			return backend(command, ...args);
		});
		render(Page);
		await fireEvent.click(await screen.findByTestId('recording-item'));
		const summary = await screen.findByText('Информация об обработке');
		const details = summary.closest('details')!;
		expect(details).not.toHaveAttribute('open');
		expect(await within(details).findByText('CPUExecutionProvider')).not.toBeVisible();
		await fireEvent.click(summary);
		expect(within(details).getByText('CPUExecutionProvider')).toBeVisible();
	});
});
