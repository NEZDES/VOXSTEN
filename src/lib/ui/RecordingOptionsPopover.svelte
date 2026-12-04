<script lang="ts">
	import type { Snippet } from 'svelte';
	import { tick } from 'svelte';
	import Icon from './Icon.svelte';
	import {
		CAPTURE_SOURCES,
		isCaptureSource,
		sourceHasMicrophone,
		sourceHasSystem,
		sourceUsesApplication,
		type CaptureSource
	} from './capture-sources.js';

	type Props = {
		locale: 'ru' | 'en';
		open: boolean;
		locked: boolean;
		source: string;
		onSource: (v: CaptureSource) => void;
		microphone: string;
		microphones: string[];
		onMicrophone: (v: string) => void;
		micGain: number;
		onMicGain: (v: number) => void;
		archiveFormat: string;
		onArchiveFormat: (v: string) => void;
		appSupported: boolean;
		apps: { value: string; label: string }[];
		application: string;
		onApplication: (v: string) => void;
		appsLoading: boolean;
		onRefreshApps: () => void;
		applicationSearch: string;
		onSearch: (v: string) => void;
		showAllApps: boolean;
		onShowAllApps: (v: boolean) => void;
		onclose: () => void;
		children?: Snippet;
	};

	let {
		locale,
		open,
		locked,
		source,
		onSource,
		microphone,
		microphones,
		onMicrophone,
		micGain,
		onMicGain,
		archiveFormat,
		onArchiveFormat,
		appSupported,
		apps,
		application,
		onApplication,
		appsLoading,
		onRefreshApps,
		applicationSearch,
		onSearch,
		showAllApps,
		onShowAllApps,
		onclose,
		children
	}: Props = $props();

	const copy = {
		ru: {
			title: 'Параметры записи',
			close: 'Закрыть параметры записи',
			source: 'Тип источника',
			systemDevice: 'Системный звук',
			defaultOutput: 'Устройство вывода по умолчанию',
			systemNote:
				'Записывается текущий системный выход. Выбор другого устройства вывода пока недоступен.',
			unavailable: 'недоступно в этой сборке',
			microphone: 'Микрофон',
			defaultMicrophone: 'Микрофон по умолчанию',
			gain: 'Усиление микрофона',
			format: 'Формат записи',
			application: 'Приложение',
			search: 'Поиск приложения…',
			refresh: 'Обновить список приложений',
			showAll: 'Показать все фоновые процессы',
			loading: 'Загрузка…',
			selectApp: 'Выбрать приложение…',
			appNote:
				'Системный звук не подменяет приложение: захват начнётся только после выбора процесса.',
			treeNote:
				'Записывается дерево выбранного процесса; звук других вкладок браузера может попасть в запись.'
		},
		en: {
			title: 'Recording options',
			close: 'Close recording options',
			source: 'Source',
			systemDevice: 'System audio',
			defaultOutput: 'Default output device',
			systemNote:
				'Records the current system output. Choosing another output device is not available yet.',
			unavailable: 'unavailable in this build',
			microphone: 'Microphone',
			defaultMicrophone: 'Default microphone',
			gain: 'Microphone gain',
			format: 'Recording format',
			application: 'Application',
			search: 'Search app…',
			refresh: 'Refresh applications',
			showAll: 'Show all background processes',
			loading: 'Loading…',
			selectApp: 'Select application…',
			appNote: 'System sound never substitutes for the app: capture starts only after you choose a process.',
			treeNote: 'Records the selected process tree; audio from other browser tabs may be included.'
		}
	} as const;

	let t = $derived(copy[locale]);
	let showMicrophone = $derived(isCaptureSource(source) && sourceHasMicrophone(source));
	let showSystem = $derived(isCaptureSource(source) && sourceHasSystem(source));
	let showAppPicker = $derived(isCaptureSource(source) && sourceUsesApplication(source));
	let visibleApps = $derived(
		application && !apps.some((app) => app.value === application)
			? [...apps, { value: application, label: application }]
			: apps
	);

	let panel = $state<HTMLDivElement | null>(null);
	let sourceSelect = $state<HTMLSelectElement | null>(null);
	let closeButton = $state<HTMLButtonElement | null>(null);

	function triggerElement(): HTMLElement | null {
		return document.querySelector<HTMLElement>('[data-capture-options-trigger]');
	}

	function returnFocusToTrigger() {
		queueMicrotask(() => triggerElement()?.focus({ preventScroll: true }));
	}

	function dismiss() {
		onclose();
		returnFocusToTrigger();
	}

	// Focus the first usable control when the popover opens, but never steal
	// focus from a control the user is already working inside. If that control
	// becomes disabled while open (recording started), focus moves to the
	// nearest still-usable control instead of being dropped on <body>.
	let focusPrimed = false;

	$effect(() => {
		if (!open) {
			focusPrimed = false;
			return;
		}
		const first = locked ? closeButton : sourceSelect;
		if (!first) return;
		void tick().then(() => {
			if (!open) return;
			const active = document.activeElement;
			const inside = active instanceof HTMLElement && Boolean(panel?.contains(active));
			const usable =
				active instanceof HTMLSelectElement ||
				active instanceof HTMLButtonElement ||
				active instanceof HTMLInputElement;
			const disabled =
				(active as HTMLSelectElement | HTMLButtonElement | HTMLInputElement | null)?.disabled ===
				true;
			if (focusPrimed && inside && usable && !disabled) return;
			focusPrimed = true;
			first.focus({ preventScroll: true });
		});
	});

	// Light dismissal: Escape, close button and outside clicks. Clicks on the
	// options trigger are left alone so the trigger can toggle its own state
	// without opening and closing the popover in one event.
	$effect(() => {
		if (!open) return;
		let pointerDismissed = false;
		let pointerStartedInside = false;

		function isInsideOrTrigger(target: EventTarget | null): boolean {
			if (!(target instanceof Node)) return false;
			if (target instanceof Element && target.closest('[data-capture-options-trigger]')) return true;
			return Boolean(panel?.contains(target));
		}

		function outside(event: MouseEvent | PointerEvent) {
			if (isInsideOrTrigger(event.target)) return;
			pointerDismissed = event.type === 'pointerdown';
			onclose();
		}

		function onPointerDown(event: PointerEvent) {
			if (isInsideOrTrigger(event.target)) {
				if (event.button === 0 || event.pointerType !== 'mouse') pointerStartedInside = true;
				return;
			}
			if (event.button !== 0 && event.pointerType === 'mouse') return;
			outside(event);
		}

		function onClick(event: MouseEvent) {
			// The matching pointerdown already dismissed the popover (or the
			// browser skipped it); do not report the same gesture twice.
			if (pointerDismissed) return;
			// A click whose pointerdown began inside is not an outside click:
			// the browser may report it on a shared ancestor (e.g. after
			// dragging the gain slider out of the panel).
			if (pointerStartedInside) {
				pointerStartedInside = false;
				return;
			}
			outside(event);
		}

		function onKeyDown(event: KeyboardEvent) {
			if (event.key !== 'Escape' || event.defaultPrevented) return;
			event.preventDefault();
			event.stopPropagation();
			dismiss();
		}

		document.addEventListener('pointerdown', onPointerDown, true);
		document.addEventListener('click', onClick, true);
		document.addEventListener('keydown', onKeyDown, true);
		return () => {
			document.removeEventListener('pointerdown', onPointerDown, true);
			document.removeEventListener('click', onClick, true);
			document.removeEventListener('keydown', onKeyDown, true);
		};
	});
</script>

{#if open}
	<div
		class="options-popover"
		id="recording-options-popover"
		role="dialog"
		aria-label={t.title}
		tabindex="-1"
		bind:this={panel}
	>
		<header class="popover-head">
			<h2>{t.title}</h2>
			<button
				type="button"
				class="close-btn"
				bind:this={closeButton}
				aria-label={t.close}
				title={t.close}
				onclick={dismiss}
			>
				<Icon name="close" size={16} />
			</button>
		</header>

		<div class="form">
			<label class="field">
				<span>{t.source}</span>
				<select
					bind:this={sourceSelect}
					aria-label={t.source}
					value={source}
					disabled={locked}
					onchange={(event) => {
						const next = event.currentTarget.value;
						if (isCaptureSource(next)) onSource(next);
					}}
				>
					{#each CAPTURE_SOURCES as option (option.id)}
						<option value={option.id} disabled={!appSupported && option.usesApplication}>
							{option.label[locale]}{!appSupported && option.usesApplication ? ` — ${t.unavailable}` : ''}
						</option>
					{/each}
				</select>
			</label>

			{#if showSystem}
				<div class="system-box" role="note" aria-label={t.systemDevice}>
					<div class="system-readout">
						<Icon name="speaker" size={15} />
						<span>{t.systemDevice}</span>
						<strong>{t.defaultOutput}</strong>
					</div>
					<p class="hint">{t.systemNote}</p>
				</div>
			{/if}

			{#if showAppPicker}
				<div class="app-box">
					<div class="app-tools">
						<label class="search-box">
							<Icon name="search" size={15} />
							<input
								type="search"
								aria-label={t.search}
								placeholder={t.search}
								value={applicationSearch}
								disabled={locked || appsLoading}
								oninput={(event) => onSearch(event.currentTarget.value)}
							/>
						</label>
						<button
							type="button"
							class="icon-btn"
							aria-label={t.refresh}
							title={t.refresh}
							disabled={locked || appsLoading}
							onclick={() => onRefreshApps()}
						>
							<Icon name="refresh" size={15} />
						</button>
					</div>

					<label class="field app-field">
						<span>{t.application}</span>
						<select
							aria-label={t.application}
							value={application}
							disabled={locked || appsLoading}
							onchange={(event) => onApplication(event.currentTarget.value)}
						>
							<option value="">
								{appsLoading ? t.loading : t.selectApp}
							</option>
							{#each visibleApps as app (app.value)}
								<option value={app.value}>{app.label}</option>
							{/each}
						</select>
					</label>

					<label class="check">
						<input
							type="checkbox"
							checked={showAllApps}
							disabled={locked}
							onchange={(event) => onShowAllApps(event.currentTarget.checked)}
						/>
						{t.showAll}
					</label>

					<p class="hint">{t.appNote} {t.treeNote}</p>
				</div>
			{/if}

			{#if showMicrophone}
				<label class="field">
					<span>{t.microphone}</span>
					<select
						aria-label={t.microphone}
						value={microphone}
						disabled={locked}
						onchange={(event) => onMicrophone(event.currentTarget.value)}
					>
						{#if !microphones.length || !microphone}
							<option value="">{t.defaultMicrophone}</option>
						{/if}
						{#if microphone && !microphones.includes(microphone)}
							<option value={microphone}>{microphone}</option>
						{/if}
						{#each microphones as device (device)}
							<option value={device}>{device}</option>
						{/each}
					</select>
				</label>

				<label class="field">
					<span>{t.gain}</span>
					<span class="gain-row">
						<input
							type="range"
							aria-label={t.gain}
							min="0.5"
							max="10"
							step="0.5"
							value={micGain}
							disabled={locked}
							oninput={(event) => onMicGain(Number(event.currentTarget.value))}
						/>
						<b>{micGain.toFixed(1)}×</b>
					</span>
				</label>
			{/if}

			<label class="field">
				<span>{t.format}</span>
				<select
					aria-label={t.format}
					value={archiveFormat}
					disabled={locked}
					onchange={(event) => onArchiveFormat(event.currentTarget.value)}
				>
					<option value="flac">FLAC</option>
					<option value="wav">WAV</option>
					<option value="mp3">MP3</option>
					<option value="ogg">Ogg/Opus</option>
				</select>
			</label>

			{#if children}
				<div class="custom">{@render children()}</div>
			{/if}
		</div>
	</div>
{/if}

<style>
	/* Compact control panel: same graphite chassis + dark display language as the instrument. */
	.options-popover {
		position: absolute;
		right: var(--ui-space-4, 1rem);
		top: clamp(4rem, 7vh, 4.5rem);
		z-index: 60;
		box-sizing: border-box;
		width: min(24rem, calc(100vw - var(--ui-space-4, 1rem) * 2));
		max-height: min(70vh, 35rem);
		overflow: auto;
		background: var(--surface-2);
		border: 1px solid var(--border);
		border-radius: var(--radius-md);
		box-shadow: var(--shadow-pop);
		font-family: var(--sans);
	}
	.options-popover :global(.recording-connection) {
		display: flex;
		flex-direction: column;
		gap: var(--ui-space-1, .3125rem);
		font: 600 var(--ui-font-xs, .625rem)/1.2 var(--mono);
		letter-spacing: .04em;
		color: var(--muted);
		text-transform: uppercase;
	}
	.options-popover :global(.recording-connection input) {
		width: 100%;
		box-sizing: border-box;
		min-height: var(--ui-control, var(--control-sm, 1.875rem));
		padding: var(--ui-space-2, .375rem) var(--ui-space-2, .5625rem);
		background: var(--display-bg);
		border: 1px solid var(--display-border);
		border-radius: var(--radius-sm);
		color: var(--display-text);
		font: 500 var(--ui-font-sm, .6875rem)/1.3 var(--mono);
		letter-spacing: normal;
		text-transform: none;
	}
	.options-popover :global(.recording-connection input:focus),
	.options-popover :global(.hint) { outline-color: var(--accent-bright); }

	.popover-head {
		position: sticky;
		top: 0;
		z-index: 1;
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--ui-space-2, .625rem);
		padding: var(--ui-space-2, .625rem) var(--ui-space-3, .75rem);
		background: var(--surface);
		border-bottom: 1px solid var(--border);
		box-shadow: inset 0 1px 0 rgb(255 255 255 / 3%);
	}
	.popover-head h2 {
		margin: 0;
		font: 600 var(--ui-font-sm, .6875rem)/1.2 var(--mono);
		letter-spacing: .11em;
		text-transform: uppercase;
		color: var(--text);
	}
	.popover-head h2::before { content: '▍'; margin-right: var(--ui-space-1, .4375rem); color: var(--accent-bright); }
	.close-btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: calc(var(--ui-space-6, 1.5rem) + .25rem);
		height: calc(var(--ui-space-6, 1.5rem) + .25rem);
		padding: 0;
		border: 1px solid var(--border);
		border-radius: var(--radius-sm);
		background: transparent;
		color: var(--muted);
		cursor: pointer;
	}
	.close-btn :global(svg) { width: var(--ui-icon, 1rem); height: var(--ui-icon, 1rem); }
	.close-btn:hover { color: var(--text); background: var(--surface-3); }

	.form { display: flex; flex-direction: column; gap: var(--ui-space-2, .625rem); padding: var(--ui-space-3, .75rem); }
	.field { display: flex; flex-direction: column; gap: var(--ui-space-1, .3125rem); min-width: 0; }
	.field > span:first-child {
		font: 600 var(--ui-font-xs, .5625rem)/1.2 var(--mono);
		letter-spacing: .12em;
		text-transform: uppercase;
		color: var(--muted-2);
	}
	.field select, .search-box, .gain-row {
		min-height: var(--ui-control, var(--control-sm, 1.875rem));
		box-sizing: border-box;
		background: var(--display-bg);
		border: 1px solid var(--display-border);
		border-radius: var(--radius-sm);
	}
	.field select {
		width: 100%;
		min-width: 0;
		padding: var(--ui-space-2, .375rem) var(--ui-space-6, 1.875rem) var(--ui-space-2, .375rem) var(--ui-space-2, .5625rem);
		color: var(--display-text);
		font: 500 var(--ui-font-sm, .71875rem)/1.3 var(--sans);
		appearance: none;
		background-image: var(--select-chevron);
		background-repeat: no-repeat;
		background-position: right var(--ui-space-2, .5625rem) center;
	}
	.field select:focus, .search-box:focus-within { outline: 2px solid var(--accent-bright); outline-offset: 1px; }
	.field select:disabled, .search-box input:disabled, .gain-row input:disabled { opacity: .45; cursor: not-allowed; }

	.app-box {
		display: flex;
		flex-direction: column;
		gap: var(--ui-space-2, .5rem);
		padding: var(--ui-space-2, .5625rem);
		background: var(--surface);
		border: 1px solid var(--border);
		border-radius: var(--radius-sm);
	}
	.system-box {
		display: flex;
		flex-direction: column;
		gap: var(--ui-space-1, .3125rem);
		padding: var(--ui-space-2, .5625rem);
		background: var(--surface);
		border: 1px solid var(--border);
		border-radius: var(--radius-sm);
	}
	.system-readout {
		display: flex;
		align-items: center;
		gap: var(--ui-space-2, .5rem);
		min-width: 0;
		color: var(--display-text);
		font: 500 var(--ui-font-sm, .75rem)/1.3 var(--sans);
	}
	.system-readout :global(svg) { flex: none; width: var(--ui-icon, .9375rem); height: var(--ui-icon, .9375rem); color: var(--accent-bright); }
	.system-readout span { flex: none; color: var(--display-muted); }
	.system-readout strong { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 600; }
	.app-tools { display: flex; align-items: stretch; gap: var(--ui-space-1, .375rem); }
	.search-box {
		flex: 1 1 auto;
		min-width: 0;
		display: flex;
		align-items: center;
		gap: var(--ui-space-1, .4375rem);
		padding: 0 var(--ui-space-2, .5625rem);
		color: var(--display-muted);
	}
	.search-box :global(svg) { flex: none; width: var(--ui-icon, .9375rem); height: var(--ui-icon, .9375rem); }
	.search-box input {
		flex: 1 1 auto;
		min-width: 0;
		border: 0;
		outline: 0;
		background: transparent;
		color: var(--display-text);
		font: 500 var(--ui-font-sm, .6875rem)/1.3 var(--sans);
	}
	.search-box input::placeholder { color: var(--display-muted); }
	.app-field { margin: 0; }
	.icon-btn {
		flex: 0 0 auto;
		width: var(--ui-control, var(--control-sm, 1.875rem));
		display: inline-flex;
		align-items: center;
		justify-content: center;
		padding: 0;
		border: 1px solid var(--border);
		border-radius: var(--radius-sm);
		background: var(--surface-3);
		color: var(--muted);
		cursor: pointer;
	}
	.icon-btn :global(svg) { width: var(--ui-icon, .9375rem); height: var(--ui-icon, .9375rem); }
	.icon-btn:hover:not(:disabled) { color: var(--text); border-color: var(--accent-border); }
	.check { display: flex; align-items: center; gap: var(--ui-space-2, .5rem); color: var(--muted); font: 500 var(--ui-font-xs, .65625rem)/1.3 var(--sans); cursor: pointer; }
	.check input { accent-color: var(--accent); }
	.hint { margin: 0; color: var(--muted-2); font: 400 var(--ui-font-xs, .625rem)/1.45 var(--sans); }

	.gain-row {
		display: flex;
		align-items: center;
		gap: var(--ui-space-1, .5625rem);
		padding: 0 var(--ui-space-2, .625rem);
	}
	.gain-row input { flex: 1 1 auto; min-width: 0; accent-color: var(--accent); }
	.gain-row b { flex: none; min-width: 2.5rem; text-align: right; color: var(--display-text); font: 600 var(--ui-font-sm, .6875rem)/1 var(--mono); font-variant-numeric: tabular-nums; }

	.custom {
		display: flex;
		flex-direction: column;
		gap: var(--ui-space-2, .5rem);
		padding-top: var(--ui-space-2, .625rem);
		border-top: 1px solid var(--border);
	}

	.options-popover :is(button, select, input):focus-visible { outline: 2px solid var(--accent-bright); outline-offset: 2px; }

	@media(max-width: 740px) {
		.options-popover { right: var(--ui-space-2, .5rem); left: var(--ui-space-2, .5rem); width: auto; max-height: min(62vh, 30rem); }
		.form { gap: var(--ui-space-2, .5625rem); padding: var(--ui-space-2, .625rem); }
	}
</style>
