/// <reference types="node" />
import { Buffer } from 'node:buffer';
import type { Page } from '@playwright/test';

/**
 * Deterministic desktop IPC fixture for the Reforged showcase.
 *
 * The mock installs a minimal, real `window.__TAURI_INTERNALS__` surface before
 * any application module runs. The app therefore follows its actual desktop
 * route (isTauriRuntime() === true), not a second browser-only UI.
 *
 * No production code imports this file. Screenshots and assertions are produced
 * from the real Svelte shell with only the IPC boundary replaced.
 */

export type Locale = 'ru' | 'en';

type SegmentSeed = { speaker?: string; start: number; end: number; text: string };

type RecordingSeed = {
	id: string;
	kind: 'file' | 'live';
	created_ms: number;
	duration_seconds: number;
	name: Record<Locale, string>;
	summary: Record<Locale, string>;
	segments: Record<Locale, SegmentSeed[]>;
};

export type ReforgedDataset = { recordings: RecordingSeed[] };

const researchSegments: Record<Locale, SegmentSeed[]> = {
	ru: [
		{ speaker: 'Майя Чен', start: 0.0, end: 8.4, text: 'Мы называем это памятью продукта, но полезно не хранение само по себе. Важен момент, когда прошлое решение становится видимым в тот момент, когда вы принимаете новое.' },
		{ speaker: 'Илья Воронин', start: 8.4, end: 15.2, text: 'То есть проверка не в том, «могу ли я найти заметку», а в том, «приходит ли заметка до того, как я повторю ошибку».' },
		{ speaker: 'Майя Чен', start: 15.2, end: 23.9, text: 'В интервью люди описали три вида памяти: само решение, рассуждение и человека, который был против.' },
		{ speaker: 'Илья Воронин', start: 23.9, end: 31.0, text: 'Разногласие — это как раз то, что большинство инструментов выбрасывает. Обычно именно с него начинается следующее решение.' },
		{ speaker: 'Майя Чен', start: 31.0, end: 40.6, text: 'Стоит прототипировать обзорный экран, где открытый вопрос стоит рядом с новым предложением, а не в отдельном архиве.' },
		{ speaker: 'Илья Воронин', start: 40.6, end: 49.8, text: 'Согласен. Оставьте источник видимым, сохраните исходную формулировку и дайте читателю самому решить, применима ли она ещё.' }
	],
	en: [
		{ speaker: 'Maya Chen', start: 0.0, end: 8.4, text: 'We keep calling it product memory, but the useful part is not storage. It is the moment a past decision becomes visible while you are making a new one.' },
		{ speaker: 'Ilya Voronin', start: 8.4, end: 15.2, text: 'So the test is not “can I find the note”, it is “does the note arrive before I repeat the mistake”.' },
		{ speaker: 'Maya Chen', start: 15.2, end: 23.9, text: 'In the interviews, people described three kinds of memory: the decision, the reasoning, and the person who disagreed.' },
		{ speaker: 'Ilya Voronin', start: 23.9, end: 31.0, text: 'The disagreement is the part most tools throw away. That is usually where the next decision starts.' },
		{ speaker: 'Maya Chen', start: 31.0, end: 40.6, text: 'We should prototype a review surface that shows the open question next to the new proposal, not in a separate archive.' },
		{ speaker: 'Ilya Voronin', start: 40.6, end: 49.8, text: 'Agreed. Keep the source visible, keep the original wording, and let the reader decide whether it still applies.' }
	]
};

const designSegments: Record<Locale, SegmentSeed[]> = {
	ru: [
		{ speaker: 'Ана Петрова', start: 0.0, end: 7.1, text: 'Оболочка должна ощущаться как письменный стол, а не как дашборд. Меньше панелей, больше свидетельств самой работы.' },
		{ speaker: 'Марк Рив', start: 7.1, end: 14.0, text: 'Рельс даёт стабильное место для навигации, но колонка контента должна дышать на 1440.' },
		{ speaker: 'Ана Петрова', start: 14.0, end: 21.6, text: 'Оставьте типографику расшифровки редакционной. Плеер — инструмент, а не главный герой.' },
		{ speaker: 'Марк Рив', start: 21.6, end: 28.7, text: 'На узкой ширине рельс становится нижней панелью. Мы не должны прятать основное действие.' },
		{ speaker: 'Ана Петрова', start: 28.7, end: 37.4, text: 'Настройки могут быть отдельным рабочим пространством. «Сохранить» и «Отмена» должны оставаться видимыми, пока раздел прокручивается.' },
		{ speaker: 'Марк Рив', start: 37.4, end: 44.9, text: 'И переключатель темы должен переживать перезагрузку. Никакой вспышки неправильной палитры.' }
	],
	en: [
		{ speaker: 'Ana Petrova', start: 0.0, end: 7.1, text: 'The shell should feel like a desk, not a dashboard. Fewer panels, more evidence of the work itself.' },
		{ speaker: 'Mark Reeve', start: 7.1, end: 14.0, text: 'The rail gives us a stable place for navigation, but the content column has to breathe at 1440.' },
		{ speaker: 'Ana Petrova', start: 14.0, end: 21.6, text: 'Keep the transcript typography editorial. The player is a tool, not the main character.' },
		{ speaker: 'Mark Reeve', start: 21.6, end: 28.7, text: 'At narrow widths, the rail becomes a bottom bar. We must not hide the primary action.' },
		{ speaker: 'Ana Petrova', start: 28.7, end: 37.4, text: 'Settings can be a workspace of its own. Save and cancel should stay visible while the section scrolls.' },
		{ speaker: 'Mark Reeve', start: 37.4, end: 44.9, text: 'And the theme switch must survive reload. No flash of the wrong palette.' }
	]
};

const fieldSegments: Record<Locale, SegmentSeed[]> = {
	ru: [
		{ speaker: 'София Алмейда', start: 0.0, end: 8.0, text: 'В студии есть стена с карточками. На каждой — решение, дата и имя человека, который за него отвечал.' },
		{ speaker: 'София Алмейда', start: 8.0, end: 16.8, text: 'Когда начинается новый проект, они проходят вдоль стены и выбирают три карточки. Не все, только те, что всё ещё спорят с настоящим.' },
		{ speaker: 'Исследователь', start: 16.8, end: 23.5, text: 'Это физическая память продукта. Что сделало бы её достоверной в цифровом виде?' },
		{ speaker: 'София Алмейда', start: 23.5, end: 32.2, text: 'Происхождение. Кто написал, когда и что изменилось после. Без этого память превращается в фольклор.' },
		{ speaker: 'Исследователь', start: 32.2, end: 38.9, text: 'И интерфейс не должен делать вид, что запись полная.' },
		{ speaker: 'София Алмейда', start: 38.9, end: 46.0, text: 'Именно. Показывайте пробелы. Хороший архив честен в том, чего он не знает.' }
	],
	en: [
		{ speaker: 'Sofia Almeida', start: 0.0, end: 8.0, text: 'The studio keeps a wall of index cards. Each card is a decision, a date, and the name of the person who owned it.' },
		{ speaker: 'Sofia Almeida', start: 8.0, end: 16.8, text: 'When a new project starts, they walk the wall and pick three cards. Not everything, just the ones that still argue with the present.' },
		{ speaker: 'Researcher', start: 16.8, end: 23.5, text: 'That is a physical product memory. What would make it trustworthy digitally?' },
		{ speaker: 'Sofia Almeida', start: 23.5, end: 32.2, text: 'Provenance. Who wrote it, when, and what changed after. Without that, memory becomes folklore.' },
		{ speaker: 'Researcher', start: 32.2, end: 38.9, text: 'And the interface should not pretend the record is complete.' },
		{ speaker: 'Sofia Almeida', start: 38.9, end: 46.0, text: 'Exactly. Show the gaps. A good archive is honest about what it does not know.' }
	]
};

export const REFORGED_DATASET: ReforgedDataset = {
	recordings: [
		{
			id: 'research-product-memory',
			kind: 'file',
			created_ms: Date.UTC(2026, 10, 26, 9, 15),
			duration_seconds: 49.8,
			name: {
				ru: 'Исследование — память продукта.wav',
				en: 'Research interview — product memory.wav'
			},
			summary: {
				ru: 'Исследовательское интервью о «памяти продукта»: ценность не в архиве, а в своевременном возврате прошлых решений, причин и разногласий. Предложен обзорный экран, где открытый вопрос стоит рядом с новым предложением.',
				en: 'Research interview about product memory: the value is not the archive but the timely return of past decisions, reasoning and disagreement. The proposed review surface places the open question beside the new proposal.'
			},
			segments: researchSegments
		},
		{
			id: 'design-review-editorial-shell',
			kind: 'live',
			created_ms: Date.UTC(2026, 10, 25, 14, 40),
			duration_seconds: 44.9,
			name: {
				ru: 'Дизайн-ревью — редакционная оболочка',
				en: 'Design review — editorial shell'
			},
			summary: {
				ru: 'Дизайн-ревью оболочки: редакционная типографика, спокойный рельс навигации и честное поведение на узкой ширине. Настройки вынесены в отдельное пространство с постоянно видимыми «Сохранить» и «Отмена».',
				en: 'Design review of the shell: editorial typography, a calm navigation rail and honest narrow-width behaviour. Settings become a workspace of their own with Save and Cancel kept visible.'
			},
			segments: designSegments
		},
		{
			id: 'field-notes-lisbon-studio',
			kind: 'file',
			created_ms: Date.UTC(2026, 10, 23, 11, 5),
			duration_seconds: 46.0,
			name: {
				ru: 'Полевые заметки — студия в Лиссабоне.wav',
				en: 'Field notes — Lisbon studio.wav'
			},
			summary: {
				ru: 'Полевые заметки о студийной стене решений: карточки, даты и ответственные. Цифровая память становится достоверной только вместе с происхождением и видимыми пробелами.',
				en: 'Field notes from a studio decision wall: cards, dates and owners. Digital memory becomes trustworthy only with provenance and visible gaps.'
			},
			segments: fieldSegments
		}
	]
};

export type MockOptions = {
	locale?: Locale;
	theme?: 'dark' | 'light';
	sentenceView?: boolean;
};

/** Install the Tauri IPC boundary and deterministic editorial corpus. */
export async function installReforgedMock(page: Page, options: MockOptions = {}): Promise<void> {
	await page.addInitScript(
		({ dataset, options }) => {
			const w = window as any;
			if (w.__REFORGED_MOCK_INSTALLED__) return;
			w.__REFORGED_MOCK_INSTALLED__ = true;

			if (options.locale && localStorage.getItem('voxsten-locale') === null) {
				localStorage.setItem('voxsten-locale', options.locale);
			}
			if (options.theme && localStorage.getItem('theme') === null) {
				localStorage.setItem('theme', options.theme);
			}
			if (typeof options.sentenceView === 'boolean' && localStorage.getItem('gigaam-sentence-view') === null) {
				localStorage.setItem('gigaam-sentence-view', String(options.sentenceView));
			}

			const locale = (): 'ru' | 'en' => (localStorage.getItem('voxsten-locale') === 'en' ? 'en' : 'ru');
			const store = {
				read<T>(key: string, fallback: T): T {
					try {
						const raw = localStorage.getItem(`reforged.mock.${key}`);
						return raw === null ? fallback : (JSON.parse(raw) as T);
					} catch {
						return fallback;
					}
				},
				write(key: string, value: unknown): void {
					localStorage.setItem(`reforged.mock.${key}`, JSON.stringify(value));
				}
			};

			const calls: Array<{ cmd: string; args: any }> = [];
			const unknown: string[] = [];
			w.__reforged_calls = calls;
			w.__reforged_unknown = unknown;
			w.__reforged_dataset = dataset;
			w.__reforged_reset_calls = () => {
				calls.length = 0;
				unknown.length = 0;
			};

			const recordingById = (id: string) => dataset.recordings.find((entry: any) => entry.id === id);
			const itemFor = (recording: any) => {
				const loc = locale();
				const renames = store.read<Record<string, string>>('renames', {});
				const name = renames[`${recording.id}:${loc}`] ?? recording.name[loc];
				return {
					id: recording.id,
					kind: recording.kind,
					source_filename: name,
					source_path: `/mock/audio/${recording.id}.wav`,
					audio_path: `/mock/audio/${recording.id}.wav`,
					created_ms: recording.created_ms,
					status: 'completed',
					duration_seconds: recording.duration_seconds,
					completed_chunks: 1,
					total_chunks: 1
				};
			};
			const segmentsFor = (id: string) => {
				const recording = recordingById(id);
				if (!recording) return [];
				const loc = locale();
				const cleared = store.read<string[]>('cleared', []).includes(id);
				if (cleared) return [];
				const edits = store.read<Record<string, string>>('edits', {});
				return recording.segments[loc].map((segment: any, index: number) => ({
					id: `${id}:${index}`,
					index,
					start_seconds: segment.start,
					end_seconds: segment.end,
					text: edits[`${id}:${index}:${loc}`] ?? segment.text,
					speaker_id: segment.speaker,
					source_track: 'file'
				}));
			};
			const transcriptFor = (id: string) => segmentsFor(id).map((segment: any) => segment.text).join(' ');
			const asrCatalog = () => {
				const loc = locale();
				return {
					selected: 'v3_e2e_ctc.int8',
					variants: [
						{ id: 'v3_e2e_ctc.int8', display_name: 'GigaAM v3 CTC · INT8', precision: 'int8', backend: 'onnx', recommended_use: loc === 'ru' ? 'Повседневный стандарт' : 'Everyday default', vram_hint_mb: 900, total_bytes: 640_000_000, installed: true },
						{ id: 'v3_e2e_ctc.fp32', display_name: 'GigaAM v3 CTC · FP32', precision: 'fp32', backend: 'onnx', recommended_use: loc === 'ru' ? 'Без квантования' : 'Unquantized', vram_hint_mb: 1900, total_bytes: 1_280_000_000, installed: true },
						{ id: 'v3_e2e_rnnt.fp32', display_name: 'GigaAM v3 E2E RNNT · FP32', precision: 'fp32', backend: 'sidecar', recommended_use: loc === 'ru' ? 'Альтернативный декодер с пунктуацией. Требуется окружение sidecar.' : 'Alternative decoder with punctuation; requires the sidecar environment.', vram_hint_mb: 1900, total_bytes: 720_000_000, installed: false },
						{ id: 'multilingual_ctc.int8', display_name: 'GigaAM Multilingual CTC · INT8', precision: 'int8', backend: 'onnx', recommended_use: loc === 'ru' ? 'Мультиязычные записи. Без встроенной пунктуации; качество проверяйте на своих данных.' : 'Multilingual audio without native punctuation; verify quality on your recordings.', vram_hint_mb: 900, total_bytes: 640_000_000, installed: false }
					]
				};
			};
			const gpuStatus = () => ({
				config: {
					mode: 'auto',
					preferred_gpu: 'auto',
					cuda_device_id: 0,
					directml_device_id: null,
					simulate_gpu_unavailable: false,
					capture_profile_on_first_run: false
				},
				gpus: [{
					name: locale() === 'ru' ? 'GPU · демо' : 'Demo GPU',
					driver_version: '566.03',
					cuda_driver_version: '12.7',
					total_vram_mb: 12288,
					used_vram_mb: 1024,
					free_vram_mb: 11264,
					compute_capability: '8.9',
					cuda_runtime_installed: true,
					cuda_runtime_dir: 'C:\\Voxsten\\cuda',
					directml_dll_available: true
				}],
				recommended_variant: 'v3_e2e_ctc.int8',
				active_backend: 'onnx',
				active_provider: 'CUDAExecutionProvider',
				active_device: locale() === 'ru' ? 'GPU · демо' : 'Demo GPU',
				fallback_reason: null,
				warning: null,
				cuda_available_now: true,
				directml_available_now: true,
				cuda_runtime_installed: true,
				cuda_runtime_dir: 'C:\\Voxsten\\cuda',
				cuda_error: null
			});
			const workstationSettings = () => ({
				active_profile: 'russian_fast',
				punctuation: 'native',
				auto_copy: 'off',
				keep_audio: true,
				auto_summarize: false,
				default_diarize: false,
				allow_external_network: false,
				theme: localStorage.getItem('theme') ?? 'dark',
				selected_microphone: 'Microphone (USB Audio)'
			});
			const profiles = () => {
				const loc = locale();
				return [
					{ id: 'russian_fast', name: loc === 'ru' ? 'Быстрый русский' : 'Russian fast', description: loc === 'ru' ? 'INT8, пунктуация модели' : 'INT8, native punctuation', model_variant: 'v3_e2e_ctc.int8', punctuation: 'native', phrase_recognition: true, diarize: false, auto_summarize: false, proofread_default: false, auto_copy: 'off', allow_external_network: false, summary_preset: 'brief' },
					{ id: 'meetings', name: loc === 'ru' ? 'Встречи' : 'Meetings', description: loc === 'ru' ? 'Диаризация и протокол' : 'Diarization and minutes', model_variant: 'v3_e2e_ctc.int8', punctuation: 'native', phrase_recognition: true, diarize: true, auto_summarize: true, proofread_default: false, auto_copy: 'off', allow_external_network: false, summary_preset: 'meeting' }
				];
			};
			const comparisonReport = (id: string) => {
				const recording = recordingById(id);
				if (!recording) return null;
				const transcript = transcriptFor(id);
				const run = (variant_id: string, display: string, load: number, process: number) => ({
					variant_id,
					backend: 'onnx',
					provider: locale() === 'ru' ? 'демо' : 'demo',
					device_name: 'CPU',
					fallback_reason: null,
					peak_vram_mb: null,
					gpu_nodes: 0,
					cpu_nodes: 0,
					load_seconds: load,
					process_seconds: process,
					real_time_factor: null,
					transcript,
					word_error_rate: null,
					character_error_rate: null,
					scoring_skipped: true
				});
				return {
					audio_seconds: recording.duration_seconds,
					elapsed_seconds: 8.4,
					runs: [
						run('v3_e2e_ctc.int8', 'GigaAM v3 CTC · INT8', 0.84, 3.12),
						run('v3_e2e_ctc.fp32', 'GigaAM v3 CTC · FP32', 1.26, 4.05)
					]
				};
			};

			const callbacks = new Map<number, { callback: (value: any) => void; once: boolean }>();
			const listeners = new Map<string, Map<number, number>>();
			let nextCallback = 1;
			let nextEvent = 1;

			// Controllable native-capture scenario for end-to-end recorder failure
			// regressions. The UI still reaches it only through Tauri IPC; tests
			// drive the mock's public controller to model real backend transitions
			// (healthy -> capture failure -> auto-stop -> settled status).
			const live = {
				started: false,
				stopping: false,
				paused: false,
				failure: null as string | null,
				stopCalls: 0,
				startedMs: 0,
				// Model status is polled independently of the recorder; tests force
				// it to fail or hang to prove it cannot starve finalization.
				modelStatusMode: 'ok' as 'ok' | 'fail' | 'hang'
			};
			w.__reforged_live = {
				/** Simulate a native capture failure on the next live_status poll. */
				fail(message: string): void { live.failure = message; },
				/** Mark the native auto-stop as finished (live_finalizing false). */
				settle(): void { live.stopping = false; },
				/** Make the next and following model_status polls fail or hang. */
				modelStatus(mode: 'ok' | 'fail' | 'hang'): void { live.modelStatusMode = mode; },
				snapshot(): any { return { ...live }; },
				reset(): void { live.started = false; live.stopping = false; live.failure = null; live.stopCalls = 0; live.startedMs = 0; live.modelStatusMode = 'ok'; }
			};

			const internals = {
				metadata: {
					currentWindow: { label: 'main' },
					currentWebview: { label: 'main' }
				},
				transformCallback(callback: (value: any) => void, once = false) {
					const id = nextCallback++;
					callbacks.set(id, { callback, once });
					return id;
				},
				unregisterCallback(id: number) {
					callbacks.delete(id);
				},
				convertFileSrc(filePath: string) {
					return `${location.origin}/__reforged_audio/${encodeURIComponent(filePath)}`;
				},
				async invoke(cmd: string, args: any = {}) {
					const safeArgs = (() => {
						try { return JSON.parse(JSON.stringify(args)); } catch { return args; }
					})();
					calls.push({ cmd, args: safeArgs });

					const loc = locale();
					switch (cmd) {
						case 'plugin:event|listen': {
							const event = String(args.event);
							const id = nextEvent++;
							const bucket = listeners.get(event) ?? new Map<number, number>();
							bucket.set(id, Number(args.handler));
							listeners.set(event, bucket);
							return id;
						}
						case 'plugin:event|unlisten': {
							const event = String(args.event);
							listeners.get(event)?.delete(Number(args.eventId));
							return null;
						}
						case 'plugin:dialog|save': {
							const defaultPath = String(args?.options?.defaultPath ?? 'export.txt');
							const base = defaultPath.split(/[\\/]/).pop() || 'export.txt';
							return `/mock/exports/${base}`;
						}
						case 'plugin:dialog|open':
							return ['/mock/audio/import.wav'];
						case 'plugin:opener|reveal_item_in_dir':
						case 'plugin:opener|open_url':
						case 'plugin:fs|write_text_file':
							return null;

						case 'list_history':
							return dataset.recordings.map(itemFor);
						case 'search_history': {
							const query = String(args.query ?? '').toLowerCase();
							return dataset.recordings.map(itemFor).filter((item: any) => item.source_filename.toLowerCase().includes(query));
						}
						case 'get_segments':
							return segmentsFor(String(args.id));
						case 'load_summary': {
							const recording = recordingById(String(args.id));
							return recording ? recording.summary[loc] : '';
						}
						case 'load_proofread':
							return '';
						case 'save_proofread':
							store.write(`proofread:${args.id}:${loc}`, String(args.text ?? ''));
							return null;
						case 'save_summary':
							store.write(`summary:${args.id}:${loc}`, String(args.text ?? ''));
							return null;
						case 'get_transcription_telemetry':
							return null;
						case 'session_audio_files': {
							const recording = recordingById(String(args.id));
							return recording ? [`/mock/audio/${recording.id}.wav`] : [];
						}
						case 'mixed_session_audio': {
							const recording = recordingById(String(args.id));
							return recording ? `/mock/audio/${recording.id}.wav` : '';
						}
						case 'allow_audio_asset':
						case 'show_main_window':
						case 'set_mic_gain':
						case 'set_phrase_recognition':
						case 'set_summary_api_key':
						case 'save_summary_settings':
						case 'save_workstation_settings':
						case 'save_external_stt_config':
						case 'save_organization':
							return null;
						case 'load_organization':
							return [];
						case 'save_export':
						case 'export_session_audio':
						case 'save_summary_export':
						case 'copy_to_clipboard':
						case 'rename_speaker':
						case 'diarize_recording':
						case 'download_diarization_model':
						case 'download_model':
						case 'cancel_model_download':
						case 'select_asr_model':
						case 'unload_asr_model':
						case 'install_cuda_runtime':
						case 'verify_cuda_runtime':
						case 'install_summary_runtime':
						case 'install_asr_sidecar':
						case 'cancel_summary':
						case 'cancel_asr_comparison':
						case 'start_transcription':
						case 'retry_transcription':
						case 'cancel_transcription':
						case 'google_drive_connect':
						case 'google_drive_disconnect':
						case 'google_drive_prepare_folder':
						case 'google_drive_save_selection':
						case 'google_drive_resolve':
						case 'google_drive_trash_snapshot':
						case 'google_drive_upload':
							return null;

						case 'clear_transcript': {
							const cleared = store.read<string[]>('cleared', []);
							const id = String(args.id);
							if (!cleared.includes(id)) store.write('cleared', [...cleared, id]);
							return null;
						}
						case 'rename_transcription': {
							const renames = store.read<Record<string, string>>('renames', {});
							renames[`${args.id}:${loc}`] = String(args.name);
							store.write('renames', renames);
							return null;
						}
						case 'update_segment_text': {
							const edits = store.read<Record<string, string>>('edits', {});
							edits[`${args.transcriptionId}:${args.index}:${loc}`] = String(args.text);
							store.write('edits', edits);
							return null;
						}
						case 'update_segment_group': {
							const edits = store.read<Record<string, string>>('edits', {});
							const rows = Array.isArray(args.segments) ? args.segments : [];
							rows.forEach((row: any, offset: number) => {
								const index = Number(row?.[0]);
								edits[`${args.transcriptionId}:${index}:${loc}`] = offset === 0 ? String(args.text) : '';
							});
							store.write('edits', edits);
							return null;
						}
						case 'model_status':
							if (live.modelStatusMode === 'fail') throw new Error('model status unavailable');
							if (live.modelStatusMode === 'hang') return new Promise(() => {});
							return { installed: true, downloading: false, downloaded_bytes: 640_000_000, total_bytes: 640_000_000, error: null };
						case 'start_live': {
							live.started = true;
							live.stopping = false;
							live.paused = false;
							live.failure = null;
							live.startedMs = Date.now();
							return { started_ms: live.startedMs };
						}
						case 'pause_live':
							live.paused = true;
							return null;
						case 'resume_live':
							live.paused = false;
							return null;
						case 'stop_live':
							live.stopCalls += 1;
							live.stopping = true;
							live.failure = null;
							return null;
						case 'live_finalizing':
							return live.stopping;
						case 'live_status': {
							if (!live.started && !live.stopping) return null;
							const failure = live.failure;
							// The native backend keeps the recorder alive until it
							// acknowledges the stop; the UI must preserve the failure
							// across these status changes on its own.
							return {
								recording: live.started && !live.stopping,
								microphone_level: 0.25,
								system_level: 0.1,
								model_ready: true,
								paused: live.paused,
								error: failure ?? undefined,
								microphone_capture_state: failure ? 'failed' : 'active',
								system_capture_state: 'active'
							};
						}
						case 'list_asr_models':
							return asrCatalog();
						case 'load_asr_comparison':
							return comparisonReport(String(args.id));
						case 'compare_asr_models':
							return comparisonReport(String(args.id));
						case 'gpu_status':
							return gpuStatus();
						case 'runtime_telemetry':
							return {
								sampled_at_ms: Date.now(),
								cpu_utilization_percent: 18.4,
								process_ram_mb: 742,
								gpu_utilization_percent: 37,
								gpu_vram_used_mb: 1024,
								gpu_vram_total_mb: 12288,
								gpu_device: locale() === 'ru' ? 'GPU · демо' : 'Demo GPU',
								selected_mode: 'auto',
								selected_model: 'v3_e2e_ctc.int8',
								active_model: null,
								execution_provider: 'CUDAExecutionProvider',
								execution_backend: 'onnx',
								execution_device: locale() === 'ru' ? 'GPU · демо' : 'Demo GPU',
								hybrid_execution: false,
								vad_provider: 'CPUExecutionProvider',
								fallback_reason: null,
								execution_state: 'idle'
							};
						case 'get_device_config':
							return gpuStatus().config;
						case 'set_device_config':
							return args.config;
						case 'list_profiles':
							return profiles();
						case 'get_workstation_settings':
							return workstationSettings();
						case 'apply_profile': {
							const next = workstationSettings();
							next.active_profile = String(args.profileId);
							return next;
						}
						case 'get_sidecar_status':
							return { installed: true, running: true, sidecar_dir: 'C:\\Voxsten\\sidecar', python_path: 'python.exe', providers: ['onnx-asr'], error: null };
						case 'get_external_stt_config':
							return { enabled: false, base_url: 'http://127.0.0.1:8787/v1', model: 'gigaam-v3-e2e-rnnt', language: 'ru', prompt: null, timeout_secs: 180, allow_insecure_remote_http: false, remote_consent_given: false, has_api_key: false };
						case 'test_external_stt':
							return ['gigaam-v3-e2e-rnnt'];
						case 'model_directory':
							return 'C:\\Voxsten\\models';
						case 'installed_summary_model':
							return null;
						case 'installed_diarization_model':
							return '';
						case 'load_summary_settings':
							return { source: 'ollama', endpoint: 'http://127.0.0.1:11434', model: '', ollama: 'qwen3.5:4b', gguf: '' };
						case 'list_summary_models':
							return ['qwen3.5:4b', 'llama3.2:3b'];
						case 'list_summary_api_models':
							return ['gpt-4o-mini'];
						case 'summarize_ollama':
						case 'summarize_gguf':
						case 'summarize_api': {
							const recording = recordingById(String(args.id));
							return recording ? recording.summary[loc] : '';
						}
						case 'download_summary_model':
							return '';
						case 'get_phrase_recognition':
							return localStorage.getItem('gigaam-sentence-view') !== 'false';
						case 'supports_application_capture':
							return true;
						case 'record_shortcut_status':
							return { enabled: false, accelerator: null };
						case 'record_shortcut_set':
							return { enabled: Boolean(args.enabled), accelerator: args.accelerator ?? null };
						case 'list_capture_apps':
							return [{ pid: 421, started: 77, exe: 'C:/Fixture/meeting.exe', name: 'Meeting (preview fixture)', window_title: 'Synthetic capture source', has_window: true, audio_active: true, is_system: false }];
						case 'list_microphones':
							return ['Microphone (USB Audio)', 'Default microphone'];
						case 'legacy_import_status':
							return { legacy_root: 'C:\\Users\\fixture\\GigaAM', available: false, recordings: null, already_imported: false };
						case 'legacy_import_apply':
							return { imported: false, recordings: 0, message: 'No previous library in the fixture.' };
						case 'google_drive_connected':
							return false;
						case 'google_drive_selection':
							return { local: [], remote: [] };
						case 'google_drive_queue_status':
							return { uploading: 0, pending: 0 };
						case 'google_drive_tree':
							return { snapshots: [], branches: [] };
						case 'google_drive_local_lineage':
						case 'google_drive_restored_ids':
							return {};
						case 'google_drive_restore':
							return 'research-product-memory';
						case 'enqueue_files':
							return [];
						default:
							unknown.push(cmd);
							console.error(`[reforged mock] unsupported Tauri command: ${cmd}`);
							throw new Error(`Unsupported mocked Tauri command: ${cmd}`);
					}
				}
			};

			w.__TAURI_INTERNALS__ = internals;
			w.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
				unregisterListener(event: string, eventId: number) {
					listeners.get(event)?.delete(Number(eventId));
				}
			};
			w.__reforged_emit = (event: string, payload: any) => {
				const bucket = listeners.get(event);
				if (!bucket) return;
				for (const [eventId, callbackId] of [...bucket.entries()]) {
					const entry = callbacks.get(callbackId);
					if (!entry) continue;
					entry.callback({ event, id: eventId, payload });
					if (entry.once) {
						bucket.delete(eventId);
						callbacks.delete(callbackId);
					}
				}
			};
		},
		{ dataset: REFORGED_DATASET, options }
	);
}

/** The WAV served by the mocked convertFileSrc URL. Deterministic 2.4 s tone. */
export function fixtureWav(): Buffer {
	const sampleRate = 8000;
	const seconds = 2.4;
	const samples = Math.floor(sampleRate * seconds);
	const data = Buffer.alloc(samples * 2);
	for (let i = 0; i < samples; i++) {
		const envelope = Math.min(1, i / 400, (samples - i) / 400);
		const value = Math.sin((2 * Math.PI * 440 * i) / sampleRate) * 0.18 * envelope;
		data.writeInt16LE(Math.max(-32768, Math.min(32767, Math.round(value * 32767))), i * 2);
	}
	const header = Buffer.alloc(44);
	header.write('RIFF', 0);
	header.writeUInt32LE(36 + data.length, 4);
	header.write('WAVE', 8);
	header.write('fmt ', 12);
	header.writeUInt32LE(16, 16);
	header.writeUInt16LE(1, 20);
	header.writeUInt16LE(1, 22);
	header.writeUInt32LE(sampleRate, 24);
	header.writeUInt32LE(sampleRate * 2, 28);
	header.writeUInt16LE(2, 32);
	header.writeUInt16LE(16, 34);
	header.write('data', 36);
	header.writeUInt32LE(data.length, 40);
	return Buffer.concat([header, data]);
}

/** Serve the fixture WAV for the mock convertFileSrc URL, including byte ranges. */
export async function routeFixtureAudio(page: Page): Promise<void> {
	const wav = fixtureWav();
	await page.route('**/__reforged_audio/**', async (route) => {
		const request = route.request();
		const range = request.headers()['range'];
		if (range) {
			const match = /bytes=(\d+)-(\d*)/.exec(range);
			if (match) {
				const start = Number(match[1]);
				const end = match[2] ? Number(match[2]) : wav.length - 1;
				await route.fulfill({
					status: 206,
					headers: {
						'content-type': 'audio/wav',
						'accept-ranges': 'bytes',
						'content-range': `bytes ${start}-${end}/${wav.length}`,
						'content-length': String(end - start + 1)
					},
					body: wav.subarray(start, end + 1)
				});
				return;
			}
		}
		await route.fulfill({
			status: 200,
			headers: { 'content-type': 'audio/wav', 'accept-ranges': 'bytes', 'content-length': String(wav.length) },
			body: wav
		});
	});
}
