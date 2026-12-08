<script lang="ts">
	import { invoke } from '@tauri-apps/api/core';
	import { listen } from '@tauri-apps/api/event';
	import { open } from '@tauri-apps/plugin-dialog';
	import Dropdown from '#lib/Dropdown.svelte';
	import ErrorNotice from './ErrorNotice.svelte';
	import {
		CHUNK_STRATEGIES,
		PROVIDER_PRESETS,
		THINKING_LEVELS,
		clampProfile,
		customPromptPresets,
		defaultSummarySettings,
		duplicateProfile,
		filterModels,
		mergePromptPresets,
		newProfile,
		presetLabel,
		type PromptPreset,
		type SummaryProfile,
		type SummarySettings
	} from '#lib/summary-profiles.ts';

	let { locale = 'ru', autoSummarize = $bindable(false), onSaved }: { locale: 'ru' | 'en'; autoSummarize?: boolean; onSaved?: () => void } = $props();

	const T = (ru: string, en: string) => (locale === 'ru' ? ru : en);

	let profiles = $state<SummaryProfile[]>([]);
	let activeId = $state('');
	let selectedId = $state('');
	let builtinPresets = $state<PromptPreset[]>([]);
	let userPresets = $state<PromptPreset[]>([]);
	let activePreset = $state('brief');
	let customPrompt = $state('');
	let keyInput = $state('');
	let models = $state<string[]>([]);
	let modelSearch = $state('');
	let modelsBusy = $state(false);
	let loading = $state(true);
	let saving = $state(false);
	let error = $state('');
	let notice = $state('');
	let managedGguf = $state<string | null>(null);
	let runtimeBusy = $state(false);
	let modelProgress = $state<{ downloaded: number; total: number } | null>(null);

	const selected = $derived(profiles.find((profile) => profile.id === selectedId) ?? profiles[0]);
	const presetItems = $derived(PROVIDER_PRESETS.map((preset) => ({ value: preset.id, label: presetLabel(preset, locale) })));
	const profileItems = $derived(profiles.map((profile) => ({ value: profile.id, label: profile.name })));
	const modelItems = $derived(filterModels(models, modelSearch, selected?.model ?? '').map((model) => ({ value: model, label: model })));
	const thinkingItems = $derived([
		{ value: 'default', label: T('По умолчанию', 'Default') },
		{ value: 'off', label: T('Выключено', 'Off') },
		{ value: 'low', label: T('Низкое', 'Low') },
		{ value: 'medium', label: T('Среднее', 'Medium') },
		{ value: 'high', label: T('Высокое', 'High') }
	]);
	const strategyItems = $derived([
		{ value: 'auto', label: T('Авто', 'Auto') },
		{ value: 'single', label: T('Одним запросом', 'Single request') },
		{ value: 'chunked', label: T('По фрагментам', 'Chunked') }
	]);

	function applyLoaded(settings: SummarySettings) {
		profiles = settings.profiles.map((profile) => ({ ...profile }));
		activeId = settings.active_profile_id || profiles[0]?.id || '';
		selectedId = profiles.find((profile) => profile.id === activeId)?.id ?? profiles[0]?.id ?? '';
		userPresets = customPromptPresets(settings.prompt_presets ?? []);
		activePreset = settings.active_prompt_preset || 'brief';
		customPrompt = settings.custom_prompt ?? '';
		autoSummarize = settings.auto_summarize === true;
	}

	async function load() {
		loading = true;
		error = '';
		try {
			const [settings, builtin] = await Promise.all([
				invoke<SummarySettings | null>('load_summary_settings'),
				invoke<PromptPreset[]>('summary_prompt_presets').catch(() => [] as PromptPreset[])
			]);
			builtinPresets = builtin.length ? builtin : (settings?.prompt_presets ?? []).filter((preset) => preset.builtin);
			applyLoaded(settings ?? defaultSummarySettings());
		} catch (cause) {
			error = String(cause);
			applyLoaded(defaultSummarySettings());
		} finally {
			loading = false;
		}
		void invoke<string | null>('installed_summary_model').then((path) => { managedGguf = path; }).catch(() => {});
	}

	$effect(() => {
		void load();
		const stop = listen<{ downloaded: number; total: number }>('summary-model-progress', (event) => { modelProgress = event.payload; });
		return () => { void stop.then((off) => off()).catch(() => {}); };
	});

	function selectProfile(id: string) {
		selectedId = id;
		models = [];
		modelSearch = '';
		keyInput = '';
	}

	function addProfile(presetId: string) {
		const profile = newProfile(presetId);
		profiles = [...profiles, profile];
		selectedId = profile.id;
		notice = T('Профиль добавлен. Сохраните изменения.', 'Profile added. Save to keep it.');
	}

	function cloneProfile() {
		if (!selected) return;
		const copy = duplicateProfile(selected, locale);
		profiles = [...profiles, copy];
		selectedId = copy.id;
		notice = T('Профиль продублирован. Ключ не копируется.', 'Profile duplicated. The key is not copied.');
	}

	function removeProfile() {
		if (!selected || profiles.length <= 1) return;
		const id = selected.id;
		profiles = profiles.filter((profile) => profile.id !== id);
		if (activeId === id) activeId = profiles[0]?.id ?? '';
		selectedId = profiles[0]?.id ?? '';
		notice = T('Профиль удалён. Сохраните изменения.', 'Profile removed. Save to keep it.');
	}

	function usePreset(presetId: string) {
		if (!selected) return;
		const preset = PROVIDER_PRESETS.find((entry) => entry.id === presetId);
		if (!preset) return;
		Object.assign(selected, {
			preset: preset.id,
			kind: preset.kind,
			endpoint: preset.endpoint || selected.endpoint,
			model: preset.model || selected.model,
			context_tokens: preset.context_tokens
		});
	}

	async function loadModels() {
		if (!selected || modelsBusy) return;
		modelsBusy = true;
		error = '';
		try {
			models = await invoke<string[]>('list_summary_profile_models', { profileId: selected.id });
		} catch (cause) {
			error = String(cause);
		} finally {
			modelsBusy = false;
		}
	}

	async function saveKey() {
		if (!selected || !keyInput.trim()) return;
		try {
			await invoke('set_summary_profile_key', { profileId: selected.id, key: keyInput.trim() });
			selected.has_key = true;
			keyInput = '';
			notice = T('Ключ сохранён в системном хранилище.', 'Key stored in the system credential store.');
		} catch (cause) {
			error = String(cause);
		}
	}

	async function save() {
		if (saving) return;
		saving = true;
		error = '';
		notice = '';
		try {
			const clean = profiles.map(clampProfile);
			const presets = mergePromptPresets(builtinPresets, userPresets).filter((preset) => !preset.builtin);
			const payload = {
				version: 2,
				active_profile_id: clean.some((profile) => profile.id === activeId) ? activeId : clean[0]?.id ?? '',
				profiles: clean,
				prompt_presets: presets,
				active_prompt_preset: activePreset,
				custom_prompt: customPrompt,
				auto_summarize: autoSummarize
			};
			const saved = await invoke<SummarySettings>('save_summary_settings', { settings: payload });
			applyLoaded(saved);
			notice = T('Настройки саммаризации сохранены.', 'Summarization settings saved.');
			onSaved?.();
		} catch (cause) {
			error = String(cause);
		} finally {
			saving = false;
		}
	}

	async function pickGguf() {
		if (!selected) return;
		const path = await open({ multiple: false, filters: [{ name: 'GGUF', extensions: ['gguf'] }] });
		if (typeof path === 'string') selected.model_path = path;
	}

	async function installRuntime() {
		if (!window.confirm(T('Скачать llama.cpp CPU runtime (~25 МБ) с GitHub?', 'Download the llama.cpp CPU runtime (~25 MB) from GitHub?'))) return;
		runtimeBusy = true;
		try { await invoke('install_summary_runtime'); notice = T('GGUF runtime установлен.', 'GGUF runtime installed.'); }
		catch (cause) { error = String(cause); }
		finally { runtimeBusy = false; }
	}

	async function downloadModel() {
		runtimeBusy = true;
		try {
			managedGguf = await invoke<string>('download_summary_model');
			notice = T('Веса GGUF скачаны и проверены.', 'GGUF weights downloaded and verified.');
		} catch (cause) { error = String(cause); }
		finally { runtimeBusy = false; modelProgress = null; }
	}
</script>

<section class="summary-profiles" aria-label={T('Профили саммаризации', 'Summarization profiles')}>
	{#if error}<p class="alert" role="alert"><ErrorNotice {error} {locale}/></p>{/if}
	{#if loading}
		<p class="hint" role="status">{T('Загрузка профилей…', 'Loading profiles…')}</p>
	{:else}
		<div class="profile-grid">
			<div class="profile-list">
				<div class="list-head">
					<span>{T('Профили', 'Profiles')}</span>
					<Dropdown variant="select" label={T('Добавить профиль', 'Add profile')} value="" items={presetItems} onchange={addProfile} />
				</div>
				<div class="items" role="radiogroup" aria-label={T('Профили саммаризации', 'Summarization profiles')}>
					{#each profiles as profile (profile.id)}
						<div class="profile-item" class:active={profile.id === activeId} class:selected={profile.id === selected?.id}>
							<button type="button" class="pick" role="radio" aria-checked={profile.id === activeId} onclick={() => { activeId = profile.id; selectProfile(profile.id); }}>
								<span class="dot" aria-hidden="true"></span>
								<span class="names"><b>{profile.name}</b><small>{presetLabel(PROVIDER_PRESETS.find((entry) => entry.id === profile.preset) ?? PROVIDER_PRESETS[5], locale)}{#if profile.kind === 'api'} · {profile.has_key ? T('ключ есть', 'key saved') : T('без ключа', 'no key')}{/if}</small></span>
							</button>
						</div>
					{/each}
				</div>
				<div class="list-actions">
					<button type="button" class="btn" onclick={cloneProfile} disabled={!selected}>{T('Дублировать', 'Duplicate')}</button>
					<button type="button" class="btn" onclick={removeProfile} disabled={profiles.length <= 1}>{T('Удалить', 'Delete')}</button>
				</div>
				<p class="hint">{T('Активный профиль используется для новых запусков.', 'The active profile is used for new runs.')}</p>
			</div>

			{#if selected}
				<div class="profile-editor">
					<div class="editor-head">
						<label class="field"><span class="field-label">{T('Название профиля', 'Profile name')}</span><input bind:value={selected.name} maxlength="120" /></label>
						<label class="field"><span class="field-label">{T('Способ обработки', 'Processing backend')}</span><Dropdown variant="select" label={T('Способ обработки', 'Processing backend')} value={selected.kind} items={[{value:'api',label:'API'},{value:'ollama',label:'Ollama'},{value:'gguf',label:T('Локальный GGUF', 'Local GGUF')}]} onchange={(value: string) => { if (selected) selected.kind = value as SummaryProfile['kind']; }} /></label>
						<label class="field"><span class="field-label">{T('Пресет подключения', 'Connection preset')}</span><Dropdown variant="select" label={T('Пресет подключения', 'Connection preset')} value={selected.preset} items={presetItems} onchange={usePreset} /></label>
					</div>

					{#if selected.kind === 'gguf'}
						<label class="field"><span class="field-label">{T('Файл модели', 'Model file')}</span><div class="inline-row"><input readonly value={selected.model_path} placeholder=".gguf" /><button type="button" class="btn" onclick={pickGguf}>{T('Выбрать', 'Choose')}</button></div></label>
						<div class="inline-row">
							<button type="button" class="btn" disabled={runtimeBusy} onclick={installRuntime}>{T('Установить runtime', 'Install runtime')}</button>
							{#if managedGguf}
								<button type="button" class="btn" onclick={() => { if (selected) selected.model_path = managedGguf ?? ''; }}>{T('Использовать Qwen3-4B', 'Use Qwen3-4B')}</button>
							{:else}
								<button type="button" class="btn" disabled={runtimeBusy} onclick={downloadModel}>{T('Скачать Qwen3-4B · 2,5 ГБ', 'Download Qwen3-4B · 2.5 GB')}</button>
							{/if}
						</div>
						{#if modelProgress}<div class="progress-row" role="status"><progress max={Math.max(1, modelProgress.total)} value={modelProgress.downloaded}></progress><span class="mono">{Math.round((modelProgress.downloaded / Math.max(1, modelProgress.total)) * 100)}%</span></div>{/if}
					{:else}
						{#if selected.kind === 'api'}
							<div class="editor-head">
								<label class="field"><span class="field-label">{T('Адрес API', 'API URL')}</span><input bind:value={selected.endpoint} placeholder="https://…/v1" /></label>
								<label class="field"><span class="field-label">{T('Ключ API', 'API key')}</span><div class="inline-row"><input type="password" autocomplete="off" bind:value={keyInput} placeholder={selected.has_key ? T('Ключ сохранён · пустое поле не меняет его', 'Key saved · blank keeps it') : T('Вставьте ключ', 'Paste the key')} /><button type="button" class="btn" disabled={!keyInput.trim()} onclick={saveKey}>{T('Сохранить ключ', 'Save key')}</button></div></label>
							</div>
						{:else}
							<label class="field"><span class="field-label">{T('Адрес Ollama', 'Ollama URL')}</span><input bind:value={selected.endpoint} placeholder="http://127.0.0.1:11434" /></label>
						{/if}
						<label class="field"><span class="field-label">{T('Модель', 'Model')}</span><div class="inline-row"><input type="search" bind:value={modelSearch} placeholder={T('Поиск модели', 'Search models')} /><Dropdown variant="select" label={T('Модель', 'Model')} value={selected.model} items={modelItems} onchange={(value: string) => { if (selected) selected.model = value; }} /><button type="button" class="btn" disabled={modelsBusy} onclick={loadModels}>{modelsBusy ? T('Загрузка…', 'Loading…') : T('Загрузить модели', 'Load models')}</button></div></label>
						<label class="field"><span class="field-label">{T('Или укажите модель вручную', 'Or enter a model id manually')}</span><input bind:value={selected.model} placeholder={T('Идентификатор модели', 'Model id')} /></label>
						{#if selected.kind === 'api'}<p class="hint">{T('Расшифровка будет отправлена на этот сервер. Ключ хранится в системном хранилище и не попадает в настройки.', 'The transcript is sent to this server. The key lives in the system credential store, never in settings.')}</p>{/if}
					{/if}

					<div class="field-grid">
						<label class="field"><span class="field-label">{T('Температура', 'Temperature')}</span><input type="number" step="0.1" min="0" max="2" bind:value={selected.temperature} /></label>
						<label class="field"><span class="field-label">{T('Лимит генерации, токенов', 'Generation limit, tokens')}</span><input type="number" step="256" min="128" max="65536" bind:value={selected.max_tokens} /></label>
						<label class="field"><span class="field-label">{T('Контекст, токенов', 'Context, tokens')}</span><input type="number" step="1024" min="2048" max="2000000" bind:value={selected.context_tokens} /></label>
						<label class="field"><span class="field-label">{T('Таймаут, с', 'Timeout, s')}</span><input type="number" step="10" min="15" max="1800" bind:value={selected.timeout_secs} /></label>
						<label class="field"><span class="field-label">{T('Рассуждение', 'Thinking')}</span><Dropdown variant="select" label={T('Рассуждение', 'Thinking')} value={selected.thinking} items={thinkingItems} onchange={(value: string) => { if (selected) selected.thinking = value as SummaryProfile['thinking']; }} /></label>
						<label class="field"><span class="field-label">{T('Стратегия фрагментов', 'Chunk strategy')}</span><Dropdown variant="select" label={T('Стратегия фрагментов', 'Chunk strategy')} value={selected.chunk_strategy} items={strategyItems} onchange={(value: string) => { if (selected) selected.chunk_strategy = value as SummaryProfile['chunk_strategy']; }} /></label>
					</div>

					<label class="check"><input type="checkbox" bind:checked={autoSummarize} /> <span>{T('Автоматически создавать саммари после распознавания', 'Auto-summarize after transcription')}</span></label>
				</div>
			{/if}
		</div>

		<footer class="panel-actions">
			{#if notice}<span class="hint" role="status">{notice}</span>{/if}
			<button type="button" class="btn primary" disabled={saving} onclick={save}>{saving ? T('Сохранение…', 'Saving…') : T('Сохранить профили', 'Save profiles')}</button>
		</footer>
	{/if}
</section>

<style>
	.summary-profiles { display: grid; gap: var(--ui-space-3, 12px); min-width: 0; }
	.profile-grid { display: grid; grid-template-columns: minmax(220px, 0.9fr) minmax(0, 2fr); gap: var(--ui-space-3, 12px); align-items: start; }
	.profile-list, .profile-editor { display: grid; gap: var(--ui-space-2, 8px); padding: var(--ui-space-3, 12px); border: 1px solid var(--sw-border, var(--border)); border-radius: 5px; background: var(--sw-surface, var(--surface)); min-width: 0; }
	.list-head { display: flex; align-items: center; justify-content: space-between; gap: var(--ui-space-2, 8px); flex-wrap: wrap; font-size: 12px; font-weight: 600; color: var(--sw-muted, var(--muted)); }
	.list-head > :global(details) { flex: 1 1 130px; min-width: 0; }
	.items { display: grid; gap: 4px; }
	.profile-item { border: 1px solid transparent; border-radius: 3px; }
	.profile-item.selected { border-color: var(--sw-border, var(--border)); background: var(--sw-inset, var(--surface-2)); }
	.pick { display: flex; align-items: center; gap: 8px; width: 100%; padding: 8px; border: 0; border-radius: 3px; background: transparent; color: inherit; text-align: left; cursor: pointer; }
	.pick:hover { background: var(--sw-raised, var(--surface-3)); }
	.pick .dot { width: 8px; height: 8px; border: 1px solid var(--sw-muted, var(--muted)); border-radius: 50%; flex: none; }
	.profile-item.active .pick .dot { border-color: var(--sw-accent, var(--accent)); background: var(--sw-accent, var(--accent)); box-shadow: inset 0 0 0 2px var(--sw-surface, var(--surface)); }
	.names { display: grid; min-width: 0; }
	.names b { font-size: 13px; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
	.names small { color: var(--sw-faint, var(--muted)); font-size: 11px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
	.list-actions { display: flex; gap: 6px; flex-wrap: wrap; }
	.editor-head { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: var(--ui-space-3, 12px); }
	.field { display: grid; gap: 4px; min-width: 0; }
	.field-label { color: var(--sw-muted, var(--muted)); font-size: 11px; font-weight: 600; }
	.inline-row { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
	.inline-row input { flex: 1 1 150px; min-width: 0; }
	.inline-row > :global(details) { flex: 1 1 170px; min-width: 0; }
	.field-grid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: var(--ui-space-3, 12px); }
	.check { display: flex; align-items: center; gap: 8px; font-size: 13px; }
	.hint { margin: 0; color: var(--sw-muted, var(--muted)); font-size: 12px; line-height: 1.45; overflow-wrap: anywhere; }
	.alert { margin: 0; padding: 8px 12px; border: 1px solid var(--sw-accent-border, var(--accent-border)); border-left: 2px solid var(--sw-accent, var(--accent)); border-radius: 3px; background: var(--sw-accent-soft, var(--accent-soft)); }
	.btn { min-height: 32px; padding: 6px 12px; border: 1px solid var(--sw-border, var(--border)); border-radius: 3px; background: var(--sw-raised, var(--surface-3)); color: var(--sw-text, var(--text)); font: 600 13px var(--sans, 'Segoe UI', Arial, sans-serif); cursor: pointer; }
	.btn:hover:not(:disabled) { border-color: var(--sw-muted, var(--muted)); }
	.btn:disabled { opacity: 0.45; cursor: not-allowed; }
	.btn.primary { background: var(--sw-accent, var(--accent)); border-color: var(--sw-accent, var(--accent)); color: #fff; }
	.btn:focus-visible, .pick:focus-visible { outline: 2px solid var(--sw-accent-bright, var(--accent-bright)); outline-offset: 1px; }
	.panel-actions { display: flex; align-items: center; justify-content: flex-end; gap: 12px; flex-wrap: wrap; }
	.progress-row { display: flex; align-items: center; gap: 8px; }
	.progress-row progress { flex: 1; }
	.mono { font-family: var(--mono, Consolas, monospace); font-size: 11px; }
	@media (max-width: 980px) { .profile-grid { grid-template-columns: minmax(0, 1fr); } .field-grid, .editor-head { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
	@media (max-width: 620px) { .field-grid, .editor-head { grid-template-columns: minmax(0, 1fr); } }
</style>
