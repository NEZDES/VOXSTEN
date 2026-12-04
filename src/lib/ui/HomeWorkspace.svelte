<script lang="ts">
	import Icon from './Icon.svelte';
	let { locale, source, recording, paused = false, disabled, appSupported, modelInstalled, external, recent, onsource, onrecord, onimport, onoptions, oncurrent, onselect, onhistory, onmodels }: {
		locale: 'ru' | 'en'; source: string; recording: boolean; paused?: boolean; disabled: boolean; appSupported: boolean; modelInstalled: boolean; external: boolean;
		recent: { id: string; source_filename: string; created_ms: number; duration_seconds?: number; status: string }[];
		onsource: (source: 'microphone' | 'system' | 'application' | 'file') => void; onrecord: () => void; onimport: () => void; onoptions: () => void; oncurrent?: () => void; onselect: (id: string) => void; onhistory: () => void; onmodels: () => void;
	} = $props();
	const tr = (ru: string, en: string) => locale === 'ru' ? ru : en;
	const sources = [{ id: 'microphone', icon: 'mic', ru: 'Микрофон', en: 'Microphone', hintRu: 'Ваш голос и комната', hintEn: 'Your voice and the room' }, { id: 'system', icon: 'speaker', ru: 'Системный звук', en: 'System audio', hintRu: 'Всё, что звучит на устройстве', hintEn: 'Everything playing on your device' }, { id: 'application', icon: 'window', ru: 'Приложение', en: 'Application', hintRu: 'Звук выбранного приложения', hintEn: 'Audio from one application' }] as const;
	function duration(value?: number) { const seconds = Math.round(value ?? 0); return `${Math.floor(seconds / 60).toString().padStart(2, '0')}:${(seconds % 60).toString().padStart(2, '0')}`; }
	const statusLabels: Record<string, [string, string]> = { completed: ['Готово', 'Completed'], failed: ['Ошибка', 'Failed'], cancelled: ['Отменено', 'Cancelled'], interrupted: ['Прервано', 'Interrupted'], queued: ['В очереди', 'Queued'], preparing: ['Подготовка', 'Preparing'], transcribing: ['Распознавание', 'Transcribing'] };
	function statusLabel(status: string) { const label = statusLabels[status]; return label ? (locale === 'ru' ? label[0] : label[1]) : tr('В обработке', 'In progress'); }
	const activeSource = $derived(sources.find((item) => item.id === source));
	const sourceName = $derived(activeSource ? (locale === 'ru' ? activeSource.ru : activeSource.en) : source === 'file' ? tr('Файл', 'File') : tr('Не выбран', 'Not selected'));
	const stateName = $derived(recording ? (paused ? tr('Пауза', 'Paused') : tr('Запись', 'Recording')) : tr('Готов', 'Ready'));
	const modeName = $derived(external ? tr('Сервер', 'Server') : tr('Локально', 'Local'));
</script>

<div class="home-workspace">
	<div class="capture-column">
		<header class="home-heading">
			<div class="section-signal"><span class="signal-rule"></span>{tr('Запись · 01', 'Recorder · 01')}</div>
			<h1>{tr('Запись и импорт', 'Record & import')}</h1>
			<p>{tr('Выберите источник, начните запись или откройте файл.', 'Choose a source, start recording, or open a file.')}</p>
		</header>
		<section class="capture-stage" aria-label={tr('Запись и импорт', 'Record and import')}>
			<div class="console" data-state={recording ? (paused ? 'paused' : 'live') : 'idle'}>
				<div class="console-bar">
					<span class="console-title">{tr('Захват', 'Capture')}</span>
					<span class="console-lamp" class:live={recording} class:paused></span>
				</div>
				<div class="console-grid">
					<div class="readout"><span>{tr('Состояние', 'State')}</span><p class="capture-status" class:paused role="status" aria-live={recording ? 'polite' : 'off'}><i></i>{stateName}</p></div>
					<div class="readout"><span>{tr('Источник', 'Source')}</span><strong title={sourceName}>{sourceName}</strong></div>
					<div class="readout"><span>{tr('Режим', 'Mode')}</span><strong>{modeName}</strong></div>
				</div>
			</div>
			<div class="stage-body">
				<div class="stage-section-head"><h2>{tr('Источник сигнала', 'Signal source')}</h2></div>
				<div class="source-grid">{#each sources as item, index}<button class="source-option" aria-label={item[locale]} class:selected={source === item.id} aria-pressed={source === item.id} disabled={recording || (item.id === 'application' && !appSupported)} onclick={() => onsource(item.id)}><span class="source-head"><span class="source-key" aria-hidden="true">{String(index + 1).padStart(2, '0')}</span><span class="source-icon"><Icon name={item.icon} size={18}/><span class="source-check"><Icon name="check" size={13}/></span></span></span><strong>{item[locale]}</strong><small>{item.id === 'application' && !appSupported ? tr('Недоступно в этой сборке', 'Unavailable in this build') : locale === 'ru' ? item.hintRu : item.hintEn}</small></button>{/each}</div>
				<div class="capture-actions">
					{#if recording}
						<button class="ui-btn ui-btn--primary primary" onclick={() => oncurrent?.()}><Icon name="file" size={17}/>{tr('К расшифровке', 'Open transcript')}</button>
					{:else}
						<button class="ui-btn ui-btn--primary primary" disabled={disabled || source === 'file'} onclick={onrecord}><Icon name="mic" size={17}/>{tr('Начать запись', 'Start recording')}</button>
					{/if}
					<button class="ui-btn ui-btn--outline secondary" onclick={onimport}><Icon name="upload" size={17}/>{tr('Открыть файл', 'Import audio')}</button>
				</div>
				<button class="capture-options" data-capture-options-trigger aria-haspopup="dialog" onclick={onoptions}><Icon name="settings" size={15}/>{tr('Параметры записи', 'Recording options')}<Icon name="chevron-right" size={13}/></button>
			</div>
		</section>
		<p class="privacy-line"><Icon name={external ? 'globe' : 'check'} size={14}/>{external ? tr('Аудио отправляется настроенному серверу распознавания.', 'Audio is sent to your configured recognition server.') : tr('Аудио и текст остаются здесь, пока вы не выберете внешний сервис или экспорт.', 'Audio and text stay here unless you choose an external service or export.')}</p>
		{#if !modelInstalled && !external}<div class="setup-notice"><Icon name="layers" size={18}/><div><strong>{tr('Подготовим распознавание', 'Set up recognition')}</strong><p>{tr('Нужна базовая модель. Установите её один раз и работайте без интернета.', 'Install the base model once, then transcribe without an internet connection.')}</p></div><button class="ui-btn ui-btn--outline secondary" onclick={onmodels}>{tr('К моделям', 'Open models')}</button></div>{/if}
	</div>
	<aside class="recent-column" aria-label={tr('Последние записи', 'Recent transcripts')}>
		<div class="recent-heading"><h2>{tr('Недавние записи', 'Recent transcripts')}</h2><button class="text-action" onclick={onhistory}>{tr('Вся история', 'View library')}<Icon name="chevron-right" size={13}/></button></div>
		<div class="recent-list">
			{#if recent.length}{#each recent.slice(0, 5) as item, index}<button class="recent-item" onclick={() => onselect(item.id)}><span class="recent-index">{String(index + 1).padStart(2, '0')}</span><span class="recent-copy"><strong>{item.source_filename}</strong><small><span>{new Date(item.created_ms).toLocaleDateString(locale === 'ru' ? 'ru-RU' : 'en-GB', { day: 'numeric', month: 'short' })}</span><span class="recent-duration">{duration(item.duration_seconds)}</span><em class:done={item.status === 'completed'} class:failed={item.status === 'failed'} class:interrupted={item.status === 'cancelled' || item.status === 'interrupted'} class:pending={!['completed', 'failed', 'cancelled', 'interrupted'].includes(item.status)}>{statusLabel(item.status)}</em></small></span><Icon name="chevron-right" size={14}/></button>{/each}{:else}<div class="recent-empty"><Icon name="history" size={20}/><p>{tr('Здесь появятся ваши разговоры.', 'Your conversations will live here.')}</p><small>{tr('Начните с записи или аудиофайла.', 'Start with a recording or an audio file.')}</small></div>{/if}
		</div>
		<button class="file-drop" onclick={onimport}><Icon name="upload" size={18}/><strong>{tr('Перетащите аудио сюда', 'Drop audio here')}</strong><span>WAV · MP3 · FLAC · M4A · OGG · MP4</span><small>{tr('или выберите файл', 'or choose a file')}</small></button>
		<div class="workspace-signature"><span>VØXSTEN</span><span>NZDS/SOFTWARE</span></div>
	</aside>
</div>

<style>
.home-workspace{--sig:#e9afbf;display:grid;grid-template-columns:minmax(0,1.6fr) minmax(264px,1fr);grid-template-areas:'head head' 'stage recent';gap:20px;max-width:1320px;margin:0 auto;padding:26px 32px 24px;align-items:stretch;width:100%}
.capture-column{grid-area:stage;min-width:0}
.home-heading{grid-area:head;margin-bottom:0}
.section-signal{display:flex;align-items:center;gap:8px;color:var(--accent-bright);font:600 10px/1 var(--mono);letter-spacing:.14em;text-transform:uppercase}
.signal-rule{width:18px;height:1px;background:var(--accent)}
h1{font:600 clamp(20px,1.9vw,24px)/1.2 var(--sans);letter-spacing:-.02em;margin:9px 0 5px;color:var(--text)}
.home-heading p{font-size:12.5px;line-height:1.5;color:var(--muted);max-width:560px;margin:0}

/* Instrument panel: dark display above a neutral control deck. */
.capture-stage{background:var(--surface);border:1px solid var(--border);border-radius:var(--radius-lg);overflow:hidden;box-shadow:inset 0 1px 0 rgb(255 255 255 / 4%)}
.console{background:var(--display-bg);color:var(--display-text);border-bottom:1px solid var(--display-border);padding:9px 12px 11px}
.console-bar{display:flex;align-items:center;gap:8px;padding-bottom:8px;border-bottom:1px solid rgb(255 255 255 / 8%);font:500 9.5px/1 var(--mono);letter-spacing:.14em;text-transform:uppercase;color:var(--display-muted)}
.console-title{flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;color:var(--display-text)}
.console-lamp{width:7px;height:7px;border-radius:50%;background:#4d4d4d;box-shadow:inset 0 0 0 1px rgb(255 255 255 / 14%)}
.console-lamp.live{background:var(--sig)}
.console-lamp.paused{background:transparent;box-shadow:inset 0 0 0 1.5px var(--sig)}
.console-grid{display:grid;grid-template-columns:1fr 1.15fr .85fr;gap:1px;margin-top:9px;background:rgb(255 255 255 / 8%);border:1px solid rgb(255 255 255 / 8%)}
.readout{background:var(--display-bg);padding:6px 9px 7px;min-width:0}
.readout>span{display:block;font:500 9px/1.2 var(--mono);letter-spacing:.12em;text-transform:uppercase;color:var(--display-muted)}
.readout strong,.readout .capture-status{display:flex;align-items:center;gap:6px;height:17px;margin:4px 0 0;font:600 12.5px/17px var(--mono);letter-spacing:.02em;text-transform:uppercase;color:var(--display-text);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.capture-status{margin:4px 0 0}
.capture-status i{width:5px;height:5px;border-radius:50%;background:var(--sig);flex:none}
.capture-status.paused i{background:transparent;box-shadow:inset 0 0 0 1.5px var(--sig)}
.console[data-state='idle'] .capture-status i{background:#6b6b6b}

.stage-body{padding:12px}
.stage-section-head{display:flex;align-items:baseline;justify-content:space-between;gap:10px;margin-bottom:8px}
.stage-section-head h2{font:600 10.5px/1.2 var(--sans);letter-spacing:.1em;text-transform:uppercase;color:var(--text);margin:0}
.source-grid{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:7px}
.source-option{position:relative;display:flex;flex-direction:column;align-items:stretch;text-align:left;gap:4px;min-height:104px;padding:10px 11px 11px;background:var(--surface-2);border:1px solid var(--border);border-left:2px solid var(--border);border-radius:var(--radius-md);color:var(--text);cursor:pointer;box-shadow:inset 0 1px 0 rgb(255 255 255 / 3%)}
.source-option:hover:not(:disabled){background:var(--surface-3);border-color:var(--border)}
.source-option.selected{background:var(--accent-soft);border-color:var(--accent-border);border-left-color:var(--accent)}
.source-option:disabled{opacity:.5;cursor:not-allowed}
.source-option.selected:disabled{opacity:1;cursor:default}
.source-head{display:flex;align-items:center;justify-content:space-between;gap:6px;margin-bottom:5px;color:var(--muted)}
.source-key{font:500 9.5px/1 var(--mono);letter-spacing:.1em}
.source-icon{display:flex;align-items:center;gap:5px}
.source-check{display:grid;place-items:center;width:13px;height:13px;opacity:0;color:var(--accent-bright)}
.source-option.selected .source-check{opacity:1}
.source-option.selected .source-icon,.source-option.selected .source-key{color:var(--accent-bright)}
.source-option strong{font:600 12px/1.3 var(--sans);letter-spacing:.005em}
.source-option small{font:11px/1.45 var(--sans);color:var(--muted);margin-top:1px}
.capture-actions{display:grid;grid-template-columns:minmax(0,1.35fr) minmax(0,1fr);gap:7px;margin-top:11px}
.capture-actions button{display:flex;align-items:center;justify-content:center;gap:8px;min-height:var(--control);padding:0 12px;font-size:12.5px;font-weight:600;white-space:nowrap}
.capture-options{display:flex;align-items:center;gap:8px;width:100%;margin-top:9px;padding:0 2px;min-height:34px;background:transparent;border:0;border-top:1px solid var(--border);box-shadow:none;color:var(--muted);font-size:12px;text-align:left;cursor:pointer}
.capture-options:hover{color:var(--text)}
.capture-options :global(svg:last-child){margin-left:auto}
.privacy-line{display:flex;align-items:flex-start;gap:8px;font-size:11.5px;line-height:1.55;color:var(--muted);margin:11px 0 0}
.privacy-line :global(svg){flex:none;color:var(--muted);margin-top:1px}
.setup-notice{display:flex;gap:10px;align-items:center;margin-top:11px;padding:10px 11px;background:var(--surface-2);border:1px solid var(--border);border-left:2px solid var(--accent);border-radius:var(--radius-md)}
.setup-notice>div{flex:1;min-width:0}
.setup-notice strong{font:600 12px/1.4 var(--sans);display:block}
.setup-notice p{font-size:11.5px;line-height:1.5;color:var(--muted);margin:2px 0 0}
.setup-notice :global(svg){color:var(--accent-bright);flex:none}
.setup-notice button{font-size:12px;white-space:nowrap;min-height:var(--control-sm);padding:0 11px;flex:none}

/* Archive module */
.recent-column{grid-area:recent;display:flex;flex-direction:column;min-width:0;background:var(--surface);border:1px solid var(--border);border-radius:var(--radius-lg);overflow:hidden;box-shadow:inset 0 1px 0 rgb(255 255 255 / 4%)}
.recent-heading{display:flex;align-items:center;justify-content:space-between;gap:10px;padding:11px 13px;border-bottom:1px solid var(--border);background:var(--surface-2)}
.recent-heading h2{font:600 10.5px/1.2 var(--sans);letter-spacing:.1em;text-transform:uppercase;margin:0;color:var(--text)}
.text-action{display:flex;align-items:center;gap:4px;color:var(--muted);font:500 10.5px/1.2 var(--mono);letter-spacing:.06em;text-transform:uppercase;background:none;border:0;box-shadow:none;padding:5px 0;cursor:pointer;white-space:nowrap}
.text-action:hover{color:var(--accent-bright)}
.recent-list{flex:1;min-height:0}
.recent-item{display:grid;grid-template-columns:22px minmax(0,1fr) 14px;gap:8px;width:100%;text-align:left;align-items:center;border:0;border-bottom:1px solid var(--border);background:none;box-shadow:none;padding:9px 12px;color:var(--muted);cursor:pointer}
.recent-item:hover{background:var(--surface-2)}
.recent-index{font:500 9.5px/1 var(--mono);color:var(--text-faint);letter-spacing:.06em;align-self:start;margin-top:4px}
.recent-copy{min-width:0}
.recent-item strong{display:block;color:var(--text);font:600 12px/1.45 var(--sans);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.recent-item small{display:flex;flex-wrap:wrap;align-items:center;gap:8px;margin-top:3px;font:11px/1.4 var(--mono);color:var(--muted);font-variant-numeric:tabular-nums}
.recent-duration{color:var(--text-faint)}
.recent-item em{font-style:normal;font:500 10px/1.4 var(--mono);letter-spacing:.06em;text-transform:uppercase;color:var(--muted);padding-left:8px;border-left:1px solid var(--border)}
.recent-item em.done{color:var(--ok)}
.recent-item em.failed{color:var(--danger)}
.recent-item em.interrupted{color:var(--warn)}
.recent-item em.pending{color:var(--muted)}
.recent-item :global(svg){color:var(--text-faint)}
.recent-empty{padding:22px 14px;color:var(--muted)}
.recent-empty :global(svg){color:var(--text-faint)}
.recent-empty p{font-size:12px;line-height:1.5;margin:9px 0 3px;color:var(--text)}
.recent-empty small{font-size:11.5px;line-height:1.5}
.file-drop{margin:auto 10px 10px;border:1px dashed var(--border);background:transparent;border-radius:var(--radius-md);padding:12px;display:flex;flex-direction:column;align-items:center;gap:4px;color:var(--muted);cursor:pointer;box-shadow:none}
.file-drop:hover{background:var(--surface-2);border-color:var(--accent-border)}
.file-drop :global(svg){color:var(--text-faint);margin-bottom:2px}
.file-drop strong{font:600 11.5px/1.4 var(--sans);color:var(--text)}
.file-drop span{font:9.5px/1.4 var(--mono);letter-spacing:.06em;color:var(--text-faint)}
.file-drop small{font:11px/1.4 var(--sans);color:var(--accent-bright)}
.workspace-signature{display:flex;justify-content:space-between;gap:10px;padding:8px 12px;border-top:1px solid var(--border);background:var(--surface-2);font:500 9px/1.2 var(--mono);letter-spacing:.12em;color:var(--text-faint)}
.source-option:focus-visible,.capture-options:focus-visible,.file-drop:focus-visible,.recent-item:focus-visible,.text-action:focus-visible{outline:2px solid var(--accent-bright);outline-offset:2px}

@media(max-width:1080px){.home-workspace{padding:22px 22px 20px;gap:16px;grid-template-columns:minmax(0,1.5fr) minmax(240px,1fr)}
.source-option{padding:9px;min-height:98px}
.capture-actions button{font-size:12px;gap:6px}
}
@media(max-width:880px){.home-workspace{grid-template-columns:minmax(0,1fr);grid-template-areas:'head' 'stage' 'recent';max-width:720px}
.recent-column{margin-top:0}
}
@media(max-width:600px){.console-grid{grid-template-columns:1fr 1fr}
.readout:first-child{grid-column:1/-1}
}
@media(max-width:520px){.home-workspace{padding:18px 16px 20px;gap:14px}
.source-grid{grid-template-columns:minmax(0,1fr);gap:5px}
.source-option{min-height:0;display:grid;grid-template-columns:auto auto minmax(0,1fr) auto;grid-template-rows:auto auto;grid-template-areas:'key icon copy check' 'key icon hint check';align-items:center;column-gap:9px;row-gap:1px;padding:9px 10px;border-left-width:2px}
.source-head{display:contents}
.source-key{grid-area:key;font-size:9px;margin:0}
.source-icon{grid-area:icon;gap:0}
.source-check{grid-area:check;margin-left:auto}
.source-option strong{grid-area:copy;font-size:12px}
.source-option small{grid-area:hint;font-size:11px;margin-top:0}
.capture-actions{grid-template-columns:minmax(0,1fr);gap:6px}
.capture-actions button{min-height:var(--control)}
.setup-notice{flex-wrap:wrap}
.setup-notice button{width:100%}
}
</style>
