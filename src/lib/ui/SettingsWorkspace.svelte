<script lang="ts">
	import type { Snippet } from 'svelte';
	import Dropdown from '#lib/Dropdown.svelte';
	import Icon from './Icon.svelte';
	import ErrorNotice from './ErrorNotice.svelte';
	import { modelDescription, modelTitle } from './catalog-copy.js';
	import type { IconName } from './icons.ts';
	import { s, tr, type SettingsLocale } from './settings-i18n.ts';
	import { type UiScale } from './ui-scale.ts';

	type Tab = 'appearance' | 'recognition' | 'runtime' | 'external' | 'behavior' | 'summary' | 'about';

	// Translation helper shared by all owned markup.
	const T = (ru: string, en: string) => tr({ ru, en }, locale);
	const L = (pair: { ru: string; en: string }) => tr(pair, locale);

	// All values are owned by +page.svelte and bound through props, so all
	// existing actions, persistence and transactions stay exactly where they are.
	type Props = {
		// appearance
		theme: 'system' | 'dark' | 'light';
		uiScale?: UiScale;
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
		asrDownloadVariant: string;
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
		uiScale = $bindable<UiScale>('auto'),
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
	const uiScaleOptions: Array<{ value: UiScale; ru: string; en: string }> = [
		{ value: 'auto', ru: 'Авто (по размеру окна)', en: 'Auto (fit window)' },
		{ value: '100', ru: '100% — базовый', en: '100% — baseline' },
		{ value: '110', ru: '110%', en: '110%' },
		{ value: '125', ru: '125%', en: '125%' },
		{ value: '150', ru: '150%', en: '150%' }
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
		appearance: { ru: 'Тема, язык и масштаб интерфейса рабочей станции.', en: 'Theme, language and interface scale of the workstation.' },
		recognition: { ru: 'Модели ASR, качество распознавания и готовые профили.', en: 'ASR models, recognition quality and ready-made profiles.' },
		runtime: { ru: 'Устройство выполнения, GPU и системные компоненты.', en: 'Execution device, GPU and system components.' },
		external: { ru: 'Внешние OpenAI-совместимые сервисы распознавания.', en: 'External OpenAI-compatible transcription services.' },
		behavior: { ru: 'Хоткеи, пунктуация, приватность и поведение записи.', en: 'Hotkeys, punctuation, privacy and recording behavior.' },
		summary: { ru: 'Локальные и внешние провайдеры саммаризации.', en: 'Local and external summarization providers.' },
		about: { ru: 'Импорт данных и информация о приложении.', en: 'Data import and application information.' }
	};
	const baseVariants = $derived((p.asrCatalog?.variants ?? []).filter((v) => v.id === 'v3_e2e_ctc.int8' || v.id === 'v3_e2e_ctc.fp32'));
	const extraVariants = $derived((p.asrCatalog?.variants ?? []).filter((v) => v.id !== 'v3_e2e_ctc.int8' && v.id !== 'v3_e2e_ctc.fp32'));
	const standalone = $derived(tab === 'recognition' || tab === 'runtime');
	const railItems = $derived(navItems.filter((item) => item.id !== 'recognition' && item.id !== 'runtime'));
	const filteredOllama = $derived([...new Set([ollamaModel, ...p.ollamaModels.filter((m) => m.toLowerCase().includes(summaryModelSearch.toLowerCase()))])].filter(Boolean));
	const filteredApi = $derived([...new Set([summaryModel, ...p.summaryApiModels.filter((m) => m.toLowerCase().includes(summaryModelSearch.toLowerCase()))])].filter(Boolean));

	type Variant = { id: string; display_name?: string; precision: string; installed: boolean; total_bytes: number; vram_hint_mb?: number; recommended_use?: string };
	type RuntimeTone = 'verified' | 'attention' | 'unavailable' | 'checking' | 'idle';
	type RuntimeState = { tone: RuntimeTone; label: string; detail: string };

	function formatMb(mb: number | null | undefined): string {
		if (mb == null || !Number.isFinite(mb)) return '—';
		if (mb >= 1000) return locale === 'ru' ? `${(mb / 1000).toFixed(1).replace('.', ',')} ГБ` : `${(mb / 1000).toFixed(1)} GB`;
		return locale === 'ru' ? `${Math.round(mb)} МБ` : `${Math.round(mb)} MB`;
	}
	function formatSize(bytes: number): string {
		if (!Number.isFinite(bytes) || bytes <= 0) return '—';
		return formatMb(bytes / 1_000_000);
	}
	// Instrument readouts never invent a value: a missing sample is labelled.
	function readMb(mb: number | null | undefined): string {
		return mb == null || !Number.isFinite(mb) ? T('н/д', 'n/a') : formatMb(mb);
	}
	function percent(done: number, total: number): number {
		if (!Number.isFinite(done) || !Number.isFinite(total) || total <= 0) return 0;
		return Math.max(0, Math.min(100, Math.round((100 * done) / total)));
	}
	function variantTitle(variant: Variant): string {
		return modelTitle(variant.id, locale, variant.display_name ?? variant.precision.toUpperCase());
	}
	function variantTag(variant: Variant): string {
		const id = variant.id.toLowerCase();
		if (id.includes('rnnt')) return 'RNNT';
		if (id.includes('multilingual')) return T('МУЛЬТИ', 'MULTI');
		return 'CTC';
	}
	function variantDownloading(variant: Variant): boolean {
		return !variant.installed && (p.asrDownloadVariant === variant.id || (p.asrAction === variant.id && p.asrDownloadPending));
	}

	const gpu = $derived(gpuStatus?.gpus?.[0] ?? null);
	const vramUsed = $derived(gpu?.used_vram_mb ?? null);
	const vramPercent = $derived(gpu?.total_vram_mb && vramUsed != null ? Math.min(100, Math.round((100 * vramUsed) / gpu.total_vram_mb)) : null);
	const selectedVariant = $derived((p.asrCatalog?.variants ?? []).find((v) => v.id === p.asrCatalog?.selected) ?? null);
	const installedCount = $derived((p.asrCatalog?.variants ?? []).filter((v) => v.installed).length);
	const catalogCount = $derived((p.asrCatalog?.variants ?? []).length);

	function modeText(mode: string): string {
		if (mode === 'gpu_only') return T('Только GPU, без отката на CPU', 'GPU only, no CPU fallback');
		if (mode === 'cpu_only') return T('Только CPU', 'CPU only');
		return T('Авто: GPU, при сбое CPU', 'Auto: GPU, CPU fallback');
	}
	function preferredGpuText(value: string): string {
		if (value === 'cuda') return 'CUDA';
		if (value === 'direct_ml') return 'DirectML';
		return T('Авто: CUDA → DirectML', 'Auto: CUDA → DirectML');
	}
	function activeBackendText(): string {
		const provider = gpuStatus?.active_provider;
		if (provider === 'CUDAExecutionProvider') return 'CUDA';
		if (provider === 'DmlExecutionProvider') return 'DirectML';
		if (provider === 'CPUExecutionProvider') return 'CPU';
		return T('Ещё не использовался', 'Not used yet');
	}
	function cudaState(): RuntimeState {
		if (!gpuStatus) return { tone: 'checking', label: T('Проверяется…', 'Checking…'), detail: T('Состояние GPU ещё не получено.', 'GPU state has not been received yet.') };
		const driver = gpu?.cuda_driver_version ? `CUDA ${gpu.cuda_driver_version}` : '';
		if (gpuStatus.cuda_available_now) return { tone: 'verified', label: T('CUDA: GPU-инференс проверен', 'CUDA: GPU inference verified'), detail: [driver, gpu?.compute_capability ? `sm_${gpu.compute_capability}` : ''].filter(Boolean).join(' · ') || T('Провайдер CUDA доступен.', 'CUDA provider is available.') };
		if (gpuStatus.cuda_runtime_installed) return { tone: 'attention', label: T('Установлено, проверка не пройдена', 'Installed, verification failed'), detail: gpuStatus.cuda_error || T('Runtime найден, но GPU-инференс не подтверждён.', 'Runtime is present, but GPU inference is not confirmed.') };
		if (gpu?.compute_capability) return { tone: 'unavailable', label: T('Runtime не установлен', 'Runtime not installed'), detail: T('GPU NVIDIA обнаружен — установите CUDA 13 + cuDNN 9 ниже.', 'NVIDIA GPU detected — install CUDA 13 + cuDNN 9 below.') };
		return { tone: 'unavailable', label: T('Не установлено', 'Not installed'), detail: T('Пакет CUDA 13 + cuDNN 9 не установлен.', 'CUDA 13 + cuDNN 9 runtime pack is not installed.') };
	}
	function directmlState(): RuntimeState {
		if (!gpuStatus) return { tone: 'checking', label: T('Проверяется…', 'Checking…'), detail: T('Состояние GPU ещё не получено.', 'GPU state has not been received yet.') };
		if (gpuStatus.directml_available_now) return { tone: 'verified', label: T('Доступен (тест DirectML пройден)', 'Available (DirectML probe passed)'), detail: T('Провайдер DirectML готов; активный backend определится при распознавании.', 'DirectML provider passed the probe; active backend is chosen during recognition.') };
		return gpu?.directml_dll_available
			? { tone: 'attention', label: T('Не подтверждён', 'Not confirmed'), detail: T('DLL DirectML найдена, GPU-проверка не пройдена.', 'DirectML DLL is present, but the GPU check did not pass.') }
			: { tone: 'unavailable', label: T('Не подтверждён', 'Not confirmed'), detail: T('DLL DirectML не найдена.', 'DirectML DLL was not found.') };
	}
	function cpuState(): RuntimeState {
		if (!gpuStatus) return { tone: 'checking', label: T('Проверяется…', 'Checking…'), detail: T('Состояние GPU ещё не получено.', 'GPU state has not been received yet.') };
		if (gpuStatus.active_provider === 'CPUExecutionProvider') return { tone: 'verified', label: T('CPU — активный провайдер', 'CPU is the active provider'), detail: T('Провайдер отчёта — CPUExecutionProvider.', 'The reported provider is CPUExecutionProvider.') };
		if (gpuStatus.fallback_reason) return { tone: 'attention', label: T('Резервный путь', 'Fallback path'), detail: gpuStatus.fallback_reason };
		if (p.deviceConfig?.mode === 'gpu_only') return { tone: 'idle', label: T('Откат запрещён политикой', 'Fallback disabled by policy'), detail: T('Режим «Только GPU» не допускает запуск на CPU.', 'GPU-only mode does not allow a CPU run.') };
		return { tone: 'idle', label: T('Не использовался', 'Not used yet'), detail: T('CPU применяется, когда GPU недоступен (режим «Авто»).', 'CPU is used when the GPU is unavailable (Auto mode).') };
	}
	function sidecarState(): RuntimeState {
		if (!p.sidecarStatus) return { tone: 'checking', label: T('Не проверено', 'Not checked'), detail: T('Статус sidecar ещё не получен.', 'Sidecar status has not been received yet.') };
		if (p.sidecarStatus.running) return { tone: 'verified', label: T('Sidecar запущен, health-check пройден', 'Sidecar running, health check passed'), detail: p.sidecarStatus.providers?.length ? p.sidecarStatus.providers.join(', ') : T('Провайдеры не сообщены.', 'No providers reported.') };
		if (p.sidecarStatus.installed) return { tone: 'attention', label: T('Sidecar установлен, но не запущен', 'Sidecar installed but not running'), detail: p.sidecarStatus.python_path || T('Запустите sidecar для RNNT-моделей.', 'Start the sidecar for RNNT models.') };
		return { tone: 'unavailable', label: T('Не установлен', 'Not installed'), detail: T('Нужен для RNNT-моделей (onnx-asr).', 'Required for RNNT models (onnx-asr).') };
	}
</script>

<section class="settings-workspace" class:standalone aria-label={L(s.workstationSettings)}>
	{#if !standalone}
		<aside class="settings-rail" aria-label={L(s.workspace)}>
			<div class="rail-brand">
				<span class="rail-mark" aria-hidden="true"><Icon name="settings" size={15} /></span>
				<span class="rail-brand-copy"><strong>{L(s.settings)}</strong><small>SETUP</small></span>
			</div>
			<nav class="rail-nav" aria-label={L(s.settings)}>
				{#each railItems as item (item.id)}
					<button
						type="button"
						class="rail-item"
						class:active={tab === item.id}
						aria-current={tab === item.id ? 'page' : undefined}
						aria-label={T(item.ru, item.en)}
						title={T(item.ru, item.en)}
						onclick={() => tab = item.id}
					>
						<Icon name={item.icon} size={16} />
						<span class="rail-label">{T(item.ru, item.en)}</span>
					</button>
				{/each}
			</nav>
			<div class="rail-foot"><span class="rail-version">v{p.appVersion} · b{p.buildId}</span></div>
		</aside>
	{/if}

	<div class="settings-content">
		<header class="settings-topbar">
			<div class="settings-heading">
				<span class="eyebrow">{L(s.workspace)} / {L(titles[tab])}</span>
				<h2>{L(titles[tab])}</h2>
				<p class="sub">{L(subtitles[tab])}</p>
			</div>
			<div class="settings-top-actions">
				<span class="save-state" class:dirty title={L(dirty ? s.unsaved : s.allSaved)}>
					<span class="save-dot" aria-hidden="true"></span>{L(dirty ? s.unsaved : s.allSaved)}
				</span>
				<button type="button" class="icon-btn" aria-label={L(s.close)} title={L(s.close)} onclick={onclose}><Icon name="close" size={14} /></button>
			</div>
		</header>

		<div class="settings-scroll">
			<!-- ================= APPEARANCE ================= -->
			{#if tab === 'appearance'}
				<section class="panel" aria-label={T('Оформление', 'Appearance')}>
					<header class="panel-head"><h3>{T('Тема интерфейса', 'Interface theme')}</h3><span class="panel-meta">{T('Тёмная / светлая / системная', 'Dark / light / system')}</span></header>
					<div class="panel-body">
						<div class="key-group three" role="group" aria-label={T('Тема интерфейса', 'Interface theme')}>
							{#each [{ id: 'system', ru: 'Системная', en: 'System', icon: 'monitor' }, { id: 'dark', ru: 'Тёмная', en: 'Dark', icon: 'moon' }, { id: 'light', ru: 'Светлая', en: 'Light', icon: 'sun' }] as theme (theme.id)}
								<button type="button" class="key" class:active={p.theme === theme.id} aria-pressed={p.theme === theme.id} onclick={() => p.setTheme(theme.id as 'system' | 'dark' | 'light')}>
									<span class="key-icon" aria-hidden="true"><Icon name={theme.icon as IconName} size={16} /></span>
									<span>{T(theme.ru, theme.en)}</span>
								</button>
							{/each}
						</div>
					</div>
				</section>
				<section class="panel" aria-label={T('Язык интерфейса', 'Interface language')}>
					<header class="panel-head"><h3>{T('Язык интерфейса', 'Interface language')}</h3><span class="panel-meta">RU / EN</span></header>
					<div class="panel-body">
						<div class="key-group two" role="group" aria-label={T('Язык интерфейса', 'Interface language')}>
							<button type="button" class="key" class:active={locale === 'ru'} aria-pressed={locale === 'ru'} onclick={() => { locale = 'ru'; }}><span class="key-icon" aria-hidden="true"><Icon name="globe" size={16} /></span><span>Русский</span></button>
							<button type="button" class="key" class:active={locale === 'en'} aria-pressed={locale === 'en'} onclick={() => { locale = 'en'; }}><span class="key-icon" aria-hidden="true"><Icon name="globe" size={16} /></span><span>English</span></button>
						</div>
						<p class="note">{T('Язык применяется ко всем разделам приложения.', 'Language applies across the whole application.')}</p>
					</div>
				</section>
				<section class="panel" aria-label={T('Масштаб интерфейса', 'Interface scale')}>
					<header class="panel-head"><h3>{T('Масштаб интерфейса', 'Interface scale')}</h3><span class="panel-meta">AUTO / 100–150%</span></header>
					<div class="panel-body">
						<label class="field">
							<span class="field-label">{T('Масштаб', 'Scale')}</span>
							<select bind:value={uiScale}>
								{#each uiScaleOptions as option (option.value)}
									<option value={option.value}>{T(option.ru, option.en)}</option>
								{/each}
							</select>
						</label>
						<p class="note">{T('Авто подстраивается под размер окна: 1280×720, 1920×1080, 2560×1440 и 3840×2160. 100% — базовый масштаб рабочей станции; 110–150% увеличивают шрифт, кнопки и рабочие области.', 'Auto follows the window size at 1280×720, 1920×1080, 2560×1440 and 3840×2160. 100% is the baseline workstation scale; 110–150% enlarge type, controls and work areas.')}</p>
					</div>
				</section>
			{/if}

			<!-- ================= RECOGNITION MODELS ================= -->
			{#if tab === 'recognition'}
				<section class="panel" aria-label={T('Качество распознавания речи', 'Recognition quality')}>
					<header class="panel-head"><h3>{T('Качество распознавания речи', 'Recognition quality')}</h3><span class="panel-meta">{T('Локальные модели', 'Local models')}</span></header>
					<div class="panel-body">
						{#if !p.browserMode}
							{#if p.asrCatalogLoading && !p.asrCatalog}<p class="note" role="status">{T('Проверяю кеш моделей…', 'Checking model cache…')}</p>{/if}
							{#if p.asrCatalog}
								<div class="current">
									<span class="current-label">{T('Активная модель', 'Active model')}</span>
									<span class="current-value">{selectedVariant ? variantTitle(selectedVariant) : T('Не выбрана', 'None selected')}</span>
									<span class="current-meta">{T('установлено', 'installed')} {installedCount}/{catalogCount}</span>
								</div>
							{/if}
							<div class="module-list">
								{#each baseVariants as variant (variant.id)}
									<article class="module" class:chosen={p.asrCatalog?.selected === variant.id && variant.installed}>
										<div class="module-top">
											<span class="module-tags"><span class="tag">{variantTag(variant)}</span><span class="tag">{variant.precision.toUpperCase()}</span></span>
											{#if p.asrCatalog?.selected === variant.id && variant.installed}<span class="state on">{T('Выбрана', 'Selected')}</span>{:else if variantDownloading(variant)}<span class="state busy">{T('Загрузка…', 'Downloading…')}</span>{:else if variant.installed}<span class="state">{T('Установлена', 'Installed')}</span>{:else}<span class="state off">{T('Не установлена', 'Not installed')}</span>{/if}
										</div>
										<h4>{variantTitle(variant)}</h4>
										{#if variant.recommended_use}<p class="module-purpose">{modelDescription(variant.id, locale, variant.recommended_use)}</p>{/if}
										<dl class="spec-row">
											<div><dt>{T('На диске', 'On disk')}</dt><dd>{formatSize(variant.total_bytes)}</dd></div>
											<div><dt>VRAM · {T('оценка', 'est.')}</dt><dd>{variant.vram_hint_mb ? `~${formatMb(variant.vram_hint_mb)}` : T('н/д', 'n/a')}</dd></div>
											<div><dt>{T('Точность', 'Precision')}</dt><dd>{variant.precision.toUpperCase()}</dd></div>
										</dl>
										<div class="module-foot">
											<code class="tech">{variant.id}</code>
											{#if p.asrCatalog?.selected === variant.id && variant.installed}<span class="quiet">{T('Текущая модель', 'Current model')}</span>{:else}<button type="button" class="btn" aria-label={`${variantDownloading(variant) ? T('Загрузка…', 'Downloading…') : (variant.installed ? T('Выбрать', 'Select') : T('Загрузить', 'Download'))} ${variantTitle(variant)}`} disabled={!!p.asrAction || p.asrCatalogLoading || p.asrDownloadPending || p.model.downloading || p.recording || p.finalizing} onclick={() => p.useAsrVariant(variant)}>{variantDownloading(variant) ? T('Загрузка…', 'Downloading…') : (variant.installed ? T('Выбрать', 'Select') : T('Загрузить', 'Download'))}</button>{/if}
										</div>
									</article>
								{/each}
							</div>
							{#if p.asrDownloadPending && p.model.downloading}
								<div class="progress-row" role="status">
									<progress aria-label={T('Загрузка модели', 'Downloading model')} value={p.model.downloaded_bytes} max={Math.max(1, p.model.total_bytes)}></progress>
									<span class="mono">{percent(p.model.downloaded_bytes, p.model.total_bytes)}%</span>
									<button type="button" class="btn" onclick={p.cancelModelDownload}>{T('Отмена', 'Cancel')}</button>
								</div>
							{/if}
							{#if p.asrCatalogError}<div class="alert" role="alert"><ErrorNotice error={p.asrCatalogError} {locale}/></div>{/if}
						{:else}<p class="note">{T('В веб-режиме распознавание выполняется на сервере.', 'In web mode recognition runs on the server.')}</p>{/if}
					</div>
				</section>
			{/if}

			{#if tab === 'recognition' && !p.browserMode}
				<section class="panel" aria-label={T('Все модели распознавания', 'All recognition models')}>
					<header class="panel-head"><h3>{T('Дополнительные модели', 'Additional models')}</h3><span class="panel-meta">CTC / {T('Мультиязычная', 'Multilingual')} / RNNT</span></header>
					<div class="panel-body">
						<div class="module-list">
							{#each extraVariants as variant (variant.id)}
								<article class="module" class:chosen={p.asrCatalog?.selected === variant.id && variant.installed}>
									<div class="module-top">
										<span class="module-tags"><span class="tag">{variantTag(variant)}</span><span class="tag">{variant.precision.toUpperCase()}</span></span>
										{#if p.asrCatalog?.selected === variant.id && variant.installed}<span class="state on">{T('Выбрана', 'Selected')}</span>{:else if variantDownloading(variant)}<span class="state busy">{T('Загрузка…', 'Downloading…')}</span>{:else if variant.installed}<span class="state">{T('Установлена', 'Installed')}</span>{:else}<span class="state off">{T('Не установлена', 'Not installed')}</span>{/if}
									</div>
									<h4>{variantTitle(variant)}</h4>
									{#if variant.recommended_use}<p class="module-purpose">{modelDescription(variant.id, locale, variant.recommended_use)}</p>{/if}
									<dl class="spec-row">
										<div><dt>{T('На диске', 'On disk')}</dt><dd>{formatSize(variant.total_bytes)}</dd></div>
										<div><dt>VRAM · {T('оценка', 'est.')}</dt><dd>{variant.vram_hint_mb ? `~${formatMb(variant.vram_hint_mb)}` : T('н/д', 'n/a')}</dd></div>
										<div><dt>{T('Точность', 'Precision')}</dt><dd>{variant.precision.toUpperCase()}</dd></div>
									</dl>
									<div class="module-foot">
										<code class="tech">{variant.id}</code>
										{#if p.asrCatalog?.selected === variant.id && variant.installed}<span class="quiet">{T('Текущая модель', 'Current model')}</span>{:else}<button type="button" class="btn" aria-label={`${variantDownloading(variant) ? T('Загрузка…', 'Downloading…') : (variant.installed ? T('Выбрать', 'Select') : T('Загрузить', 'Download'))} ${variantTitle(variant)}`} disabled={!!p.asrAction || p.asrCatalogLoading || p.asrDownloadPending || p.model.downloading || p.recording || p.finalizing} onclick={() => p.useAsrVariant(variant)}>{variantDownloading(variant) ? T('Загрузка…', 'Downloading…') : (variant.installed ? T('Выбрать', 'Select') : T('Загрузить', 'Download'))}</button>{/if}
									</div>
								</article>
							{/each}
						</div>
					</div>
				</section>

				<section class="panel" aria-label={T('Модель говорящих', 'Speaker model')}>
					<header class="panel-head"><h3>{T('Модель говорящих', 'Speaker model')}</h3><span class="panel-meta">{T('27 МБ · диаризация', '27 MB · diarization')}</span></header>
					<div class="panel-body">
						<div class="action-bar">
							<button type="button" class="btn" disabled={p.diarizationBusy} onclick={p.downloadDiarizationModel}>{p.diarizationBusy ? T('Загрузка…', 'Downloading…') : T('Загрузить модель говорящих', 'Download speaker model')}</button>
							{#if !p.model.installed}<button type="button" class="btn" disabled={p.model.downloading} onclick={p.downloadBaseModel}>{T('Скачать базовую модель', 'Download base model')}</button>{/if}
						</div>
						{#if p.modelDirectory}<p class="note">{T('Папка модели GigaAM', 'GigaAM model folder')}: <code>{p.modelDirectory}</code></p>{/if}
						<p class="note" role="status">{p.model.installed ? T('Базовая модель установлена', 'Base model installed') : T('Не установлена', 'Not installed')}</p>
					</div>
				</section>
			{/if}

			<!-- ================= RUNTIME ================= -->
			{#if tab === 'runtime'}
				{#if !p.browserMode}
					<section class="panel" aria-label={T('Устройство выполнения и GPU', 'Execution device & GPU')}>
						<header class="panel-head"><h3>{T('Устройство выполнения и GPU', 'Execution device & GPU')}</h3><span class="panel-meta">CUDA 13 · cuDNN 9 · DirectML</span></header>
						<div class="panel-body">
							{#if gpuStatus}
								<div class="display">
									<div class="display-head">
										<span class="display-label">ASR ENGINE</span>
										<span class="display-flag">{gpu ? T('GPU ОБНАРУЖЕН', 'GPU DETECTED') : T('GPU НЕ ОБНАРУЖЕН', 'NO GPU')}</span>
									</div>
									<div class="readouts">
										<div class="readout wide"><span>DEVICE</span><strong>{gpu?.name ?? T('Не обнаружен', 'Not detected')}</strong></div>
										<div class="readout"><span>VRAM</span><strong>{readMb(vramUsed)} / {readMb(gpu?.total_vram_mb)}</strong></div>
										<div class="readout"><span>CUDA</span><strong>{gpu?.cuda_driver_version ?? T('н/д', 'n/a')}</strong></div>
										<div class="readout"><span>COMPUTE</span><strong>{gpu?.compute_capability ? `sm_${gpu.compute_capability}` : T('н/д', 'n/a')}</strong></div>
										<div class="readout"><span>BACKEND</span><strong>{activeBackendText()}</strong></div>
										<div class="readout"><span>POLICY</span><strong>{modeText(p.deviceConfig.mode)}</strong></div>
									</div>
									{#if vramPercent != null}
										<div class="vram-bar" class:hot={vramPercent > 85} role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={vramPercent} aria-label={T('Память GPU', 'GPU memory')}><span style={`width:${vramPercent}%`}></span></div>
										<div class="vram-legend"><span>{vramPercent}%</span><span>{T('свободно', 'free')} {readMb(gpu?.free_vram_mb)}</span></div>
									{/if}
								</div>
							{:else}
								<p class="note" role="status">{T('Проверка состояния GPU…', 'Checking GPU status…')}</p>
							{/if}
							<div class="status-list" role="group" aria-label={T('Состояние компонентов', 'Component status')}>
								{#each [{ key: 'cuda', name: 'CUDA 13 + cuDNN 9', state: cudaState() }, { key: 'directml', name: 'DirectML', state: directmlState() }, { key: 'sidecar', name: 'onnx-asr sidecar', state: sidecarState() }, { key: 'cpu', name: T('CPU (резерв)', 'CPU (fallback)'), state: cpuState() }] as row (row.key)}
									<div class="status-row" class:verified={row.state.tone === 'verified'} class:attention={row.state.tone === 'attention'} class:unavailable={row.state.tone === 'unavailable'} class:idle={row.state.tone === 'idle'}>
										<span class="dot" aria-hidden="true"></span>
										<div class="status-copy"><strong>{row.name}</strong><span class="status-label">{row.state.label}</span><span class="status-detail">{row.state.detail}</span></div>
									</div>
								{/each}
							</div>
							{#if gpuStatus?.fallback_reason}<p class="note">{T('Причина отката', 'Fallback reason')}: <span class="mono">{gpuStatus.fallback_reason}</span></p>{/if}
							{#if gpuStatus?.warning}<p class="alert" role="alert">{gpuStatus.warning}</p>{/if}
						</div>
					</section>

					<section class="panel" aria-label={T('Политика устройства', 'Device policy')}>
						<header class="panel-head"><h3>{T('Политика устройства', 'Device policy')}</h3><span class="panel-meta">{T('Предпочтение', 'Preference')}: {preferredGpuText(p.deviceConfig.preferred_gpu)}</span></header>
						<div class="panel-body">
							<div class="field-grid">
								<label class="field"><span class="field-label">{T('Политика устройства', 'Device mode')}</span><select value={p.deviceConfig.mode} onchange={(e) => p.updateDeviceConfig({ ...p.deviceConfig, mode: e.currentTarget.value })}><option value="auto">{T('Авто (GPU → CPU)', 'Auto (GPU → CPU)')}</option><option value="gpu_only">{T('Только GPU (ошибка вместо CPU)', 'GPU only (strict)')}</option><option value="cpu_only">{T('Только CPU', 'CPU only')}</option></select></label>
								<label class="field"><span class="field-label">{T('Предпочтительный GPU backend', 'Preferred GPU backend')}</span><select value={p.deviceConfig.preferred_gpu} onchange={(e) => p.updateDeviceConfig({ ...p.deviceConfig, preferred_gpu: e.currentTarget.value })}><option value="auto">{T('Авто (CUDA если готов → DirectML)', 'Auto (CUDA → DirectML)')}</option><option value="direct_ml">DirectML (Windows GPU)</option><option value="cuda">NVIDIA CUDA 13 + cuDNN 9</option></select></label>
							</div>
							<label class="check"><input type="checkbox" checked={p.deviceConfig.simulate_gpu_unavailable} onchange={(e) => p.updateDeviceConfig({ ...p.deviceConfig, simulate_gpu_unavailable: e.currentTarget.checked })} /> <span>{T('Тестовый режим: эмулировать отказ GPU', 'Test mode: simulate GPU unavailable')}</span></label>
						</div>
					</section>

					<section class="panel" aria-label={T('Компоненты среды выполнения', 'Runtime components')}>
						<header class="panel-head"><h3>{T('Компоненты среды выполнения', 'Runtime components')}</h3><span class="panel-meta">CUDA · DirectML · sidecar</span></header>
						<div class="panel-body">
							<div class="action-bar">
								<button type="button" class="btn" disabled={p.cudaInstalling} onclick={p.installCudaRuntimePack}>{p.cudaInstalling ? T('Установка / проверка CUDA…', 'Installing / verifying CUDA…') : (p.cudaError ? (gpuStatus?.cuda_runtime_installed ? T('Повторить проверку CUDA', 'Re-verify CUDA') : T('Повторить установку CUDA', 'Retry CUDA install')) : (gpuStatus?.cuda_runtime_installed ? T('Проверить CUDA ещё раз', 'Verify CUDA again') : T('Установить CUDA 13 + cuDNN 9 runtime', 'Install CUDA 13 + cuDNN 9 runtime')))}</button>
								<button type="button" class="btn" disabled={p.sidecarInstalling} onclick={p.installSidecarRuntime}>{p.sidecarInstalling ? T('Установка / запуск sidecar…', 'Installing / starting sidecar…') : (p.sidecarError ? T('Повторить запуск sidecar', 'Retry sidecar') : (p.sidecarStatus?.running ? T('Проверить sidecar ещё раз', 'Check sidecar again') : (p.sidecarStatus?.installed ? T('Запустить и проверить sidecar', 'Start and check sidecar') : T('Установить sidecar onnx-asr (для RNNT)', 'Install sidecar onnx-asr (for RNNT)'))))}</button>
								<button type="button" class="btn" onclick={p.unloadAsrFromMemory}>{T('Выгрузить модель из VRAM/RAM', 'Unload ASR from VRAM/RAM')}</button>
							</div>
							<div class="feedback">
								{#if p.cudaProgress}<div class="progress-row" role="status"><span>{p.cudaProgress.stage}</span>{#if p.cudaProgress.total > 0}<progress aria-label={T('Прогресс CUDA', 'CUDA progress')} max={p.cudaProgress.total} value={p.cudaProgress.downloaded}></progress><span class="mono">{percent(p.cudaProgress.downloaded, p.cudaProgress.total)}% · {Math.round(p.cudaProgress.downloaded / 1_000_000)} / {Math.round(p.cudaProgress.total / 1_000_000)} MB</span>{:else if p.cudaInstalling}<progress aria-label={T('Этап CUDA', 'CUDA stage')}></progress>{/if}</div>{/if}
								{#if p.cudaError}<div class="alert" role="alert"><ErrorNotice error={p.cudaError} {locale} message={T('CUDA не прошла проверку. Доступен CPU.', 'CUDA verification failed. CPU is available.')}/></div>{:else if gpuStatus?.cuda_error && !gpuStatus.cuda_available_now}<div class="alert" role="alert"><ErrorNotice error={gpuStatus.cuda_error} {locale} message={T('CUDA недоступна. Доступен CPU.', 'CUDA is unavailable. CPU is available.')}/></div>{/if}
								{#if p.sidecarProgress}<div class="progress-row" role="status"><span>{p.sidecarProgress}</span>{#if p.sidecarInstalling}<progress aria-label={T('Этап sidecar', 'Sidecar stage')}></progress>{/if}</div>{/if}
								{#if p.sidecarError}<div class="alert" role="alert"><ErrorNotice error={p.sidecarError} {locale} message={T('Сервис распознавания не готов. Повторите запуск.', 'Recognition service is not ready. Retry startup.')}/></div>{:else if p.sidecarStatus?.error}<div class="alert" role="alert"><ErrorNotice error={p.sidecarStatus.error} {locale} message={T('Сервис распознавания не готов. Повторите запуск.', 'Recognition service is not ready. Retry startup.')}/></div>{/if}
							</div>
						</div>
					</section>
				{:else}<section class="panel"><div class="panel-body"><p class="note">{T('В веб-режиме среда выполнения управляется сервером.', 'In web mode the runtime is managed by the server.')}</p></div></section>{/if}
			{/if}

			<!-- ================= EXTERNAL SERVICES ================= -->
			{#if tab === 'external'}
				<section class="panel" aria-label={T('Внешний STT', 'External STT')}>
					<header class="panel-head"><h3>{T('Внешний OpenAI-совместимый STT', 'External OpenAI-compatible STT')}</h3><span class="panel-meta">/v1/audio/transcriptions</span></header>
					<div class="panel-body">
						<p class="note">{T('Используется только для очереди файлов. Аудио отправляется на указанный сервер.', 'Used for queued files only. Audio is sent to the configured server.')}</p>
						<label class="check"><input type="checkbox" bind:checked={externalStt.enabled} /> <span>{T('Использовать внешний STT', 'Use external STT')}</span></label>
						<label class="field"><span class="field-label">Base URL</span><input id="set-stt-url" bind:value={externalStt.base_url} placeholder="http://127.0.0.1:8787/v1" /></label>
						<div class="field-grid">
							<label class="field"><span class="field-label">{T('Модель STT', 'STT model')}</span><input bind:value={externalStt.model} placeholder="gigaam-v3-e2e-rnnt" /></label>
							<label class="field"><span class="field-label">{T('Язык (необязательно)', 'Language (optional)')}</span><input bind:value={externalStt.language} placeholder="ru" /></label>
						</div>
						<label class="field"><span class="field-label">{T('API-ключ (хранится в системном keyring)', 'API key (stored in OS keyring)')}</span><input id="set-stt-key" type="password" autocomplete="off" bind:value={externalSttApiKey} placeholder={externalStt.has_api_key ? T('•••••••• (ключ сохранён)', '•••••••• (key saved)') : T('Оставьте пустым для локального сервера', 'Leave blank for local server')} /></label>
						<label class="check"><input type="checkbox" bind:checked={externalStt.remote_consent_given} /> <span>{T('Разрешить отправку аудио на удалённый хост', 'Consent to send audio to a remote host')}</span></label>
						<div class="action-bar"><button type="button" class="btn" disabled={p.externalSttBusy} onclick={p.checkExternalStt}>{T('Проверить /v1/models', 'Test /v1/models')}</button><button type="button" class="btn primary" onclick={p.saveExternalStt}>{T('Сохранить STT', 'Save STT')}</button></div>
						{#if p.externalSttModels.length}<p class="note mono-line">{T('Модели', 'Models')}: {p.externalSttModels.join(', ')}</p>{/if}
					</div>
				</section>
			{/if}

			<!-- ================= BEHAVIOR ================= -->
			{#if tab === 'behavior'}
				{#if !p.browserMode && p.shortcutSupported}
					<section class="panel" aria-label={T('Глобальный хоткей записи', 'Global recording shortcut')}>
						<header class="panel-head"><h3>{T('Глобальный хоткей записи', 'Global recording shortcut')}</h3><span class="panel-meta">{T('Работает в фоне', 'Works in background')}</span></header>
						<div class="panel-body">
							<div class="inline-row"><input bind:value={shortcutValue} placeholder="Ctrl+Shift+R" disabled={p.shortcutBusy} aria-label={T('Сочетание клавиш', 'Key combination')} /><button type="button" class="btn" disabled={p.shortcutBusy || !shortcutValue.trim() || shortcutValue === p.shortcutActive} onclick={() => p.setRecordShortcut(true)}>{p.shortcutEnabled ? T('Изменить', 'Change') : T('Включить хоткей', 'Enable shortcut')}</button>{#if p.shortcutEnabled}<button type="button" class="btn" disabled={p.shortcutBusy} onclick={() => p.setRecordShortcut(false)}>{T('Выключить хоткей', 'Disable shortcut')}</button>{/if}</div>
							{#if p.shortcutEnabled}<p class="readout-line" role="status"><span class="kbd">{p.shortcutActive}</span></p>{/if}
							<p class="note">{T('Сохраняется между перезапусками приложения. Работает даже когда окно свёрнуто или не в фокусе.', 'Persisted across restarts; works even when unfocused.')}</p>
							{#if p.shortcutError}<p class="alert" role="alert">{p.shortcutError}</p>{/if}
						</div>
					</section>
				{/if}
				<section class="panel" aria-label={T('Поведение распознавания', 'Recognition behavior')}>
					<header class="panel-head"><h3>{T('Поведение распознавания', 'Recognition behavior')}</h3></header>
					<div class="panel-body">
						<label class="check"><input type="checkbox" bind:checked={sentenceView} /> <span>{T('Объединять фрагменты фраз в связный текст', 'Join phrase fragments')}</span></label>
						{#if !p.browserMode}<label class="field"><span class="field-label">{T('Автокопирование после завершения', 'Auto-copy when finished')}</span><select bind:value={wsSettings.auto_copy}><option value="off">{T('Не копировать автоматически', 'Off')}</option><option value="transcript">{T('Копировать готовую расшифровку', 'Copy finished transcript')}</option><option value="summary">{T('Копировать готовое саммари', 'Copy finished summary')}</option></select></label>{/if}
						<label class="field"><span class="field-label">{T('Пунктуация при распознавании', 'Punctuation mode')}</span><select bind:value={wsSettings.punctuation}><option value="native">{T('Встроенная пунктуация модели', 'Native model punctuation')}</option><option value="local_rules">{T('Локальные правила капитализации и знаков', 'Local capitalization/punctuation rules')}</option><option value="off">{T('Выключена (сырой вывод)', 'Off (raw text)')}</option></select></label>
						<label class="check"><input type="checkbox" bind:checked={wsSettings.keep_audio} /> <span>{T('Сохранять аудиозапись после live-сеанса', 'Keep recorded audio after live session')}</span></label>
						<label class="check"><input type="checkbox" checked={!wsSettings.allow_external_network} onchange={(e) => wsSettings.allow_external_network = !e.currentTarget.checked} /> <span>{T('Строгий приватный режим (запретить любые внешние API и STT)', 'Strict private offline mode')}</span></label>
					</div>
				</section>
			{/if}

			<!-- ================= SUMMARIZATION ================= -->
			{#if tab === 'summary'}
				<section class="panel" aria-label={L(s.sectionSummary)}>
					<header class="panel-head"><h3>{L(s.sectionSummary)}</h3><span class="panel-meta">{T('Локально или через API', 'Local or API')}</span></header>
					<div class="panel-body">
						<div class="field"><span class="field-label">{T('Источник', 'Provider')}</span><Dropdown variant="select" label={T('Источник суммаризации', 'Summary source')} value={p.summarySource} items={[{value:'ollama',label:T('Ollama · локально', 'Ollama · local')},{value:'gguf',label:T('GGUF · локально', 'GGUF · local')},{value:'api',label:T('OpenAI-совместимый API', 'OpenAI-compatible API')}]} onchange={p.chooseSummarySource} /></div>
						{#if p.summarySource === 'ollama'}
							<div class="field"><span class="field-label">{T('Модель Ollama', 'Ollama model')}</span><div class="inline-row"><input type="search" bind:value={summaryModelSearch} placeholder={T('Поиск модели', 'Search models')} /><Dropdown variant="select" label={T('Модель Ollama', 'Ollama model')} value={ollamaModel} items={filteredOllama.map((m) => ({value:m,label:m}))} onchange={(v: string) => ollamaModel = v} /><button type="button" class="btn" onclick={p.refreshOllamaModels}>{T('Обновить', 'Refresh')}</button></div></div>
						{:else if p.summarySource === 'gguf'}
							<div class="field"><span class="field-label">{T('Файл модели', 'Model file')}</span><div class="inline-row"><input aria-label={T('Файл модели', 'Model file')} readonly value={p.ggufPath} placeholder=".gguf" /><button type="button" class="btn" onclick={p.pickGguf}>{T('Выбрать', 'Choose')}</button></div></div>
							<div class="field"><span class="field-label">{T('Локальный движок llama.cpp', 'Local llama.cpp engine')}</span><button type="button" class="btn" disabled={p.runtimeInstalling} onclick={p.installGgufRuntime}>{T('Установить runtime', 'Install runtime')}</button></div>
							<p class="note">{T('Runtime запускает выбранную GGUF-модель локально; не нужен для Ollama.', 'The runtime runs the chosen GGUF model locally; not needed for Ollama.')}</p>
							{#if p.managedGgufPath}<div class="action-bar"><span class="readout-line">{T('Qwen3-4B установлена', 'Qwen3-4B installed')}</span><button type="button" class="btn" onclick={p.chooseManagedGguf}>{T('Выбрать', 'Use')}</button></div>{:else}<button type="button" class="btn" disabled={p.runtimeInstalling} onclick={p.downloadGgufModel}>{T('Скачать Qwen3-4B · 2,5 ГБ', 'Download Qwen3-4B · 2.5 GB')}</button>{/if}
							{#if p.modelProgress}<div class="progress-row" role="status"><progress max={Math.max(1, p.modelProgress.total)} value={p.modelProgress.downloaded}></progress><span class="mono">{percent(p.modelProgress.downloaded, p.modelProgress.total)}%</span></div>{/if}
						{:else if p.summarySource === 'api'}
							<label class="field"><span class="field-label">{T('Адрес API', 'API URL')}</span><input id="set-sum-url" bind:value={summaryEndpoint} /></label>
							<label class="field"><span class="field-label">{T('Ключ API', 'API key')}</span><input id="set-sum-key" type="password" autocomplete="off" bind:value={summaryApiKey} placeholder={T('Сохранённый ключ используется, если поле пустое', 'Leave blank to use saved key')} /></label>
							<button type="button" class="btn" disabled={p.summaryApiChecking} onclick={p.checkSummaryApi}>{T('Проверить подключение и получить модели', 'Check connection and load models')}</button>
							<div class="field"><span class="field-label">{T('Модель', 'Model')}</span><div class="inline-row"><input type="search" bind:value={summaryModelSearch} placeholder={T('Поиск модели', 'Search models')} /><Dropdown variant="select" label={T('Модель API', 'API model')} value={summaryModel} items={[{value:'',label:T('Выберите модель', 'Choose a model')}, ...filteredApi.map((m) => ({value:m,label:m}))]} onchange={(v: string) => summaryModel = v} /></div></div>
							<p class="note">{T('Текст будет отправлен на указанный сервер. Ключ сохраняется в системном хранилище.', 'The transcript is sent to the selected server. The key is stored in the system credential store.')}</p>
						{/if}
						<div class="field-grid three">
							<label class="field"><span class="field-label">{T('Температура', 'Temperature')}</span><input type="number" step="0.1" min="0" max="2" bind:value={summaryTemp} /></label>
							<label class="field"><span class="field-label">{T('Максимум токенов', 'Max tokens')}</span><input type="number" step="100" min="128" max="16384" bind:value={summaryMaxTokens} /></label>
							<label class="field"><span class="field-label">{T('Таймаут (с)', 'Timeout (s)')}</span><input type="number" step="10" min="15" max="900" bind:value={summaryTimeoutSecs} /></label>
						</div>
						<label class="check"><input type="checkbox" bind:checked={wsSettings.auto_summarize} /> <span>{T('Автоматически создавать саммари после окончания распознавания', 'Auto-summarize after completion')}</span></label>
					</div>
				</section>
			{/if}

			<!-- ================= DATA & ABOUT ================= -->
			{#if tab === 'about'}
				<section class="panel" aria-label={L(s.sectionData)}>
					<header class="panel-head"><h3>VØXSTEN</h3><span class="panel-meta">by NZDS/SOFTWARE</span></header>
					<div class="panel-body about">
						<p>{T('Издатель', 'Publisher')}: NZDS/SOFTWARE</p>
						<p>{T('Локальное распознавание речи, транскрибация и анализ аудио.', 'Local-first speech recognition, transcription and audio intelligence.')}</p>
						<p class="note">Independent fork of GigaAM Desktop, originally developed by kwexz. MIT License. Upstream attribution is retained.</p>
						<p class="note">Sound into substance.</p>
						<dl class="spec-row">
							<div><dt>{T('Версия', 'Version')}</dt><dd>{p.appVersion}</dd></div>
							<div><dt>Build</dt><dd>{p.buildId}</dd></div>
						</dl>
						<button type="button" class="btn" onclick={p.openGithub}>github.com/kwexz/GigaAM-Desktop</button>
					</div>
				</section>
				{#if !p.browserMode}
					<section class="panel" aria-label={T('Данные: импорт из GigaAM Desktop', 'Data: import from GigaAM Desktop')}>
						<header class="panel-head"><h3>{T('Импорт данных', 'Data import')}</h3><span class="panel-meta">GigaAM Desktop</span></header>
						<div class="panel-body">
							<p class="note">{T('Закройте GigaAM Desktop. Эта операция копирует историю и сохранённый звук в пустую библиотеку VØXSTEN, не меняя оригинал. Настройки, ключи и очередь облачных копий не переносятся.', 'Close GigaAM Desktop first. This copies history and saved audio to an empty VØXSTEN library without changing the original. Settings, credentials and the cloud backup queue are not imported.')}</p>
							<button type="button" class="btn" disabled={p.legacyBusy} onclick={p.inspectLegacy}>{T('Найти прежнюю библиотеку', 'Find previous library')}</button>
							{#if p.legacyLibrary?.available}
								<p class="note mono-line">{p.legacyLibrary.legacy_root} · {p.legacyLibrary.recordings ?? '—'}</p>
								{#if p.legacyLibrary.already_imported}<p class="note">{T('В VØXSTEN уже есть данные; объединение не выполняется.', 'VØXSTEN already has data; libraries are not merged.')}</p>{:else}<button type="button" class="btn" disabled={p.legacyBusy || p.recording} onclick={p.copyLegacy}>{T('Скопировать библиотеку', 'Copy library')}</button>{/if}
							{:else if p.legacyLibrary}<p class="note">{T('Прежняя библиотека не найдена.', 'No previous library found.')}</p>{/if}
							{#if p.legacyNotice}<p class="note" role="status">{p.legacyNotice}</p>{/if}
						</div>
					</section>
				{/if}
			{/if}
		</div>

		<footer class="settings-footer">
			{#if children}{@render children()}{/if}
			<div class="footer-actions"><button type="button" class="btn" onclick={oncancel}>{L(s.cancel)}</button><button type="button" class="btn primary" onclick={onsave}>{L(s.save)}</button></div>
		</footer>
	</div>
</section>

<style>
	/* Industrial Editorial: graphite chassis, instrument display, burgundy only
	   for selection/action/error. One scroll owner: .settings-scroll. */
	.settings-workspace {
		--sw-bg: var(--bg, #141414);
		--sw-surface: var(--surface, #202020);
		--sw-inset: var(--surface-2, #191919);
		--sw-raised: var(--surface-3, #2a2a2a);
		--sw-border: var(--border, #3b3b3b);
		--sw-text: var(--text, #ededed);
		--sw-muted: var(--muted, #b0b0b0);
		--sw-faint: var(--muted-2, #969696);
		--sw-accent: var(--accent, #8f2445);
		--sw-accent-hover: var(--accent-hover, #a83054);
		--sw-accent-bright: var(--accent-bright, #e9afbf);
		--sw-accent-soft: var(--accent-soft, rgb(143 36 69 / 15%));
		--sw-accent-border: var(--accent-border, #82364b);
		--sw-display-bg: var(--display-bg, #101010);
		--sw-display-text: var(--display-text, #ededed);
		--sw-display-muted: var(--display-muted, #a8a8a8);
		--sw-display-border: var(--display-border, #3b3b3b);
		position: absolute;
		inset: 0;
		left: var(--settings-rail-offset, 0px);
		z-index: 60;
		display: grid;
		grid-template-columns: clamp(196px, calc(var(--ui-font-base) * 14.5), 320px) minmax(0, 1fr);
		background: var(--sw-bg);
		color: var(--sw-text);
		font-family: var(--sans, 'Segoe UI', Arial, sans-serif);
		overflow: hidden;
	}
	.settings-workspace.standalone { grid-template-columns: minmax(0, 1fr); }

	.settings-workspace :global(.vx-icon) { width: var(--ui-icon); height: var(--ui-icon); }

	/* ---------- rail ---------- */
	.settings-rail {
		display: flex;
		flex-direction: column;
		min-width: 0;
		background: var(--sw-inset);
		border-right: 1px solid var(--sw-border);
	}
	.rail-brand { display: flex; align-items: center; gap: var(--ui-space-2); padding: var(--ui-space-3) var(--ui-space-4); border-bottom: 1px solid var(--sw-border); min-height: calc(var(--ui-control) + var(--ui-space-4)); }
	.rail-mark { display: grid; place-items: center; width: calc(var(--ui-icon) * 1.55); height: calc(var(--ui-icon) * 1.55); flex: none; border-radius: 3px; background: var(--sw-accent); color: #fff; }
	.rail-brand-copy { display: flex; flex-direction: column; line-height: 1.15; min-width: 0; }
	.rail-brand-copy strong { font-size: var(--ui-font-sm); font-weight: 650; letter-spacing: 0.06em; text-transform: uppercase; }
	.rail-brand-copy small { color: var(--sw-faint); font: 500 var(--ui-font-xs) var(--mono, Consolas, monospace); letter-spacing: 0.18em; }
	.rail-nav { display: flex; flex-direction: column; gap: 2px; padding: var(--ui-space-2); overflow-y: auto; flex: 1; }
	.rail-item {
		display: flex; align-items: center; gap: var(--ui-space-2); width: 100%; min-height: var(--ui-control);
		padding: 0 var(--ui-space-2); border: 1px solid transparent; border-left: 2px solid transparent;
		border-radius: 3px; background: transparent; color: var(--sw-muted);
		font: 600 var(--ui-font-sm)/1.25 var(--sans, 'Segoe UI', Arial, sans-serif); text-align: left; cursor: pointer;
	}
	.rail-item:hover { background: var(--sw-raised); color: var(--sw-text); }
	.rail-item.active { background: var(--sw-raised); border-left-color: var(--sw-accent); color: var(--sw-text); }
	.rail-item:focus-visible { outline: 2px solid var(--focus, var(--sw-accent-bright)); outline-offset: -2px; }
	.rail-item :global(.vx-icon) { flex: none; }
	.rail-label { min-width: 0; overflow-wrap: anywhere; }
	.rail-foot { padding: var(--ui-space-2) var(--ui-space-4); border-top: 1px solid var(--sw-border); }
	.rail-version { color: var(--sw-faint); font: 500 var(--ui-font-xs) var(--mono, Consolas, monospace); }

	/* ---------- content frame ---------- */
	.settings-content { display: grid; grid-template-rows: auto minmax(0, 1fr) auto; min-width: 0; min-height: 0; overflow: hidden; }
	.settings-topbar {
		display: flex; align-items: flex-start; justify-content: space-between; gap: var(--ui-space-3) var(--ui-space-4); flex-wrap: wrap;
		padding: var(--ui-space-4) var(--ui-space-6) var(--ui-space-3); border-bottom: 1px solid var(--sw-border); background: var(--sw-surface);
	}
	.settings-heading { min-width: 0; }
	.eyebrow { display: block; margin-bottom: var(--ui-space-1); color: var(--sw-faint); font: 600 var(--ui-font-xs)/1.3 var(--mono, Consolas, monospace); letter-spacing: 0.12em; text-transform: uppercase; overflow-wrap: anywhere; }
	.settings-heading h2 { margin: 0; font: 650 calc(var(--ui-font-base) * 1.35)/1.2 var(--sans, 'Segoe UI', Arial, sans-serif); letter-spacing: -0.01em; }
	.settings-heading .sub { margin: var(--ui-space-1) 0 0; color: var(--sw-muted); font-size: var(--ui-font-sm); line-height: 1.4; max-width: 68ch; }
	.settings-top-actions { display: flex; align-items: center; gap: var(--ui-space-2); flex: none; }
	.save-state { display: inline-flex; align-items: center; gap: var(--ui-space-1); padding: var(--ui-space-1) var(--ui-space-2); border: 1px solid var(--sw-border); border-radius: 3px; color: var(--sw-muted); font-size: var(--ui-font-xs); max-width: 100%; }
	.save-dot { width: 6px; height: 6px; border-radius: 50%; background: var(--sw-text); flex: none; }
	.save-state.dirty { color: var(--sw-accent-bright); border-color: var(--sw-accent-border); background: var(--sw-accent-soft); }
	.save-state.dirty .save-dot { background: var(--sw-accent-bright); }
	.icon-btn { display: grid; place-items: center; width: var(--ui-control-sm); height: var(--ui-control-sm); border: 1px solid var(--sw-border); border-radius: 3px; background: var(--sw-raised); color: var(--sw-muted); cursor: pointer; }
	.icon-btn:hover { color: var(--sw-text); background: var(--sw-surface); }

	.settings-scroll { overflow-y: auto; overflow-x: hidden; padding: var(--ui-space-4) var(--ui-space-6) var(--ui-space-6); display: grid; gap: var(--ui-space-3); align-content: start; }
	.settings-workspace.standalone .settings-topbar { padding-left: clamp(20px, 4vw, 44px); padding-right: clamp(20px, 4vw, 44px); }
	.settings-workspace.standalone .settings-scroll { padding: var(--ui-space-4) clamp(20px, 4vw, 44px) var(--ui-space-6); }
	.settings-workspace.standalone .settings-footer { padding-left: clamp(20px, 4vw, 44px); padding-right: clamp(20px, 4vw, 44px); }

	/* ---------- panels ---------- */
	.panel { border: 1px solid var(--sw-border); border-radius: 5px; background: var(--sw-surface); min-width: 0; }
	.panel-head {
		display: flex; align-items: baseline; justify-content: space-between; gap: var(--ui-space-2) var(--ui-space-3); flex-wrap: wrap;
		padding: var(--ui-space-2) var(--ui-space-3); border-bottom: 1px solid var(--sw-border);
	}
	.panel-head h3 { margin: 0; font: 650 var(--ui-font-sm)/1.3 var(--sans, 'Segoe UI', Arial, sans-serif); letter-spacing: 0.005em; }
	.panel-meta { color: var(--sw-faint); font: 500 var(--ui-font-xs)/1.3 var(--mono, Consolas, monospace); text-transform: uppercase; letter-spacing: 0.04em; overflow-wrap: anywhere; }
	.panel-body { padding: var(--ui-space-3); display: grid; gap: var(--ui-space-3); min-width: 0; }

	.note { margin: 0; color: var(--sw-muted); font-size: var(--ui-font-sm); line-height: 1.5; overflow-wrap: anywhere; }
	.mono-line { font-family: var(--mono, Consolas, monospace); font-size: var(--ui-font-xs); }
	.alert { margin: 0; padding: var(--ui-space-2) var(--ui-space-3); border: 1px solid var(--sw-accent-border); border-left: 2px solid var(--sw-accent); border-radius: 3px; background: var(--sw-accent-soft); color: var(--sw-text); font-size: var(--ui-font-sm); }
	.alert :global(.error-notice) { color: var(--sw-text); }

	/* ---------- keys (theme/language) ---------- */
	.key-group { display: grid; gap: var(--ui-space-2); }
	.key-group.three { grid-template-columns: repeat(3, minmax(0, 1fr)); }
	.key-group.two { grid-template-columns: repeat(2, minmax(0, 1fr)); }
	.key {
		display: flex; align-items: center; gap: var(--ui-space-2); min-height: var(--ui-control); padding: 0 var(--ui-space-3);
		border: 1px solid var(--sw-border); border-radius: 3px; background: var(--sw-inset);
		color: var(--sw-text); font: 600 var(--ui-font-sm) var(--sans, 'Segoe UI', Arial, sans-serif); cursor: pointer; text-align: left;
	}
	.key:hover { background: var(--sw-raised); }
	.key.active { border-color: var(--sw-accent); background: var(--sw-accent-soft); color: var(--sw-accent-bright); box-shadow: inset 0 0 0 1px var(--sw-accent-border); }
	.key-icon { display: grid; place-items: center; flex: none; }

	/* ---------- model modules ---------- */
	.current {
		display: flex; align-items: baseline; gap: var(--ui-space-2) var(--ui-space-3); flex-wrap: wrap;
		padding: var(--ui-space-2) var(--ui-space-3); border: 1px solid var(--sw-border); border-left: 2px solid var(--sw-accent);
		border-radius: 3px; background: var(--sw-inset);
	}
	.current-label { color: var(--sw-faint); font: 600 var(--ui-font-xs) var(--mono, Consolas, monospace); letter-spacing: 0.1em; text-transform: uppercase; }
	.current-value { font-size: var(--ui-font-sm); font-weight: 650; min-width: 0; overflow-wrap: anywhere; }
	.current-meta { margin-left: auto; color: var(--sw-faint); font: 500 var(--ui-font-xs) var(--mono, Consolas, monospace); }
	.module-list { display: grid; gap: var(--ui-space-2); }
	.module { display: grid; gap: var(--ui-space-1); padding: var(--ui-space-3); border: 1px solid var(--sw-border); border-radius: 3px; background: var(--sw-inset); min-width: 0; }
	.module.chosen { border-color: var(--sw-accent-border); box-shadow: inset 2px 0 0 var(--sw-accent); }
	.module-top { display: flex; align-items: center; justify-content: space-between; gap: var(--ui-space-2); flex-wrap: wrap; }
	.module-tags { display: inline-flex; gap: var(--ui-space-1); flex-wrap: wrap; }
	.tag { padding: 1px 5px; border: 1px solid var(--sw-border); border-radius: 2px; color: var(--sw-faint); font: 600 var(--ui-font-xs)/1.6 var(--mono, Consolas, monospace); letter-spacing: 0.08em; text-transform: uppercase; }
	.state { padding: 1px 6px; border: 1px solid var(--sw-border); border-radius: 2px; color: var(--sw-muted); font: 600 var(--ui-font-xs)/1.7 var(--mono, Consolas, monospace); letter-spacing: 0.06em; text-transform: uppercase; white-space: nowrap; }
	.state.on { border-color: var(--sw-accent-border); background: var(--sw-accent-soft); color: var(--sw-accent-bright); }
	.state.busy { border-color: var(--sw-accent-border); color: var(--sw-accent-bright); }
	.state.off { border-style: dashed; color: var(--sw-faint); }
	.module h4 { margin: 0; font: 650 calc(var(--ui-font-base) * 0.85)/1.3 var(--sans, 'Segoe UI', Arial, sans-serif); overflow-wrap: anywhere; }
	.module-purpose { margin: 0; color: var(--sw-muted); font-size: var(--ui-font-sm); line-height: 1.5; max-width: 72ch; }
	.spec-row { display: grid; grid-template-columns: repeat(auto-fit, minmax(calc(var(--ui-font-base) * 5.75), 1fr)); gap: var(--ui-space-1) var(--ui-space-3); margin: 0; }
	.spec-row > div { min-width: 0; }
	.spec-row dt { color: var(--sw-faint); font: 600 var(--ui-font-xs)/1.4 var(--mono, Consolas, monospace); letter-spacing: 0.08em; text-transform: uppercase; }
	.spec-row dd { margin: 1px 0 0; color: var(--sw-text); font: 500 var(--ui-font-sm)/1.4 var(--mono, Consolas, monospace); font-variant-numeric: tabular-nums; overflow-wrap: anywhere; }
	.module-foot { display: flex; align-items: center; justify-content: space-between; gap: var(--ui-space-2) var(--ui-space-3); flex-wrap: wrap; padding-top: 2px; }
	.tech { color: var(--sw-faint); font: 500 var(--ui-font-xs) var(--mono, Consolas, monospace); overflow-wrap: anywhere; min-width: 0; }
	.quiet { color: var(--sw-faint); font-size: var(--ui-font-xs); }

	/* ---------- runtime instrument display ---------- */
	.display {
		border: 1px solid var(--sw-display-border); border-radius: 3px; background: var(--sw-display-bg);
		color: var(--sw-display-text); padding: var(--ui-space-2) var(--ui-space-3); display: grid; gap: var(--ui-space-2);
	}
	.display-head { display: flex; align-items: center; justify-content: space-between; gap: var(--ui-space-2); flex-wrap: wrap; }
	.display-label { color: var(--sw-display-muted); font: 600 var(--ui-font-xs) var(--mono, Consolas, monospace); letter-spacing: 0.18em; }
	.display-flag { color: var(--sw-display-muted); font: 600 var(--ui-font-xs) var(--mono, Consolas, monospace); letter-spacing: 0.1em; }
	.readouts { display: grid; grid-template-columns: repeat(auto-fit, minmax(calc(var(--ui-font-base) * 6.75), 1fr)); gap: var(--ui-space-2) var(--ui-space-4); }
	.readout { display: grid; gap: 1px; min-width: 0; }
	.readout.wide { grid-column: 1 / -1; }
	.readout span { color: var(--sw-display-muted); font: 600 var(--ui-font-xs) var(--mono, Consolas, monospace); letter-spacing: 0.1em; }
	.readout strong { font: 600 calc(var(--ui-font-base) * 0.875)/1.25 var(--mono, Consolas, monospace); font-variant-numeric: tabular-nums; color: var(--sw-display-text); overflow-wrap: anywhere; }
	.readout.wide strong { font-size: var(--ui-font-base); }
	.vram-bar { position: relative; height: calc(var(--ui-space-2) * 1); min-height: 6px; border: 1px solid var(--sw-display-border); border-radius: 1px; background: #1c1c1c; overflow: hidden; }
	.vram-bar span { display: block; height: 100%; background: var(--sw-display-text); }
	.vram-bar.hot span { background: var(--sw-accent-hover); }
	.vram-bar::after { content: ''; position: absolute; inset: 0; background-image: repeating-linear-gradient(90deg, transparent 0 5px, var(--sw-display-bg) 5px 7px); pointer-events: none; }
	.vram-legend { display: flex; justify-content: space-between; gap: var(--ui-space-2); color: var(--sw-display-muted); font: 500 var(--ui-font-xs) var(--mono, Consolas, monospace); }

	.status-list { display: grid; gap: var(--ui-space-1); }
	.status-row { display: grid; grid-template-columns: calc(var(--ui-space-2) * 1) minmax(0, 1fr); gap: var(--ui-space-2); padding: var(--ui-space-2) var(--ui-space-3); border: 1px solid var(--sw-border); border-radius: 3px; background: var(--sw-inset); }
	.status-row .dot { width: calc(var(--ui-space-2) * 1); height: calc(var(--ui-space-2) * 1); margin-top: var(--ui-space-1); border-radius: 1px; background: var(--sw-faint); }
	.status-row.verified .dot { background: var(--sw-text); }
	.status-row.attention { border-color: var(--sw-accent-border); }
	.status-row.attention .dot { background: var(--sw-accent); }
	.status-row.unavailable .dot, .status-row.idle .dot { background: var(--sw-faint); opacity: 0.6; }
	.status-copy { display: grid; gap: 1px; min-width: 0; }
	.status-copy strong { font-size: var(--ui-font-sm); font-weight: 650; }
	.status-label { color: var(--sw-muted); font-size: var(--ui-font-xs); }
	.status-detail { color: var(--sw-faint); font-size: var(--ui-font-xs); line-height: 1.45; overflow-wrap: anywhere; }

	/* ---------- fields and controls ---------- */
	.field { display: grid; gap: var(--ui-space-1); min-width: 0; }
	.field-label { color: var(--sw-muted); font-size: var(--ui-font-xs); font-weight: 600; }
	.field-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: var(--ui-space-3); }
	.field-grid.three { grid-template-columns: repeat(3, minmax(0, 1fr)); }
	input, select {
		width: 100%; min-width: 0; height: calc(var(--ui-control) - 2px); padding: 0 var(--ui-space-2);
		border: 1px solid var(--sw-border); border-radius: 3px; background: var(--sw-inset); color: var(--sw-text);
		font: 500 var(--ui-font-sm) var(--sans, 'Segoe UI', Arial, sans-serif);
	}
	input::placeholder { color: var(--sw-faint); opacity: 1; }
	select {
		appearance: none; -webkit-appearance: none; padding-right: calc(var(--ui-space-4) + var(--ui-space-2));
		background-image: url("data:image/svg+xml;charset=utf-8,%3Csvg xmlns='http://www.w3.org/2000/svg' width='10' height='6' viewBox='0 0 10 6'%3E%3Cpath d='M1 1l4 4 4-4' fill='none' stroke='%23969696' stroke-width='1.4'/%3E%3C/svg%3E");
		background-repeat: no-repeat; background-position: right var(--ui-space-2) center; background-size: 10px 6px;
	}
	input:focus-visible, select:focus-visible { outline: 2px solid var(--focus, var(--sw-accent-bright)); outline-offset: -1px; }
	input:disabled { opacity: 0.55; }
	input[type='search'] { appearance: none; }
	input[type='number'] { font-family: var(--mono, Consolas, monospace); font-variant-numeric: tabular-nums; }
	input[type='checkbox'] {
		appearance: none; -webkit-appearance: none; width: var(--ui-icon); height: var(--ui-icon); flex: none; margin: 1px 0 0;
		padding: 0; border: 1px solid var(--sw-border); border-radius: 2px; background: var(--sw-inset);
		display: grid; place-content: center; cursor: pointer;
	}
	input[type='checkbox']:checked { background: var(--sw-accent); border-color: var(--sw-accent); }
	input[type='checkbox']:checked::after { content: ''; width: 7px; height: 4px; border-left: 1.6px solid #fff; border-bottom: 1.6px solid #fff; transform: rotate(-45deg) translateY(-1px); }
	input[type='checkbox']:focus-visible { outline: 2px solid var(--focus, var(--sw-accent-bright)); outline-offset: 1px; }
	.check { display: flex; align-items: flex-start; gap: var(--ui-space-2); font-size: var(--ui-font-sm); line-height: 1.45; cursor: pointer; min-width: 0; }
	.check span { min-width: 0; }
	.inline-row { display: flex; align-items: center; gap: var(--ui-space-2); flex-wrap: wrap; }
	.inline-row input { flex: 1 1 150px; }
	.inline-row > :global(details) { flex: 1 1 200px; min-width: 0; }
	.readout-line { margin: 0; color: var(--sw-text); font: 500 var(--ui-font-sm) var(--mono, Consolas, monospace); }
	.kbd { display: inline-block; padding: 2px 7px; border: 1px solid var(--sw-border); border-radius: 2px; background: var(--sw-inset); font: 600 var(--ui-font-xs) var(--mono, Consolas, monospace); }

	.btn {
		display: inline-flex; align-items: center; justify-content: center; min-height: calc(var(--ui-control) - 2px); padding: 0 var(--ui-space-3);
		border: 1px solid var(--sw-border); border-radius: 3px; background: var(--sw-raised); color: var(--sw-text);
		font: 600 var(--ui-font-sm) var(--sans, 'Segoe UI', Arial, sans-serif); cursor: pointer; white-space: nowrap;
	}
	.btn:hover:not(:disabled) { background: var(--sw-surface); border-color: var(--sw-muted); }
	.btn:disabled { opacity: 0.45; cursor: not-allowed; }
	.btn.primary { background: var(--sw-accent); border-color: var(--sw-accent); color: #fff; }
	.btn.primary:hover:not(:disabled) { background: var(--sw-accent-hover); border-color: var(--sw-accent-hover); }
	.btn:focus-visible, .icon-btn:focus-visible, .key:focus-visible { outline: 2px solid var(--focus, var(--sw-accent-bright)); outline-offset: 1px; }
	.action-bar { display: flex; gap: var(--ui-space-2); align-items: center; flex-wrap: wrap; }

	.progress-row { display: flex; align-items: center; gap: var(--ui-space-1) var(--ui-space-2); flex-wrap: wrap; padding: var(--ui-space-2) var(--ui-space-3); border: 1px solid var(--sw-border); border-radius: 3px; background: var(--sw-inset); font-size: var(--ui-font-xs); color: var(--sw-muted); }
	.progress-row progress { flex: 1 1 140px; min-width: 80px; height: 6px; accent-color: var(--sw-accent); }
	.progress-row .mono, .mono { font-family: var(--mono, Consolas, monospace); font-variant-numeric: tabular-nums; }
	.progress-row span { overflow-wrap: anywhere; }

	.feedback { display: grid; gap: var(--ui-space-2); }
	.about p { margin: 0; font-size: var(--ui-font-sm); line-height: 1.55; }
	.about .spec-row { margin: 2px 0; }

	.settings-footer { display: flex; align-items: center; justify-content: space-between; gap: var(--ui-space-3); flex-wrap: wrap; padding: var(--ui-space-2) var(--ui-space-6); border-top: 1px solid var(--sw-border); background: var(--sw-surface); }
	.footer-actions { display: flex; gap: var(--ui-space-2); margin-left: auto; flex-wrap: wrap; }

	@media (max-width: 1000px) {
		.settings-workspace { grid-template-columns: clamp(56px, calc(var(--ui-font-base) * 4.5), 96px) minmax(0, 1fr); }
		.rail-brand { justify-content: center; padding: var(--ui-space-3) var(--ui-space-2); }
		.rail-brand-copy, .rail-version, .rail-label { display: none; }
		.rail-item { justify-content: center; padding: 0; border-left-width: 2px; }
		.rail-foot { padding: var(--ui-space-2); }
		.settings-topbar, .settings-scroll, .settings-footer { padding-left: var(--ui-space-4); padding-right: var(--ui-space-4); }
		.field-grid, .field-grid.three { grid-template-columns: minmax(0, 1fr); }
	}
	@media (max-width: 640px) {
		.settings-workspace { grid-template-columns: minmax(0, 1fr); grid-template-rows: auto minmax(0, 1fr); }
		.settings-rail { flex-direction: row; align-items: center; gap: var(--ui-space-2); padding: var(--ui-space-1) var(--ui-space-2); border-right: 0; border-bottom: 1px solid var(--sw-border); }
		.rail-brand { padding: 0; border: 0; min-height: 0; }
		.rail-foot { display: none; }
		.rail-nav { flex-direction: row; flex-wrap: wrap; gap: 3px; padding: 0; overflow: visible; flex: 1; }
		.rail-item { width: var(--ui-control); min-height: var(--ui-control); border-left-width: 1px; border-radius: 3px; }
		.rail-item.active { border-color: var(--sw-accent-border); box-shadow: inset 0 0 0 1px var(--sw-accent-border); }
		.settings-topbar { padding: var(--ui-space-3) var(--ui-space-3); }
		.settings-heading h2 { font-size: calc(var(--ui-font-base) * 1.2); }
		.settings-scroll { padding: var(--ui-space-3) var(--ui-space-3) var(--ui-space-6); }
		.settings-footer { padding: var(--ui-space-2) var(--ui-space-3); }
		.key-group.three { grid-template-columns: minmax(0, 1fr); }
		.key-group.two { grid-template-columns: minmax(0, 1fr); }
		.panel-body { padding: var(--ui-space-3); }
		.readouts { grid-template-columns: repeat(auto-fit, minmax(calc(var(--ui-font-base) * 5.75), 1fr)); }
		.readout.wide strong { font-size: var(--ui-font-base); }
		.module-foot .btn, .action-bar .btn { flex: 1 1 auto; }
		.footer-actions { width: 100%; }
		.footer-actions .btn { flex: 1 1 0; }
	}
	@media (prefers-reduced-motion: reduce) {
		.settings-workspace *, .settings-workspace *::before, .settings-workspace *::after { transition: none !important; animation: none !important; }
	}
</style>
