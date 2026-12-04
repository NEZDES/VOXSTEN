<script lang="ts">
	import Icon from './Icon.svelte';
	import brand from '#lib/assets/favicon.svg';
	let { locale, view, settingsOpen, settingsSection, onnav, onsettings, onlocale, theme, ontheme }: { locale: 'ru' | 'en'; view: string; settingsOpen: boolean; settingsSection: string; onnav: (view: 'home' | 'history' | 'compare') => void; onsettings: (section: string) => void; onlocale: (value: 'ru' | 'en') => void; theme: string; ontheme: () => void } = $props();
	const tr = (ru: string, en: string) => locale === 'ru' ? ru : en;
</script>
<aside class="app-rail" aria-label={tr('Рабочее пространство', 'Workspace')}>
	<a class="rail-brand" href="#home" onclick={(event) => { event.preventDefault(); onnav('home'); }}>
		<img src={brand} alt="" width="32" height="32" />
		<span class="brand-copy"><strong>VØXSTEN</strong><small>NZDS / SOFTWARE</small></span>
	</a>

	<nav class="rail-nav" aria-label={tr('Разделы приложения', 'Application sections')}>
		<div class="rail-group">
			<span class="group-label" aria-hidden="true">{tr('Сессия', 'Session')} · 01—03</span>
			<button aria-label={tr('Новая расшифровка', 'New transcript')} class:active={!settingsOpen && view === 'home'} aria-current={!settingsOpen && view === 'home' ? 'page' : undefined} onclick={() => onnav('home')}><Icon name="plus" size={18}/><span class="key-text"><i class="key-code" aria-hidden="true">01</i>{tr('Новая расшифровка', 'New transcript')}</span></button>
			<button aria-label={tr('История', 'Library')} class:active={!settingsOpen && view === 'history'} aria-current={!settingsOpen && view === 'history' ? 'page' : undefined} onclick={() => onnav('history')}><Icon name="history" size={17}/><span class="key-text"><i class="key-code" aria-hidden="true">02</i>{tr('История', 'Library')}</span></button>
			<button aria-label={tr('Сравнение', 'Compare')} class:active={!settingsOpen && view === 'compare'} aria-current={!settingsOpen && view === 'compare' ? 'page' : undefined} onclick={() => onnav('compare')}><Icon name="compare" size={17}/><span class="key-text"><i class="key-code" aria-hidden="true">03</i>{tr('Сравнение', 'Compare')}</span></button>
		</div>
		<div class="rail-group">
			<span class="group-label" aria-hidden="true">{tr('Система', 'System')} · 04—05</span>
			<button aria-label={tr('Модели', 'Models')} class:active={settingsOpen && settingsSection === 'recognition'} aria-current={settingsOpen && settingsSection === 'recognition' ? 'page' : undefined} onclick={() => onsettings('recognition')}><Icon name="layers" size={17}/><span class="key-text"><i class="key-code" aria-hidden="true">04</i>{tr('Модели', 'Models')}</span></button>
			<button aria-label={tr('Среда выполнения', 'Runtime')} class:active={settingsOpen && settingsSection === 'runtime'} aria-current={settingsOpen && settingsSection === 'runtime' ? 'page' : undefined} onclick={() => onsettings('runtime')}><Icon name="cpu" size={17}/><span class="key-text"><i class="key-code" aria-hidden="true">05</i>{tr('Среда выполнения', 'Runtime')}</span></button>
		</div>
	</nav>

	<div class="rail-bottom">
		<div class="rail-caption"><span class="brand-rule"></span><span>Sound into substance.</span></div>
		<button class="rail-settings" class:active={settingsOpen && !['recognition','runtime'].includes(settingsSection)} aria-label={tr('Настройки', 'Settings')} onclick={() => onsettings('appearance')}><Icon name="settings" size={17}/><span class="key-text">{tr('Настройки', 'Settings')}</span></button>
		<div class="rail-preferences">
			<button aria-label={tr('Сменить язык', 'Change language')} title={tr('Сменить язык', 'Change language')} onclick={() => onlocale(locale === 'ru' ? 'en' : 'ru')}><Icon name="globe" size={15}/><span>{locale.toUpperCase()}</span></button>
			<button class="theme-action" aria-label={tr('Сменить тему', 'Change theme')} title={tr('Сменить тему', 'Change theme')} onclick={ontheme}><Icon name={theme === 'light' ? 'sun' : theme === 'system' ? 'monitor' : 'moon'} size={16}/></button>
			<span class="rail-version" aria-label={`${__APP_VERSION__} ${__APP_EDITION__}`}>{__APP_VERSION__}<br />{__APP_EDITION__}</span>
		</div>
	</div>
</aside>
<style>
	.app-rail {
		--rail-pad: var(--ui-space-3);
		position: fixed;
		inset: 0 auto 0 0;
		width: var(--ui-nav-width, var(--nav-width, 176px));
		z-index: 45;
		box-sizing: border-box;
		display: flex;
		flex-direction: column;
		padding: calc(var(--ui-space-4) + 2px) var(--rail-pad) calc(var(--ui-space-3) + 2px);
		background: var(--rail, var(--surface-2));
		color: var(--text);
		border-right: 1px solid var(--border);
		box-shadow: inset -1px 0 0 rgb(0 0 0 / 8%);
		font-family: var(--sans);
	}

	/* Chassis mark */
	.rail-brand {
		display: flex;
		align-items: center;
		gap: var(--ui-space-2);
		padding: var(--ui-space-1) calc(var(--ui-space-1) + 2px) var(--ui-space-4);
		border-bottom: 1px solid var(--border);
		color: var(--text);
		text-decoration: none;
	}
	.rail-brand img { border-radius: var(--radius-sm); flex: none; width: calc(var(--ui-icon) * 1.8); height: calc(var(--ui-icon) * 1.8); }
	.brand-copy { display: flex; flex-direction: column; gap: var(--ui-space-1); min-width: 0; }
	.brand-copy strong { font-size: var(--ui-font-sm); font-weight: 700; letter-spacing: .13em; line-height: 1; }
	.brand-copy small { font: 500 var(--ui-font-xs)/1 var(--mono); letter-spacing: .09em; text-transform: uppercase; color: var(--muted-2); }

	/* Grouped keys */
	.rail-nav { margin-top: calc(var(--ui-space-4) + 2px); display: flex; flex-direction: column; gap: var(--ui-space-4); min-height: 0; }
	.rail-group { display: flex; flex-direction: column; gap: 2px; }
	.group-label { padding: 0 var(--ui-space-2) var(--ui-space-1); font: 600 var(--ui-font-xs)/1 var(--mono); letter-spacing: .14em; text-transform: uppercase; color: var(--muted-2); }

	.rail-nav button,
	.rail-settings {
		position: relative;
		display: flex;
		align-items: center;
		gap: var(--ui-space-2);
		width: 100%;
		min-height: var(--ui-control);
		box-sizing: border-box;
		padding: var(--ui-space-1) var(--ui-space-2);
		border: 1px solid transparent;
		border-radius: var(--radius-sm);
		background: transparent;
		color: var(--muted);
		font: 600 var(--ui-font-sm)/1.3 var(--sans);
		text-align: left;
		cursor: pointer;
	}
	.rail-nav button :global(svg),
	.rail-settings :global(svg) { flex: none; opacity: .85; width: var(--ui-icon); height: var(--ui-icon); }
	.key-text { display: flex; align-items: center; gap: var(--ui-space-2); min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
	.key-code { flex: none; font: 600 var(--ui-font-xs)/1 var(--mono); font-style: normal; letter-spacing: .04em; color: var(--muted-2); }

	.rail-nav button:hover,
	.rail-settings:hover { background: var(--surface-3); color: var(--text); }
	.rail-nav button.active,
	.rail-settings.active { background: var(--accent-soft); color: var(--text); }
	.rail-nav button.active::before,
	.rail-settings.active::before { content: ''; position: absolute; left: 0; top: 6px; bottom: 6px; width: 2px; border-radius: 1px; background: var(--accent); }
	.rail-nav button.active :global(svg),
	.rail-settings.active :global(svg) { color: var(--accent-bright); opacity: 1; }
	.rail-nav button.active .key-code { color: var(--accent-bright); }

	/* Bottom cluster */
	.rail-bottom { margin-top: auto; }
	.rail-caption { display: flex; gap: var(--ui-space-2); align-items: center; margin: 0 var(--ui-space-2) var(--ui-space-3); color: var(--muted-2); font: italic 400 var(--ui-font-xs)/1.3 var(--serif); }
	.brand-rule { width: calc(var(--ui-space-4) - 2px); height: 1px; flex: none; background: var(--accent); }
	.rail-preferences { display: flex; align-items: center; gap: var(--ui-space-1); border-top: 1px solid var(--border); padding-top: var(--ui-space-3); margin-top: var(--ui-space-1); }
	.rail-preferences button {
		display: flex;
		align-items: center;
		justify-content: center;
		gap: var(--ui-space-1);
		min-height: var(--ui-control-sm);
		box-sizing: border-box;
		padding: 0 var(--ui-space-2);
		border: 1px solid var(--border);
		border-radius: var(--radius-sm);
		background: var(--surface-2);
		color: var(--muted);
		font: 600 var(--ui-font-xs)/1 var(--mono);
		cursor: pointer;
	}
	.rail-preferences button:hover { color: var(--text); background: var(--surface-3); }
	.rail-preferences button.theme-action { border-color: transparent; padding: 0 var(--ui-space-1); }
	.rail-version { margin-left: auto; color: var(--muted-2); font: 500 var(--ui-font-xs)/1.3 var(--mono); font-variant-numeric: tabular-nums; text-align: right; }

	.rail-nav button:focus-visible,
	.rail-settings:focus-visible,
	.rail-preferences button:focus-visible,
	.rail-brand:focus-visible { outline: 2px solid var(--accent-bright); outline-offset: 2px; }

	/* Compact bottom bar on narrow screens */
	@media(max-width: 960px) {
		.app-rail { inset: auto 0 0; width: auto; height: 64px; flex-direction: row; align-items: center; gap: var(--ui-space-1); padding: var(--ui-space-1) var(--ui-space-2); border-right: 0; border-top: 1px solid var(--border); }
		.rail-brand, .rail-caption, .group-label, .key-code, .rail-version { display: none; }
		.rail-nav { margin: 0; display: flex; flex: 1; flex-direction: row; gap: 2px; min-width: 0; }
		.rail-group { display: contents; }
		.rail-nav button { flex: 1 1 0; min-width: 0; flex-direction: column; gap: var(--ui-space-1); min-height: 50px; padding: var(--ui-space-1) 2px; font-size: var(--ui-font-xs); line-height: 1.1; letter-spacing: -.01em; justify-content: center; text-align: center; }
		.key-text { display: block; white-space: normal; overflow: hidden; }
		.rail-bottom { margin: 0; display: flex; align-items: center; gap: 0; }
		.rail-settings { width: calc(var(--ui-icon-btn) + 2px); min-width: calc(var(--ui-icon-btn) + 2px); justify-content: center; padding: 0; min-height: var(--ui-icon-btn); }
		.rail-settings .key-text { display: none; }
		.rail-preferences { border: 0; margin: 0; padding: 0; gap: 0; }
		.rail-preferences button { padding: 0 var(--ui-space-1); border: 0; gap: 3px; min-height: var(--ui-control); }
		.rail-preferences button :global(svg) { display: none; }
		.rail-preferences button.theme-action :global(svg) { display: block; }
	}
</style>
