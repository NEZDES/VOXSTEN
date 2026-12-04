<script lang="ts">
	import Icon from './Icon.svelte';
	import { modelTitle } from './catalog-copy.js';
	import { recordingCount as countRecordings } from './plural.js';
	let { locale, items, query = $bindable(''), selection = [], deleting = false, ontoggle, ondelete, onselect, onimport, onrecord, onfolders }: { locale: 'ru' | 'en'; items: { id: string; source_filename: string; created_ms: number; duration_seconds?: number; status: string; kind: string; model_version?: string }[]; query?: string; selection?: string[]; deleting?: boolean; ontoggle?: (ids: string[]) => void; ondelete?: (ids: string[]) => void; onselect: (id: string) => void; onimport: () => void; onrecord: () => void; onfolders: () => void } = $props();
	const tr = (ru: string, en: string) => locale === 'ru' ? ru : en;
	const recordingCount = (n: number) => countRecordings(n, locale);
	function modelLabel(id?: string): string {
		if (!id) return '';
		return modelTitle(id, locale, id);
	}
	let filter = $state('all');
	let visible = $derived(items.filter(item => (!query || item.source_filename.toLocaleLowerCase().includes(query.toLocaleLowerCase())) && (filter === 'all' || (filter === 'completed' ? item.status === 'completed' : item.status !== 'completed'))));
	const deletable = (status: string) => !['queued', 'preparing', 'transcribing'].includes(status);
	let eligible = $derived(visible.filter(item => deletable(item.status)).map(item => item.id));
	let allSelected = $derived(eligible.length > 0 && eligible.every(id => selection.includes(id)));
	function toggle(id: string) { ontoggle?.(selection.includes(id) ? selection.filter(value => value !== id) : [...selection, id]); }
	function duration(value?: number) { if (value == null || !Number.isFinite(value)) return '—'; const seconds = Math.max(0, Math.round(value)); return `${Math.floor(seconds / 60).toString().padStart(2, '0')}:${(seconds % 60).toString().padStart(2, '0')}`; }
	function sourceFormat(filename: string) { return /\.(wav|mp3|flac|m4a|ogg|opus|mp4|aac|webm|wma|aiff?)$/i.exec(filename)?.[1]?.toUpperCase() ?? ''; }
	const status = (value: string) => ({ completed: tr('Готово', 'Completed'), transcribing: tr('Распознавание', 'Transcribing'), preparing: tr('Подготовка', 'Preparing'), queued: tr('В очереди', 'Queued'), failed: tr('Ошибка', 'Failed'), cancelled: tr('Отменено', 'Cancelled'), interrupted: tr('Прервано', 'Interrupted') }[value] ?? value);
</script>
<section class="library-workspace" aria-label={tr('История записей', 'Recording library')}>
	<header><div class="head-copy"><div class="section-signal"><span class="signal-rule"></span>{tr('Архив · 02', 'Archive · 02')}</div><h1>{tr('История записей', 'Recording history')}</h1><p>{tr('Локальный архив: поиск, отбор, удаление.', 'Local archive: search, select, delete.')}</p></div><div class="head-actions"><span class="head-total">{recordingCount(items.length)}</span><button class="ui-btn ui-btn--primary primary" onclick={onimport}><Icon name="upload" size={16}/>{tr('Открыть файл', 'Import audio')}</button></div></header>
	<div class="library-toolbar"><div class="library-filters" aria-label={tr('Фильтр записей', 'Recording filter')}>{#each ['all', 'completed', 'pending'] as value}<button class:active={filter === value} aria-pressed={filter === value} onclick={() => filter = value}>{value === 'all' ? tr('Все записи', 'All recordings') : value === 'completed' ? tr('Готовые', 'Completed') : tr('В работе', 'In progress')}{#if value === 'all'}<span>{items.length}</span>{/if}</button>{/each}</div><label class="library-search"><Icon name="search" size={15}/><input aria-label={tr('Поиск в истории', 'Search library')} placeholder={tr('Найти запись…', 'Find a recording…')} bind:value={query}/></label></div>
	<div class="selection-toolbar" class:active={selection.length > 0}>
		<label><input type="checkbox" aria-label={tr('Выбрать все доступные записи', 'Select all available recordings')} checked={allSelected} indeterminate={!allSelected && eligible.some(id => selection.includes(id))} disabled={deleting || !eligible.length} onchange={() => ontoggle?.(allSelected ? selection.filter(id => !eligible.includes(id)) : [...new Set([...selection, ...eligible])])}/>{tr('Выбрать все', 'Select all')}</label>
		<span class="selection-note">{selection.length ? tr(`Выбрано: ${selection.length}`, `${selection.length} selected`) : tr('Отметьте записи для массовых действий', 'Tick recordings for bulk actions')}</span>
		{#if selection.length}<div class="selection-actions"><button class="ui-btn ui-btn--outline secondary" disabled={deleting} onclick={() => ondelete?.(selection)}><Icon name="trash" size={14}/>{tr('Удалить выбранные', 'Delete selected')} ({selection.length})</button><button class="text-action" disabled={deleting} onclick={() => ontoggle?.([])}>{tr('Снять выбор', 'Clear selection')}</button></div>{/if}
	</div>
	<div class="recording-table"><div class="table-heading"><span></span><span>{tr('Запись', 'Recording')}</span><span>{tr('Длительность', 'Duration')}</span><span>{tr('Дата', 'Date')}</span><span>{tr('Состояние', 'Status')}</span><span></span></div>
		{#each visible as item, index (item.id)}
			<div class="selectable-recording" class:checked={selection.includes(item.id)}>
				<input type="checkbox" aria-label={`${tr('Выбрать запись', 'Select recording')}: ${item.source_filename}`} checked={selection.includes(item.id)} disabled={deleting || !deletable(item.status)} onchange={() => toggle(item.id)}/>
				<button class="recording-row" data-testid="library-recording" onclick={() => onselect(item.id)}><span class="row-index">{String(index + 1).padStart(2, '0')}</span><span class="recording-name"><span class="file-symbol"><Icon name={item.kind === 'live' ? 'mic' : 'file'} size={16}/></span><span class="recording-copy"><strong>{item.source_filename}</strong><small><span class="compact-duration">{duration(item.duration_seconds)} · </span>{item.kind === 'live' ? tr('Запись разговора', 'Conversation recording') : tr('Импортированный файл', 'Imported audio')}{#if sourceFormat(item.source_filename)} <code title={tr('Формат исходника', 'Source format')}>{sourceFormat(item.source_filename)}</code>{/if}{#if modelLabel(item.model_version)} · {modelLabel(item.model_version)}{/if}</small></span></span><time>{duration(item.duration_seconds)}</time><span class="recording-date">{new Date(item.created_ms).toLocaleDateString(locale === 'ru' ? 'ru-RU' : 'en-GB', { day: 'numeric', month: 'short', year: 'numeric' })}</span><span class="recording-status" data-status={item.status}><i></i>{status(item.status)}</span><Icon name="chevron-right" size={15}/></button>
			</div>
		{:else}<div class="empty-library"><Icon name="history" size={26}/><h2>{query ? tr('Ничего не найдено', 'No recordings found') : tr('Архив пуст', 'Archive is empty')}</h2><p>{query ? tr('Попробуйте другое название.', 'Try another recording name.') : tr('Запишите разговор или откройте аудиофайл.', 'Record a conversation or import an audio file.')}</p><button class="ui-btn ui-btn--outline secondary" onclick={query ? () => query = '' : onrecord}>{query ? tr('Сбросить поиск', 'Clear search') : tr('Новая расшифровка', 'New transcript')}</button></div>{/each}
	</div>
	<footer><span>{recordingCount(visible.length)}</span><button class="folder-navigation" onclick={onfolders}><Icon name="folder" size={14}/>{tr('Управление папками', 'Manage folders')}</button><span>{tr('Библиотека хранится на этом устройстве', 'Library stored on this device')}</span></footer>
</section>

<style>
.library-workspace{max-width:1320px;padding:24px 32px 22px;margin:0 auto;width:100%}
header{display:flex;justify-content:space-between;align-items:flex-end;gap:20px;padding-bottom:14px}
.head-copy{min-width:0}
.section-signal{display:flex;align-items:center;gap:8px;font:600 10px/1 var(--mono);letter-spacing:.14em;text-transform:uppercase;color:var(--accent-bright)}
.signal-rule{width:18px;height:1px;background:var(--accent)}
header h1{font:600 clamp(20px,1.9vw,24px)/1.2 var(--sans);letter-spacing:-.02em;margin:9px 0 4px;color:var(--text)}
header p{font-size:12.5px;line-height:1.5;color:var(--muted);margin:0}
.head-actions{display:flex;align-items:center;gap:12px;flex:none}
.head-total{font:500 10.5px/1.2 var(--mono);letter-spacing:.06em;text-transform:uppercase;color:var(--muted);white-space:nowrap}
header button{display:flex;align-items:center;gap:7px;min-height:var(--control);padding:0 13px;font-size:12.5px;font-weight:600;white-space:nowrap}
header button.primary:hover:not(:disabled){background:var(--accent-hover)!important;border-color:var(--accent-hover)!important}
header button:disabled{opacity:.45;cursor:not-allowed}

.library-toolbar{display:flex;align-items:center;justify-content:space-between;gap:14px;padding:9px 0;border-top:1px solid var(--border);border-bottom:1px solid var(--border)}
.library-filters{display:flex;gap:2px;min-width:0;overflow-x:auto;scrollbar-width:none}
.library-filters::-webkit-scrollbar{display:none}
.library-filters button{background:transparent;border:1px solid transparent;border-radius:var(--radius-sm);color:var(--muted);font:500 11.5px/1.2 var(--sans);min-height:30px;padding:0 10px;cursor:pointer;white-space:nowrap;box-shadow:none}
.library-filters button:hover:not(:disabled){background:var(--surface-2);color:var(--text)}
.library-filters button:disabled{opacity:.45;cursor:not-allowed}
.library-filters button.active{background:var(--surface-3);border-color:var(--border);color:var(--text);box-shadow:inset 0 -2px 0 var(--accent)}
.library-filters button span{font:500 10px/1.2 var(--mono);padding:1px 4px;border-radius:2px;background:var(--surface-2);border:1px solid var(--border);margin-left:6px;color:var(--muted)}
.library-search{display:flex;gap:7px;align-items:center;color:var(--muted);border:1px solid var(--border);border-radius:var(--radius-sm);background:var(--surface-2);padding:0 9px;min-width:210px;height:var(--control-sm)}
.library-search:focus-within{border-color:var(--accent-border);color:var(--text)}
.library-search input{border:0;background:transparent;padding:0;font-size:12px;min-height:28px;width:100%;min-width:0;color:var(--text)}
.library-search input::placeholder{color:var(--text-faint)}

.selection-toolbar{display:flex;align-items:center;gap:12px;min-height:42px;padding:4px 0;flex-wrap:wrap;font-size:11.5px;color:var(--muted);border-bottom:1px solid var(--border)}
.selection-toolbar.active{border-bottom-color:var(--accent-border)}
.selection-toolbar label{display:flex;align-items:center;gap:7px;cursor:pointer;font-size:11.5px;white-space:nowrap}
.selection-toolbar input[type='checkbox']{width:14px;height:14px;margin:0;accent-color:var(--accent)}
.selection-note{flex:1;min-width:0;font:500 10px/1.3 var(--mono);letter-spacing:.05em;text-transform:uppercase;color:var(--text-faint);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.selection-toolbar.active .selection-note{color:var(--accent-bright)}
.selection-actions{display:flex;align-items:center;gap:8px}
.selection-actions button{min-height:30px;font-size:11.5px;padding:0 10px;display:flex;align-items:center;gap:6px}
.selection-actions .text-action{border:0;background:none;box-shadow:none;padding:0 2px;color:var(--muted);font:500 10.5px/1.2 var(--mono);letter-spacing:.06em;text-transform:uppercase}
.selection-actions .text-action:hover:not(:disabled){color:var(--accent-bright)}
.selection-actions .text-action:disabled{opacity:.45;cursor:not-allowed}

.selectable-recording{display:grid;grid-template-columns:26px minmax(0,1fr);align-items:center;border-bottom:1px solid var(--border);background:none}
.selectable-recording.checked{background:var(--accent-soft);box-shadow:inset 2px 0 0 var(--accent)}
.selectable-recording>input{width:14px;height:14px;margin:0 auto;accent-color:var(--accent)}
.table-heading,.recording-row{display:grid;grid-template-columns:26px minmax(180px,1fr) 76px 108px 112px 16px;gap:14px;align-items:center}
.table-heading{font:500 9.5px/1.2 var(--mono);letter-spacing:.1em;text-transform:uppercase;color:var(--muted);padding:8px 12px 8px 26px;border-bottom:1px solid var(--border);background:var(--surface-2)}
.recording-row{width:100%;border:0;background:none;text-align:left;padding:9px 12px 9px 0;color:var(--muted);cursor:pointer;border-radius:0;box-shadow:none}
.recording-row:hover{background:var(--surface-2)}
.row-index{font:500 9.5px/1 var(--mono);letter-spacing:.06em;color:var(--text-faint);align-self:start;margin-top:5px}
.recording-name{display:flex;align-items:center;gap:10px;min-width:0}
.recording-copy{min-width:0}
.compact-duration{display:none}
.recording-copy code{font:10px var(--mono);border:1px solid var(--border);padding:0 3px;border-radius:2px;margin-left:4px}
.file-symbol{display:grid;place-items:center;background:var(--surface-2);border:1px solid var(--border);border-radius:var(--radius-sm);width:28px;height:30px;color:var(--accent-bright);flex:none}
.recording-name strong{display:block;color:var(--text);font:600 12.5px/1.45 var(--sans);overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.recording-name small{display:block;font:11px/1.4 var(--sans);margin-top:1px;color:var(--muted);overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.recording-row time{font:11.5px/1.4 var(--mono);color:var(--muted);font-variant-numeric:tabular-nums}
.recording-date{font:11px/1.4 var(--mono);color:var(--muted);font-variant-numeric:tabular-nums;white-space:nowrap}
.recording-status{display:flex;align-items:center;gap:6px;font:500 10.5px/1.3 var(--mono);letter-spacing:.05em;text-transform:uppercase;color:var(--muted);white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
.recording-status i{width:5px;height:5px;border-radius:50%;background:var(--muted);flex:none}
.recording-status[data-status=completed]{color:var(--ok)}
.recording-status[data-status=completed] i{background:var(--ok)}
.recording-status[data-status=failed]{color:var(--danger)}
.recording-status[data-status=failed] i{background:var(--danger)}
.recording-status[data-status=interrupted],.recording-status[data-status=cancelled]{color:var(--warn)}
.recording-status[data-status=interrupted] i,.recording-status[data-status=cancelled] i{background:var(--warn)}
.recording-row :global(svg){color:var(--text-faint)}
footer{display:flex;justify-content:space-between;align-items:center;gap:16px;padding-top:10px;color:var(--muted);font:500 10.5px/1.3 var(--mono);letter-spacing:.05em;text-transform:uppercase}
footer .folder-navigation{display:inline-flex;align-items:center;gap:6px;min-height:28px;padding:0;border:0;background:transparent;box-shadow:none;color:var(--muted);font:500 10.5px/1.3 var(--mono);letter-spacing:.05em;text-transform:uppercase;cursor:pointer}
footer .folder-navigation:hover{color:var(--accent-bright)}
.empty-library{text-align:center;padding:52px 16px;color:var(--muted)}
.empty-library :global(svg){color:var(--text-faint)}
.empty-library h2{color:var(--text);font:600 16px/1.3 var(--sans);letter-spacing:-.01em;margin:10px 0 4px}
.empty-library p{font-size:12px;line-height:1.5;margin:0 0 14px}
.empty-library .secondary{min-height:var(--control);padding:0 13px;font-size:12px}

@media(max-width:1200px){.library-workspace{padding:22px 22px 20px}
.table-heading,.recording-row{grid-template-columns:24px minmax(140px,1fr) 68px 96px 100px 14px;gap:10px}
}
@media(max-width:900px){.table-heading,.recording-row{grid-template-columns:minmax(0,1fr) 68px 100px 14px}
.table-heading>:nth-child(1),.table-heading>:nth-child(4),.recording-row>:nth-child(1),.recording-row>:nth-child(4){display:none}
.table-heading{padding-left:26px}
}
@media(max-width:700px){.library-workspace{padding:18px 16px 18px}
header{align-items:flex-start;flex-direction:column;gap:12px}
.head-actions{width:100%;justify-content:space-between}
header button{min-height:var(--control)}
.library-toolbar{flex-direction:column;align-items:stretch;gap:8px}
.library-search{min-width:0;width:100%}
.selection-note{display:none}
.table-heading{display:none}
.table-heading,.recording-row{grid-template-columns:minmax(0,1fr) 92px 14px}
.recording-row>:nth-child(3){display:none}
.compact-duration{display:inline;font-family:var(--mono)}
.recording-row{padding:9px 0;gap:9px}
.recording-name strong{font-size:12px}
.recording-status{font-size:9.5px;letter-spacing:.04em}
footer span:last-child{display:none}
footer{gap:10px}
}
</style>
