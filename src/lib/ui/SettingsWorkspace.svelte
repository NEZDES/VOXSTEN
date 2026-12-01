<script lang="ts">
	import type { Snippet } from 'svelte';
	import Dropdown from '#lib/Dropdown.svelte';
	import Icon from './Icon.svelte';
	import { modelDescription } from './catalog-copy.js';
	import type { IconName } from './icons.ts';
	import { s, tr, type SettingsLocale } from './settings-i18n.ts';

	type Tab = 'appearance' | 'recognition' | 'runtime' | 'external' | 'behavior' | 'summary' | 'about';

	// Translation helper shared by all owned markup.
	const T = (ru: string, en: string) => tr({ ru, en }, locale);
	const L = (pair: { ru: string; en: string }) => tr(pair, locale);

	// All values are owned by +page.svelte and bound through props, so all
	// existing actions, persistence and transactions stay exactly where they are.
	type Props = {
		// appearance
		theme: 'system' | 'dark' | 'light';
		setTheme: (next: 'system' | 'dark' | 'light') => void;
		// recognition (base, out-of-the-box)
		shortcutSupported: boolean;
		browserMode: boolean;
		shortcutValue: string;
		shortcutBusy: boolean;
		shortcutActive: string;
		shortcutEnabled: boolean;
		shortcutError: string;
		setRecordShortcut: (enable: boolean) => void;
		wsSettings: any;
		sentenceView: boolean;
		asrCatalogLoading: boolean;
		asrCatalog: { selected?: string; variants?: Array<{ id: string; display_name?: string; precision: string; installed: boolean; total_bytes: number; vram_hint_mb?: number; recommended_use?: string }> } | null;
		asrAction: string;
		asrDownloadPending: boolean;
		model: { downloading: boolean; installed: boolean; downloaded_bytes: number; total_bytes: number };
		recording: boolean;
		finalizing: boolean;
		asrCatalogError: string;
		useAsrVariant: (variant: { id: string; display_name?: string; precision: string; installed: boolean; total_bytes: number; vram_hint_mb?: number; recommended_use?: string }) => void;
		cancelModelDownload: () => void;
		// runtime
		gpuStatus: any;
		deviceConfig: any;
		updateDeviceConfig: (next: any) => void;
		cudaInstalling: boolean;
		cudaProgress: { stage: string; downloaded: number; total: number } | null;
		cudaError: string;
		sidecarStatus: any;
		sidecarInstalling: boolean;
		sidecarProgress: string | null;
		sidecarError: string;
		installCudaRuntimePack: () => void;
		installSidecarRuntime: () => void;
		unloadAsrFromMemory: () => void;
		diarizationBusy: boolean;
		downloadDiarizationModel: () => void;
		modelDirectory: string;
		downloadBaseModel: () => void;
		// external STT
		externalStt: any;
		externalSttApiKey: string;
		externalSttModels: string[];
		externalSttBusy: boolean;
		checkExternalStt: () => void;
		saveExternalStt: () => void;
		// behavior
		// summary
		summarySource: string;
		summaryEndpoint: string;
		summaryModel: string;
		ollamaModel: string;
		ggufPath: string;
		summaryApiKey: string;
		summaryApiModels: string[];
		summaryModelSearch: string;
		ollamaModels: string[];
		summaryApiChecking: boolean;
		summaryTemp: number;
		summaryMaxTokens: number;
		summaryTimeoutSecs: number;
		managedGgufPath: string | null;
		runtimeInstalling: boolean;
		modelProgress: { downloaded: number; total: number } | null;
		checkSummaryApi: () => void;
		refreshOllamaModels: () => void;
		pickGguf: () => void;
		installGgufRuntime: () => void;
		downloadGgufModel: () => void;
		chooseManagedGguf: () => void;
		chooseSummarySource: (value: string) => void;
		// data & about
		legacyLibrary: any;
		legacyBusy: boolean;
		legacyNotice: string;
		inspectLegacy: () => void;
		copyLegacy: () => void;
		openGithub: () => void;
		appVersion: string;
		buildId: string;
	};
	let {
		locale = $bindable('en'),
		wsSettings = $bindable(),
		externalStt = $bindable(),
		gpuStatus = $bindable(),
		shortcutValue = $bindable(''),
		sentenceView = $bindable(false),
		externalSttApiKey = $bindable(''),
		summaryEndpoint = $bindable(''),
		summaryModel = $bindable(''),
		ollamaModel = $bindable(''),
		summaryApiKey = $bindable(''),
		summaryModelSearch = $bindable(''),
		summaryTemp = $bindable(0.2),
		summaryMaxTokens = $bindable(4096),
		summaryTimeoutSecs = $bindable(120),
		tab = $bindable('appearance'),
		onclose,
		onsave,
		oncancel,
		dirty = false,
		children,
		...p
	}: Props & {
		locale: SettingsLocale;
		tab: Tab;
		onclose: () => void;
		onsave: () => void;
		oncancel: () => void;
		dirty?: boolean;
		children?: Snippet;
	} = $props();

	const navItems: Array<{ id: Tab; ru: string; en: string; icon: IconName }> = [
		{ id: 'appearance', ru: 'Оформление', en: 'Appearance', icon: 'sun' },
		{ id: 'recognition', ru: 'Модели распознавания', en: 'Recognition models', icon: 'layers' },
		{ id: 'runtime', ru: 'Среда выполнения', en: 'Runtime', icon: 'cpu' },
		{ id: 'external', ru: 'Внешние сервисы', en: 'External services', icon: 'globe' },
		{ id: 'behavior', ru: 'Запись и поведение', en: 'Workflow & behavior', icon: 'settings' },
		{ id: 'summary', ru: 'Саммаризация', en: 'Summarization', icon: 'file' },
		{ id: 'about', ru: 'Данные и о программе', en: 'Data & About', icon: 'history' }
	];
	const titles: Record<Tab, { ru: string; en: string }> = {
		appearance: s.sectionAppearance,
		recognition: s.sectionRecognition,
		runtime: s.sectionRuntime,
		external: s.sectionExternal,
		behavior: s.sectionBehavior,
		summary: s.sectionSummary,
		about: s.sectionData
	};
	const subtitles: Record<Tab, { ru: string; en: string }> = {
		appearance: { ru: 'Тема и язык интерфейса рабочей станции.', en: 'Theme and language of the workstation interface.' },
		recognition: { ru: 'Модели ASR, качество распознавания и готовые профили.', en: 'ASR models, recognition quality and ready-made profiles.' },
		runtime: { ru: 'Устройство выполнения, GPU и системные компоненты.', en: 'Execution device, GPU and system components.' },
		external: { ru: 'Внешние OpenAI-совместимые сервисы распознавания.', en: 'External OpenAI-compatible transcription services.' },
		behavior: { ru: 'Хоткеи, пунктуация, приватность и поведение записи.', en: 'Hotkeys, punctuation, privacy and recording behavior.' },
		summary: { ru: 'Локальные и внешние провайдеры саммаризации.', en: 'Local and external summarization providers.' },
		about: { ru: 'Импорт данных и информация о приложении.', en: 'Data import and application information.' }
	};
	const baseVariants = $derived((p.asrCatalog?.variants ?? []).filter((v) => v.id === 'v3_e2e_ctc.int8' || v.id === 'v3_e2e_ctc.fp32'));
	const extraVariants = $derived((p.asrCatalog?.variants ?? []).filter((v) => v.id !== 'v3_e2e_ctc.int8' && v.id !== 'v3_e2e_ctc.fp32'));
	const filteredOllama = $derived([...new Set([ollamaModel, ...p.ollamaModels.filter((m) => m.toLowerCase().includes(summaryModelSearch.toLowerCase()))])].filter(Boolean));
	const filteredApi = $derived([...new Set([summaryModel, ...p.summaryApiModels.filter((m) => m.toLowerCase().includes(summaryModelSearch.toLowerCase()))])].filter(Boolean));
</script>

<section class="settings-workspace" aria-label={L(s.workstationSettings)}>
	<aside class="settings-rail" aria-label={L(s.workspace)}>
		<div class="rail-brand"><span class="rail-mark"><Icon name="settings" size={17} /></span><span class="rail-brand-copy"><strong>{L(s.settings)}</strong></span></div>
		<nav class="rail-nav">
			{#each navItems as item (item.id)}
				<button type="button" class="rail-item" class:active={tab === item.id} aria-current={tab === item.id ? 'page' : undefined} onclick={() => tab = item.id}>
					<Icon name={item.icon} size={17} />
					<span class="rail-label">{T(item.ru, item.en)}</span>
				</button>
			{/each}
		</nav>
		<div class="rail-foot"><span class="rail-version">{p.appVersion} · b{p.buildId}</span></div>
	</aside>

	<div class="settings-content">
		<header class="settings-topbar">
			<div class="settings-heading">
				<span class="eyebrow">{L(s.workspace)} / {L(titles[tab])}</span>
				<h2>{L(titles[tab])}</h2>
				<p class="hint">{L(subtitles[tab])}</p>
			</div>
			<div class="settings-top-actions">
				<span class="dirty-badge" class:dirty title={L(dirty ? s.unsaved : s.allSaved)}>
					<span class="dirty-dot" aria-hidden="true"></span>{L(dirty ? s.unsaved : s.allSaved)}
				</span>
				<button type="button" class="icon-btn" aria-label={L(s.close)} title={L(s.close)} onclick={onclose}><Icon name="close" size={15} /></button>
			</div>
		</header>

		<div class="settings-scroll">
			<!-- ================= APPEARANCE ================= -->
			{#if tab === 'appearance'}
				<section class="settings-card" aria-label={T('Оформление', 'Appearance')}>
					<div class="card-head"><h3>{T('Тема интерфейса', 'Interface theme')}</h3><span class="card-sub">{T('Тёмная, светлая или системная', 'Dark, light or system')}</span></div>
					<div class="theme-grid">
						{#each [{ id: 'system', ru: 'Системная', en: 'System', icon: 'monitor' }, { id: 'dark', ru: 'Тёмная', en: 'Dark', icon: 'moon' }, { id: 'light', ru: 'Светлая', en: 'Light', icon: 'sun' }] as theme (theme.id)}
							<button type="button" class="theme-tile" class:active={p.theme === theme.id} aria-pressed={p.theme === theme.id} onclick={() => p.setTheme(theme.id as 'system' | 'dark' | 'light')}>
								<span class="theme-glyph" aria-hidden="true"><Icon name={theme.icon as IconName} size={17} /></span>
								<span>{T(theme.ru, theme.en)}</span>
							</button>
						{/each}
					</div>
				</section>
				<section class="settings-card" aria-label={T('Язык интерфейса', 'Interface language')}>
					<div class="card-head"><h3>{T('Язык интерфейса', 'Interface language')}</h3><span class="card-sub">{T('Russian / English', 'Russian / English')}</span></div>
					<div class="theme-grid two">
						<button type="button" class="theme-tile" class:active={locale === 'ru'} aria-pressed={locale === 'ru'} onclick={() => { locale = 'ru'; }}><span class="theme-glyph" aria-hidden="true"><Icon name="globe" size={17} /></span><span>Русский</span></button>
						<button type="button" class="theme-tile" class:active={locale === 'en'} aria-pressed={locale === 'en'} onclick={() => { locale = 'en'; }}><span class="theme-glyph" aria-hidden="true"><Icon name="globe" size={17} /></span><span>English</span></button>
					</div>
					<p class="hint">{T('Язык применяется ко всем разделам приложения.', 'Language applies across the whole application.')}</p>
				</section>
			{/if}

			<!-- ================= RECOGNITION MODELS ================= -->
			{#if tab === 'recognition'}
				<section class="settings-card" aria-label={T('Качество распознавания речи', 'Recognition quality')}>
					<div class="card-head"><h3>{T('Качество распознавания речи', 'Recognition quality')}</h3><span class="card-sub">{T('Локальные модели', 'Local models')}</span></div>
					{#if !p.browserMode}
						{#if p.asrCatalogLoading && !p.asrCatalog}<p class="hint" role="status">{T('Проверяю кеш моделей…', 'Checking model cache…')}</p>{/if}
						<div class="variant-list">
							{#each baseVariants as variant (variant.id)}
								<div class="variant-row">
									<div class="variant-copy"><strong>{variant.id === 'v3_e2e_ctc.int8' ? T('Стандарт · INT8', 'Standard · INT8') : T('Без квантования · FP32', 'Unquantized · FP32')}</strong><small>{variant.id} · {Math.round(variant.total_bytes / 1_000_000)} MB{variant.vram_hint_mb ? ` · ~${variant.vram_hint_mb} МБ VRAM` : ''}</small>{#if variant.recommended_use}<small class="muted-hint">{modelDescription(variant.id, locale, variant.recommended_use)}</small>{/if}</div>
									{#if p.asrCatalog?.selected === variant.id && variant.installed}<span class="badge-selected">{T('Выбрана', 'Selected')}</span>{:else}<button type="button" class="btn ghost" disabled={!!p.asrAction || p.asrCatalogLoading || p.asrDownloadPending || p.model.downloading || p.recording || p.finalizing} onclick={() => p.useAsrVariant(variant)}>{variant.installed ? T('Выбрать', 'Select') : T('Загрузить', 'Download')} {variant.precision.toUpperCase()}</button>{/if}
								</div>
							{/each}
							{#if p.asrDownloadPending && p.model.downloading}<div class="variant-row" role="status"><progress aria-label={T('Загрузка модели', 'Downloading model')} value={p.model.downloaded_bytes} max={p.model.total_bytes}></progress><button type="button" class="btn ghost" onclick={p.cancelModelDownload}>{T('Отмена', 'Cancel')}</button></div>{/if}
						</div>
						{#if p.asrCatalogError}<p class="warn-inline" role="alert">{p.asrCatalogError}</p>{/if}
					{:else}<p class="hint">{T('В веб-режиме распознавание выполняется на сервере.', 'In web mode recognition runs on the server.')}</p>{/if}
				</section>
			{/if}

			{#if tab === 'recognition' && !p.browserMode}
					<section class="settings-card" aria-label={T('Все модели распознавания', 'All recognition models')}>
						<div class="card-head"><h3>{T('Дополнительные модели', 'Additional models')}</h3><span class="card-sub">CTC / {T('Мультиязычная', 'Multilingual')} / RNNT</span></div>
						<div class="variant-list">
							{#each extraVariants as variant (variant.id)}
								<div class="variant-row"><div class="variant-copy"><strong>{variant.display_name ?? variant.precision.toUpperCase()}</strong><small>{variant.id} · {Math.round(variant.total_bytes / 1_000_000)} MB{variant.vram_hint_mb ? ` · ~${variant.vram_hint_mb} МБ VRAM` : ''}</small>{#if variant.recommended_use}<small class="muted-hint">{modelDescription(variant.id, locale, variant.recommended_use)}</small>{/if}</div>{#if p.asrCatalog?.selected === variant.id && variant.installed}<span class="badge-selected">{T('Выбрана', 'Selected')}</span>{:else}<button type="button" class="btn ghost" disabled={!!p.asrAction || p.asrCatalogLoading || p.asrDownloadPending || p.model.downloading || p.recording || p.finalizing} onclick={() => p.useAsrVariant(variant)}>{variant.installed ? T('Выбрать', 'Select') : T('Загрузить', 'Download')} {variant.id}</button>{/if}</div>
							{/each}
						</div>
					</section>

					<section class="settings-card" aria-label={T('Модель говорящих', 'Speaker model')}>
						<div class="card-head"><h3>{T('Модель говорящих', 'Speaker model')}</h3><span class="card-sub">27 MB</span></div>
						<div class="btn-row wrap"><button type="button" class="btn ghost" disabled={p.diarizationBusy} onclick={p.downloadDiarizationModel}>{p.diarizationBusy ? T('Загрузка…', 'Downloading…') : T('Загрузить модель говорящих', 'Download speaker model')}</button>{#if !p.model.installed}<button type="button" class="btn ghost" disabled={p.model.downloading} onclick={p.downloadBaseModel}>{T('Скачать базовую модель', 'Download base model')}</button>{/if}</div>
						{#if p.modelDirectory}<p class="hint">{T('Папка модели GigaAM', 'GigaAM model folder')}: <code>{p.modelDirectory}</code></p>{/if}
						<p class="hint" role="status">{p.model.installed ? T('Базовая модель установлена', 'Base model installed') : T('Не установлена', 'Not installed')}</p>
					</section>
			{/if}

			<!-- ================= RUNTIME ================= -->
			{#if tab === 'runtime'}
				{#if !p.browserMode}
					<section class="settings-card" aria-label={T('Устройство выполнения и GPU', 'Execution device & GPU')}>
						<div class="card-head"><h3>{T('Устройство выполнения и GPU', 'Execution device & GPU')}</h3><span class="card-sub">DirectML / CUDA 13</span></div>
						{#if gpuStatus}
							<p class="gpu-summary-line"><strong>{gpuStatus.gpus[0]?.name ?? T('GPU не обнаружен', 'No GPU detected')}</strong>{#if gpuStatus.gpus[0]?.total_vram_mb != null} · VRAM {gpuStatus.gpus[0].free_vram_mb}/{gpuStatus.gpus[0].total_vram_mb} {T('МБ свободно', 'MB free')}{/if}{#if gpuStatus.gpus[0]?.cuda_driver_version} · CUDA driver {gpuStatus.gpus[0].cuda_driver_version}{/if}</p>
							{#if gpuStatus.warning}<p class="warn-inline">{gpuStatus.warning}</p>{/if}
						{/if}
						<div class="field-grid">
							<label class="field-block"><span class="field-label">{T('Политика устройства', 'Device mode')}</span><select value={p.deviceConfig.mode} onchange={(e) => p.updateDeviceConfig({ ...p.deviceConfig, mode: e.currentTarget.value })}><option value="auto">{T('Авто (GPU → CPU fallback)', 'Auto (GPU → CPU)')}</option><option value="gpu_only">{T('Только GPU (ошибка вместо CPU)', 'GPU only (strict)')}</option><option value="cpu_only">{T('Только CPU', 'CPU only')}</option></select></label>
							<label class="field-block"><span class="field-label">{T('Предпочтительный GPU backend', 'Preferred GPU backend')}</span><select value={p.deviceConfig.preferred_gpu} onchange={(e) => p.updateDeviceConfig({ ...p.deviceConfig, preferred_gpu: e.currentTarget.value })}><option value="auto">{T('Авто (CUDA если готов → DirectML)', 'Auto (CUDA → DirectML)')}</option><option value="direct_ml">DirectML (Windows GPU)</option><option value="cuda">NVIDIA CUDA 13 + cuDNN 9</option></select></label>
						</div>
						<div class="btn-row wrap">
							<button type="button" class="btn ghost" disabled={p.cudaInstalling} onclick={p.installCudaRuntimePack}>{p.cudaInstalling ? T('Установка / проверка CUDA…', 'Installing / verifying CUDA…') : (p.cudaError ? (gpuStatus?.cuda_runtime_installed ? T('Повторить проверку CUDA', 'Re-verify CUDA') : T('Повторить установку CUDA', 'Retry CUDA install')) : (gpuStatus?.cuda_runtime_installed ? T('Проверить CUDA ещё раз', 'Verify CUDA again') : T('Установить CUDA 13 + cuDNN 9 runtime', 'Install CUDA 13 + cuDNN 9 runtime')))}</button>
							<button type="button" class="btn ghost" disabled={p.sidecarInstalling} onclick={p.installSidecarRuntime}>{p.sidecarInstalling ? T('Установка / запуск sidecar…', 'Installing / starting sidecar…') : (p.sidecarError ? T('Повторить запуск sidecar', 'Retry sidecar') : (p.sidecarStatus?.running ? T('Проверить sidecar ещё раз', 'Check sidecar again') : (p.sidecarStatus?.installed ? T('Запустить и проверить sidecar', 'Start and check sidecar') : T('Установить sidecar onnx-asr (для RNNT)', 'Install sidecar onnx-asr (for RNNT)'))))}</button>
							<button type="button" class="btn ghost" onclick={p.unloadAsrFromMemory}>{T('Выгрузить модель из VRAM/RAM', 'Unload ASR from VRAM/RAM')}</button>
						</div>
						<div class="runtime-feedback">
							{#if !gpuStatus}<p class="hint" role="status">{T('Проверка состояния GPU…', 'Checking GPU status…')}</p>{:else if gpuStatus.cuda_runtime_installed}<p class={gpuStatus.cuda_available_now ? 'status-inline' : 'hint'} role="status">{gpuStatus.cuda_available_now ? T('CUDA: GPU-инференс проверен', 'CUDA: GPU inference verified') : T('CUDA runtime установлен, но GPU-проверка не пройдена', 'CUDA runtime installed but GPU check failed')}</p>{/if}
							{#if p.cudaProgress}<div class="runtime-progress" role="status"><span>{p.cudaProgress.stage}</span>{#if p.cudaProgress.total > 0}<progress aria-label={T('Прогресс CUDA', 'CUDA progress')} max={p.cudaProgress.total} value={p.cudaProgress.downloaded}></progress><small>{Math.min(100, Math.round(100 * p.cudaProgress.downloaded / p.cudaProgress.total))}% · {Math.round(p.cudaProgress.downloaded / 1_000_000)} / {Math.round(p.cudaProgress.total / 1_000_000)} MB</small>{:else if p.cudaInstalling}<progress aria-label={T('Этап CUDA', 'CUDA stage')}></progress>{/if}</div>{/if}
							{#if p.cudaError}<p class="warn-inline" role="alert">{p.cudaError}</p>{:else if gpuStatus?.cuda_error && !gpuStatus.cuda_available_now}<p class="warn-inline" role="alert">{gpuStatus.cuda_error}</p>{/if}
							{#if p.sidecarStatus?.running}<p class="status-inline" role="status">{T('Sidecar запущен, health-check пройден', 'Sidecar running, health check passed')}</p>{#if p.sidecarStatus.providers.length}<small class="muted-hint">{p.sidecarStatus.providers.join(', ')}</small>{/if}{:else if p.sidecarStatus?.installed}<p class="hint" role="status">{T('Sidecar установлен, но не запущен', 'Sidecar installed but not running')}</p>{/if}
							{#if p.sidecarProgress}<div class="runtime-progress" role="status"><span>{p.sidecarProgress}</span>{#if p.sidecarInstalling}<progress aria-label={T('Этап sidecar', 'Sidecar stage')}></progress>{/if}</div>{/if}
							{#if p.sidecarError}<p class="warn-inline" role="alert">{p.sidecarError}</p>{:else if p.sidecarStatus?.error}<p class="warn-inline" role="alert">{p.sidecarStatus.error}</p>{/if}
						</div>
						<label class="check-row"><input type="checkbox" checked={p.deviceConfig.simulate_gpu_unavailable} onchange={(e) => p.updateDeviceConfig({ ...p.deviceConfig, simulate_gpu_unavailable: e.currentTarget.checked })} /> <span>{T('Тестовый режим: эмулировать отказ GPU', 'Test mode: simulate GPU unavailable')}</span></label>
					</section>

				{:else}<section class="settings-card"><p class="hint">{T('В веб-режиме среда выполнения управляется сервером.', 'In web mode the runtime is managed by the server.')}</p></section>{/if}
			{/if}

			<!-- ================= EXTERNAL SERVICES ================= -->
			{#if tab === 'external'}
				<section class="settings-card" aria-label={T('Внешний STT', 'External STT')}>
					<div class="card-head"><h3>{T('Внешний OpenAI-совместимый STT', 'External OpenAI-compatible STT')}</h3><span class="card-sub">/v1/audio/transcriptions</span></div>
					<p class="hint">{T('Используется только для очереди файлов. Аудио отправляется на указанный сервер.', 'Used for queued files only. Audio is sent to the configured server.')}</p>
					<label class="check-row"><input type="checkbox" bind:checked={externalStt.enabled} /> <span>{T('Использовать внешний STT', 'Use external STT')}</span></label>
					<div class="field-block"><label class="field-label" for="set-stt-url">Base URL</label><input id="set-stt-url" bind:value={externalStt.base_url} placeholder="http://127.0.0.1:8787/v1" /></div>
					<div class="field-grid">
						<label class="field-block"><span class="field-label">{T('Модель STT', 'STT model')}</span><input bind:value={externalStt.model} placeholder="gigaam-v3-e2e-rnnt" /></label>
						<label class="field-block"><span class="field-label">{T('Язык (необязательно)', 'Language (optional)')}</span><input bind:value={externalStt.language} placeholder="ru" /></label>
					</div>
					<div class="field-block"><label class="field-label" for="set-stt-key">{T('API-ключ (хранится в системном keyring)', 'API key (stored in OS keyring)')}</label><input id="set-stt-key" type="password" autocomplete="off" bind:value={externalSttApiKey} placeholder={externalStt.has_api_key ? T('•••••••• (ключ сохранён)', '•••••••• (key saved)') : T('Оставьте пустым для локального сервера', 'Leave blank for local server')} /></div>
					<label class="check-row"><input type="checkbox" bind:checked={externalStt.remote_consent_given} /> <span>{T('Разрешить отправку аудио на удалённый хост', 'Consent to send audio to a remote host')}</span></label>
					<div class="btn-row wrap"><button type="button" class="btn ghost" disabled={p.externalSttBusy} onclick={p.checkExternalStt}>{T('Проверить /v1/models', 'Test /v1/models')}</button><button type="button" class="btn primary" onclick={p.saveExternalStt}>{T('Сохранить STT', 'Save STT')}</button></div>
					{#if p.externalSttModels.length}<small class="muted-hint">{T('Модели', 'Models')}: {p.externalSttModels.join(', ')}</small>{/if}
				</section>
			{/if}

			<!-- ================= BEHAVIOR ================= -->
			{#if tab === 'behavior'}
				{#if !p.browserMode && p.shortcutSupported}
					<section class="settings-card" aria-label={T('Глобальный хоткей записи', 'Global recording shortcut')}>
						<div class="card-head"><h3>{T('Глобальный хоткей записи', 'Global recording shortcut')}</h3><span class="card-sub">{T('Работает в фоне', 'Works in background')}</span></div>
						<div class="inline-row"><input bind:value={shortcutValue} placeholder="Ctrl+Shift+R" disabled={p.shortcutBusy} aria-label={T('Сочетание клавиш', 'Key combination')} /><button type="button" class="btn ghost" disabled={p.shortcutBusy || !shortcutValue.trim() || shortcutValue === p.shortcutActive} onclick={() => p.setRecordShortcut(true)}>{p.shortcutEnabled ? T('Изменить', 'Change') : T('Включить хоткей', 'Enable shortcut')}</button>{#if p.shortcutEnabled}<button type="button" class="btn ghost" disabled={p.shortcutBusy} onclick={() => p.setRecordShortcut(false)}>{T('Выключить хоткей', 'Disable shortcut')}</button>{/if}</div>
						{#if p.shortcutEnabled}<p class="status-inline" role="status">{p.shortcutActive}</p>{/if}
						<p class="hint">{T('Сохраняется между перезапусками приложения. Работает даже когда окно свёрнуто или не в фокусе.', 'Persisted across restarts; works even when unfocused.')}</p>
						{#if p.shortcutError}<p class="warn-inline" role="alert">{p.shortcutError}</p>{/if}
					</section>
				{/if}
				<section class="settings-card" aria-label={T('Поведение распознавания', 'Recognition behavior')}>
					<div class="card-head"><h3>{T('Поведение распознавания', 'Recognition behavior')}</h3></div>
					<label class="check-row"><input type="checkbox" bind:checked={sentenceView} /> <span>{T('Объединять фрагменты фраз в связный текст', 'Join phrase fragments')}</span></label>
					{#if !p.browserMode}<label class="field-block"><span class="field-label">{T('Автокопирование после завершения', 'Auto-copy when finished')}</span><select bind:value={wsSettings.auto_copy}><option value="off">{T('Не копировать автоматически', 'Off')}</option><option value="transcript">{T('Копировать готовую расшифровку', 'Copy finished transcript')}</option><option value="summary">{T('Копировать готовое саммари', 'Copy finished summary')}</option></select></label>{/if}
					<label class="field-block"><span class="field-label">{T('Пунктуация при распознавании', 'Punctuation mode')}</span><select bind:value={wsSettings.punctuation}><option value="native">{T('Встроенная пунктуация модели', 'Native model punctuation')}</option><option value="local_rules">{T('Локальные правила капитализации и знаков', 'Local capitalization/punctuation rules')}</option><option value="off">{T('Выключена (сырой вывод)', 'Off (raw text)')}</option></select></label>
					<label class="check-row"><input type="checkbox" bind:checked={wsSettings.keep_audio} /> <span>{T('Сохранять аудиозапись после live-сеанса', 'Keep recorded audio after live session')}</span></label>
					<label class="check-row"><input type="checkbox" checked={!wsSettings.allow_external_network} onchange={(e) => wsSettings.allow_external_network = !e.currentTarget.checked} /> <span>{T('Строгий приватный режим (запретить любые внешние API и STT)', 'Strict private offline mode')}</span></label>
				</section>
			{/if}

			<!-- ================= SUMMARIZATION ================= -->
			{#if tab === 'summary'}
				<section class="settings-card" aria-label={L(s.sectionSummary)}>
					<div class="card-head"><h3>{L(s.sectionSummary)}</h3><span class="card-sub">{T('Локально или через API', 'Local or API')}</span></div>
					<div class="field-block"><span class="field-label">{T('Источник', 'Provider')}</span><Dropdown variant="select" label={T('Источник суммаризации', 'Summary source')} value={p.summarySource} items={[{value:'ollama',label:T('Ollama · локально', 'Ollama · local')},{value:'gguf',label:T('GGUF · локально', 'GGUF · local')},{value:'api',label:T('OpenAI-совместимый API', 'OpenAI-compatible API')}]} onchange={p.chooseSummarySource} /></div>
					{#if p.summarySource === 'ollama'}
						<div class="field-block"><span class="field-label">{T('Модель Ollama', 'Ollama model')}</span><div class="inline-row"><input type="search" bind:value={summaryModelSearch} placeholder={T('Поиск модели', 'Search models')} /><Dropdown variant="select" label={T('Модель Ollama', 'Ollama model')} value={ollamaModel} items={filteredOllama.map((m) => ({value:m,label:m}))} onchange={(v: string) => ollamaModel = v} /><button type="button" class="btn ghost" onclick={p.refreshOllamaModels}>{T('Обновить', 'Refresh')}</button></div></div>
					{:else if p.summarySource === 'gguf'}
						<div class="field-block"><span class="field-label">{T('Файл модели', 'Model file')}</span><div class="inline-row"><input aria-label={T('Файл модели', 'Model file')} readonly value={p.ggufPath} placeholder=".gguf" /><button type="button" class="btn ghost" onclick={p.pickGguf}>{T('Выбрать', 'Choose')}</button></div></div>
						<div class="field-block"><span class="field-label">{T('Локальный движок llama.cpp', 'Local llama.cpp engine')}</span><button type="button" class="btn ghost" disabled={p.runtimeInstalling} onclick={p.installGgufRuntime}>{T('Установить runtime', 'Install runtime')}</button></div>
						<p class="hint">{T('Runtime запускает выбранную GGUF-модель локально; не нужен для Ollama.', 'The runtime runs the chosen GGUF model locally; not needed for Ollama.')}</p>
						{#if p.managedGgufPath}<div class="btn-row wrap"><span class="status-inline">{T('Qwen3-4B установлена', 'Qwen3-4B installed')}</span><button type="button" class="btn ghost" onclick={p.chooseManagedGguf}>{T('Выбрать', 'Use')}</button></div>{:else}<button type="button" class="btn ghost" disabled={p.runtimeInstalling} onclick={p.downloadGgufModel}>{T('Скачать Qwen3-4B · 2,5 ГБ', 'Download Qwen3-4B · 2.5 GB')}</button>{/if}
						{#if p.modelProgress}<div role="status"><progress max={p.modelProgress.total} value={p.modelProgress.downloaded}></progress> {Math.floor(100 * p.modelProgress.downloaded / p.modelProgress.total)}%</div>{/if}
					{:else if p.summarySource === 'api'}
						<div class="field-block"><label class="field-label" for="set-sum-url">{T('Адрес API', 'API URL')}</label><input id="set-sum-url" bind:value={summaryEndpoint} /></div>
						<div class="field-block"><label class="field-label" for="set-sum-key">{T('Ключ API', 'API key')}</label><input id="set-sum-key" type="password" autocomplete="off" bind:value={summaryApiKey} placeholder={T('Сохранённый ключ используется, если поле пустое', 'Leave blank to use saved key')} /></div>
						<button type="button" class="btn ghost" disabled={p.summaryApiChecking} onclick={p.checkSummaryApi}>{T('Проверить подключение и получить модели', 'Check connection and load models')}</button>
						<div class="field-block"><span class="field-label">{T('Модель', 'Model')}</span><div class="inline-row"><input type="search" bind:value={summaryModelSearch} placeholder={T('Поиск модели', 'Search models')} /><Dropdown variant="select" label={T('Модель API', 'API model')} value={summaryModel} items={[{value:'',label:T('Выберите модель', 'Choose a model')}, ...filteredApi.map((m) => ({value:m,label:m}))]} onchange={(v: string) => summaryModel = v} /></div></div>
						<p class="hint">{T('Текст будет отправлен на указанный сервер. Ключ сохраняется в системном хранилище.', 'The transcript is sent to the selected server. The key is stored in the system credential store.')}</p>
					{/if}
					<div class="field-grid three">
						<label class="field-block"><span class="field-label">{T('Температура', 'Temperature')}</span><input type="number" step="0.1" min="0" max="2" bind:value={summaryTemp} /></label>
						<label class="field-block"><span class="field-label">{T('Максимум токенов', 'Max tokens')}</span><input type="number" step="100" min="128" max="16384" bind:value={summaryMaxTokens} /></label>
						<label class="field-block"><span class="field-label">{T('Таймаут (с)', 'Timeout (s)')}</span><input type="number" step="10" min="15" max="900" bind:value={summaryTimeoutSecs} /></label>
					</div>
					<label class="check-row"><input type="checkbox" bind:checked={wsSettings.auto_summarize} /> <span>{T('Автоматически создавать саммари после окончания распознавания', 'Auto-summarize after completion')}</span></label>
				</section>
			{/if}

			<!-- ================= DATA & ABOUT ================= -->
			{#if tab === 'about'}
				<section class="settings-card" aria-label={L(s.sectionData)}>
					<div class="card-head"><h3>VØXSTEN</h3><span class="card-sub">by NZDS/SOFTWARE</span></div>
					<p><strong>VØXSTEN by NZDS/SOFTWARE</strong></p>
					<p>{T('Издатель', 'Publisher')}: NZDS/SOFTWARE</p>
					<p>{T('Локальное распознавание речи, транскрибация и анализ аудио.', 'Local-first speech recognition, transcription and audio intelligence.')}</p>
					<p>Independent fork of GigaAM Desktop, originally developed by kwexz. MIT License. Upstream attribution is retained.</p>
					<p class="hint">Sound into substance.</p>
					<p class="hint">{p.appVersion} · b{p.buildId}</p>
					<button type="button" class="btn ghost" onclick={p.openGithub}>github.com/kwexz/GigaAM-Desktop</button>
				</section>
				{#if !p.browserMode}
					<section class="settings-card" aria-label={T('Данные: импорт из GigaAM Desktop', 'Data: import from GigaAM Desktop')}>
						<div class="card-head"><h3>{T('Импорт данных', 'Data import')}</h3><span class="card-sub">GigaAM Desktop</span></div>
						<p class="hint">{T('Закройте GigaAM Desktop. Эта операция копирует историю и сохранённый звук в пустую библиотеку VØXSTEN, не меняя оригинал. Настройки, ключи и очередь облачных копий не переносятся.', 'Close GigaAM Desktop first. This copies history and saved audio to an empty VØXSTEN library without changing the original. Settings, credentials and the cloud backup queue are not imported.')}</p>
						<button type="button" class="btn ghost" disabled={p.legacyBusy} onclick={p.inspectLegacy}>{T('Найти прежнюю библиотеку', 'Find previous library')}</button>
						{#if p.legacyLibrary?.available}
							<p class="hint">{p.legacyLibrary.legacy_root} · {p.legacyLibrary.recordings ?? '—'}</p>
							{#if p.legacyLibrary.already_imported}<p class="hint">{T('В VØXSTEN уже есть данные; объединение не выполняется.', 'VØXSTEN already has data; libraries are not merged.')}</p>{:else}<button type="button" class="btn ghost" disabled={p.legacyBusy || p.recording} onclick={p.copyLegacy}>{T('Скопировать библиотеку', 'Copy library')}</button>{/if}
						{:else if p.legacyLibrary}<p class="hint">{T('Прежняя библиотека не найдена.', 'No previous library found.')}</p>{/if}
						{#if p.legacyNotice}<p class="hint" role="status">{p.legacyNotice}</p>{/if}
					</section>
				{/if}
			{/if}
		</div>

		<footer class="settings-footer">
			{#if children}{@render children()}{/if}
			<div class="footer-actions"><button type="button" class="btn ghost" onclick={oncancel}>{L(s.cancel)}</button><button type="button" class="btn primary" onclick={onsave}>{L(s.save)}</button></div>
		</footer>
	</div>
</section>

<style>
	.settings-workspace {
		position: absolute;
		inset: 0;
		left: var(--settings-rail-offset, 0px);
		z-index: 60;
		display: grid;
		grid-template-columns: 250px minmax(0, 1fr);
		background: var(--bg);
		color: var(--text);
		font-family: var(--sans);
		overflow: hidden;
	}
	.settings-rail {
		display: flex;
		flex-direction: column;
		min-width: 0;
		background: var(--surface-2);
		border-right: 1px solid var(--border);
	}
	.rail-brand { display: flex; align-items: center; gap: 10px; padding: 20px 18px; border-bottom: 1px solid var(--border); }
	.rail-mark { display: grid; place-items: center; width: 38px; height: 38px; flex: none; border-radius: 11px; background: var(--accent-bright); color: #141317; box-shadow: inset 0 0 0 1px rgba(255,255,255,0.18); }
	.rail-brand-copy { display: flex; flex-direction: column; line-height: 1.2; }
	.rail-brand-copy strong { font-size: 13px; letter-spacing: 0.12em; }
	.rail-nav { display: flex; flex-direction: column; gap: 3px; padding: 14px 10px; overflow-y: auto; flex: 1; }
	.rail-item { display: flex; align-items: center; gap: 11px; width: 100%; min-height: 40px; padding: 0 12px; border: 1px solid transparent; border-radius: 9px; background: transparent; color: var(--muted); font-size: 12.5px; font-weight: 600; text-align: left; cursor: pointer; transition: background 0.14s ease, color 0.14s ease; }
	.rail-item:hover { background: var(--surface-3); color: var(--text); }
	.rail-item.active { background: var(--accent-soft); color: var(--accent-bright); border-color: var(--accent-border); }
	.rail-item :global(.vx-icon) { flex: none; }
	.rail-label { min-width: 0; }
	.rail-foot { padding: 14px 18px; border-top: 1px solid var(--border); }
	.rail-version { color: var(--muted-2); font: 500 10.5px var(--mono); }
	.settings-content { display: grid; grid-template-rows: auto minmax(0, 1fr) auto; min-width: 0; overflow: hidden; }
	.settings-topbar { display: flex; align-items: flex-start; justify-content: space-between; gap: 16px; padding: 22px 28px 18px; border-bottom: 1px solid var(--border); background: var(--surface); }
	.settings-heading { min-width: 0; }
	.eyebrow { display: block; margin-bottom: 6px; color: var(--accent-bright); font: 600 10.5px var(--mono); letter-spacing: 0.12em; text-transform: uppercase; }
	.settings-heading h2 { margin: 0; font-size: 22px; font-weight: 700; letter-spacing: -0.01em; }
	.settings-heading .hint { margin: 5px 0 0; }
	.settings-top-actions { display: flex; align-items: center; gap: 12px; flex: none; }
	.dirty-badge { display: inline-flex; align-items: center; gap: 7px; padding: 5px 10px; border: 1px solid var(--border); border-radius: 999px; color: var(--muted); font-size: 11px; }
	.dirty-dot { width: 7px; height: 7px; border-radius: 50%; background: var(--ok); }
	.dirty-badge.dirty { color: var(--warn); border-color: var(--warn); }
	.dirty-badge.dirty .dirty-dot { background: var(--warn); }
	.icon-btn { display: grid; place-items: center; width: 34px; height: 34px; border: 1px solid var(--border); border-radius: 9px; background: var(--surface-2); color: var(--muted); cursor: pointer; }
	.icon-btn:hover { color: var(--text); background: var(--surface-3); }
	.settings-scroll { overflow-y: auto; padding: 22px 28px 28px; display: grid; gap: 16px; align-content: start; }
	.settings-card { border: 1px solid var(--border); border-radius: 12px; background: var(--surface); padding: 18px 20px; display: grid; gap: 14px; }
	.card-head { display: flex; align-items: baseline; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
	.card-head h3 { margin: 0; font-size: 14px; font-weight: 700; }
	.card-sub { color: var(--muted); font-size: 11.5px; }
	.hint { color: var(--muted); font-size: 11.5px; margin: 0; }
	.muted-hint { color: var(--muted-2); font-size: 10.5px; }
	.status-inline { color: var(--ok-text); font-size: 11.5px; margin: 0; }
	.warn-inline { color: var(--warn); font-size: 11.5px; margin: 0; }
	.badge-selected { display: inline-flex; align-items: center; padding: 3px 9px; border: 1px solid var(--ok-border); border-radius: 999px; background: var(--ok-bg); color: var(--ok-text); font-size: 10.5px; font-weight: 600; }
	.theme-grid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 10px; }
	.theme-grid.two { grid-template-columns: repeat(2, minmax(0, 1fr)); }
	.theme-tile { display: flex; align-items: center; gap: 10px; padding: 14px 16px; border: 1px solid var(--border); border-radius: 10px; background: var(--surface-2); color: var(--text); font-size: 12.5px; font-weight: 600; cursor: pointer; }
	.theme-tile:hover { background: var(--surface-3); }
	.theme-tile.active { border-color: var(--accent); background: var(--accent-soft); color: var(--accent-bright); }
	.theme-glyph { display: grid; place-items: center; width: 20px; height: 20px; }
	.field-block { display: grid; gap: 6px; min-width: 0; }
	.field-label { color: var(--muted); font-size: 11.5px; font-weight: 600; }
	.field-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 14px; }
	.field-grid.three { grid-template-columns: repeat(3, minmax(0, 1fr)); }
	input, select { width: 100%; min-width: 0; padding: 8px 10px; border: 1px solid var(--border); border-radius: 8px; background: var(--surface-2); color: var(--text); font: 500 12px var(--sans); }
	input:focus, select:focus { outline: 2px solid var(--accent); outline-offset: -1px; }
	input[type="checkbox"] { width: 16px; height: 16px; flex: none; accent-color: var(--accent); padding: 0; }
	.check-row { display: flex; align-items: flex-start; gap: 10px; font-size: 12px; line-height: 1.4; cursor: pointer; }
	.inline-row { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
	.inline-row input { flex: 1; min-width: 140px; }
	.btn { padding: 8px 14px; border: 1px solid var(--border); border-radius: 8px; background: var(--surface-2); color: var(--text); font: 600 12px var(--sans); cursor: pointer; white-space: nowrap; }
	.btn:hover:not(:disabled) { background: var(--surface-3); }
	.btn:disabled { opacity: 0.5; cursor: not-allowed; }
	.btn.primary { background: var(--accent); border-color: var(--accent); color: #fff; }
	.btn.primary:hover:not(:disabled) { background: var(--accent-hover); }
	.btn-row { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
	.variant-list { display: grid; gap: 10px; }
	.variant-row { display: flex; align-items: center; justify-content: space-between; gap: 14px; padding: 12px 14px; border: 1px solid var(--border); border-radius: 9px; background: var(--surface-2); }
	.variant-copy { display: grid; gap: 3px; min-width: 0; }
	.variant-copy strong { font-size: 12.5px; }
	.variant-copy small { color: var(--muted); font-size: 10.5px; }
	.gpu-summary-line { margin: 0; font-size: 12px; }
	.runtime-feedback { display: grid; gap: 6px; }
	.runtime-progress { display: grid; gap: 5px; padding: 10px 12px; border-radius: 8px; background: var(--surface-2); font-size: 11.5px; }
	.runtime-progress progress { width: 100%; accent-color: var(--accent); }
	code { font: 500 11px var(--mono); color: var(--accent-bright); }
	.settings-footer { display: flex; align-items: center; justify-content: space-between; gap: 16px; padding: 14px 28px; border-top: 1px solid var(--border); background: var(--surface); }
	.footer-actions { display: flex; gap: 8px; margin-left: auto; }
	@media (max-width: 900px) {
		.settings-workspace { grid-template-columns: 74px minmax(0, 1fr); }
		.rail-brand { padding: 14px 10px; justify-content: center; }
		.rail-brand-copy, .rail-label, .rail-version { display: none; }
		.rail-item { justify-content: center; padding: 0; }
		.settings-topbar, .settings-scroll, .settings-footer { padding-left: 16px; padding-right: 16px; }
		.field-grid, .field-grid.three { grid-template-columns: 1fr; }
	}
</style>
