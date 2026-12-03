<script lang="ts">
	import type { Snippet } from 'svelte';
	import { tick } from 'svelte';
	import Icon from './Icon.svelte';

	type Props = {
		locale: 'ru' | 'en';
		open: boolean;
		locked: boolean;
		source: string;
		onSource: (v: string) => void;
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
			micSource: 'Микрофон',
			systemSource: 'Система',
			bothSource: 'Система + микрофон',
			appSource: 'Приложение',
			appMicSource: 'Приложение + микрофон',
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
			micSource: 'Microphone',
			systemSource: 'System',
			bothSource: 'System + microphone',
			appSource: 'Application',
			appMicSource: 'Application + microphone',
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
	let showMicrophone = $derived(source !== 'system' && source !== 'application');
	let showAppPicker = $derived(source === 'application' || source === 'application_and_microphone');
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
					onchange={(event) => onSource(event.currentTarget.value)}
				>
					<option value="system_and_microphone">{t.bothSource}</option>
					<option value="system">{t.systemSource}</option>
					<option value="microphone">{t.micSource}</option>
					{#if appSupported}
						<option value="application">{t.appSource}</option>
						<option value="application_and_microphone">{t.appMicSource}</option>
					{/if}
				</select>
			</label>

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
	.options-popover {
		position: fixed;
		top: 70px;
		right: 24px;
		z-index: 60;
		box-sizing: border-box;
		width: min(360px, calc(100vw - 32px));
		max-height: calc(100dvh - 70px);
		overflow-y: auto;
		overscroll-behavior: contain;
		padding: 14px;
		background: var(--surface);
		color: var(--text);
		border: 1px solid var(--border);
		border-radius: var(--radius-lg, 10px);
		box-shadow:
			0 18px 44px rgb(0 0 0 / 28%),
			0 2px 8px rgb(0 0 0 / 16%);
		font-family: var(--sans);
	}

	.popover-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		margin-bottom: 12px;
	}

	.popover-head h2 {
		margin: 0;
		font-size: 12.5px;
		font-weight: 700;
		letter-spacing: 0.06em;
		line-height: 1.2;
		text-transform: uppercase;
		color: var(--text);
	}

	.close-btn,
	.icon-btn {
		display: grid;
		place-items: center;
		flex: none;
		padding: 0;
		border: 1px solid transparent;
		border-radius: var(--radius-sm, 6px);
		background: transparent;
		color: var(--muted);
		cursor: pointer;
	}

	.close-btn {
		width: 28px;
		height: 28px;
	}

	.close-btn:hover,
	.icon-btn:hover:not(:disabled) {
		color: var(--text);
		background: var(--surface-3);
	}

	.form {
		display: grid;
		gap: 11px;
	}

	.field {
		display: grid;
		gap: 5px;
		min-width: 0;
	}

	.field > span {
		color: var(--muted);
		font-size: 10.5px;
		font-weight: 650;
		letter-spacing: 0.06em;
		line-height: 1.3;
		text-transform: uppercase;
	}

	select,
	.search-box input {
		box-sizing: border-box;
		width: 100%;
		min-height: 34px;
		padding: 6px 9px;
		border: 1px solid var(--border);
		border-radius: var(--radius-sm, 6px);
		background: var(--surface-2);
		color: var(--text);
		font: 400 12.5px var(--sans);
	}

	select {
		padding-right: 30px;
		appearance: none;
		background-image: var(--select-chevron);
		background-repeat: no-repeat;
		background-position: right 9px center;
	}

	select:hover:not(:disabled),
	.search-box input:hover:not(:disabled) {
		border-color: var(--muted);
	}

	select:disabled,
	input:disabled,
	button:disabled {
		opacity: 0.5;
		cursor: not-allowed;
	}

	select:focus-visible,
	input:focus-visible,
	button:focus-visible {
		outline: 2px solid var(--accent-bright);
		outline-offset: 2px;
	}

	.app-box {
		display: grid;
		gap: 9px;
		padding: 9px;
		border: 1px solid var(--border);
		border-radius: var(--radius-md, 8px);
		background: color-mix(in srgb, var(--surface-2) 70%, transparent);
	}

	.app-tools {
		display: flex;
		align-items: center;
		gap: 6px;
	}

	.search-box {
		position: relative;
		display: flex;
		align-items: center;
		flex: 1;
		min-width: 0;
	}

	.search-box :global(svg) {
		position: absolute;
		left: 9px;
		z-index: 1;
		color: var(--muted);
		pointer-events: none;
	}

	.search-box input {
		padding-left: 30px;
	}

	.search-box input::-webkit-search-cancel-button {
		appearance: none;
	}

	.icon-btn {
		width: 34px;
		height: 34px;
		border-color: var(--border);
		background: var(--surface-3);
		color: var(--text);
	}

	.app-field select {
		background-color: var(--surface);
	}

	.check {
		display: flex;
		align-items: center;
		gap: 7px;
		min-width: 0;
		color: var(--muted);
		font-size: 11.5px;
		line-height: 1.35;
		cursor: pointer;
	}

	.check input {
		flex: none;
		width: 14px;
		height: 14px;
		margin: 0;
		accent-color: var(--accent);
	}

	.check input:disabled {
		cursor: not-allowed;
	}

	.hint {
		margin: 0;
		color: var(--muted);
		font-size: 10.8px;
		line-height: 1.45;
	}

	.gain-row {
		display: flex;
		align-items: center;
		gap: 9px;
		min-width: 0;
	}

	.gain-row input[type='range'] {
		flex: 1;
		min-width: 0;
		height: 22px;
		margin: 0;
		accent-color: var(--accent);
	}

	.gain-row b {
		min-width: 34px;
		color: var(--accent-bright);
		font: 600 11.5px var(--mono);
		text-align: right;
	}

	.custom {
		display: grid;
		gap: 9px;
		padding-top: 11px;
		border-top: 1px solid var(--border);
	}

	.custom :global(label) {
		display: grid;
		gap: 5px;
		min-width: 0;
		color: var(--muted);
		font: 650 10.5px var(--sans);
		letter-spacing: 0.06em;
		line-height: 1.3;
		text-transform: uppercase;
	}

	.custom :global(input:not([type='checkbox']):not([type='range'])),
	.custom :global(select) {
		box-sizing: border-box;
		width: 100%;
		min-height: 34px;
		padding: 6px 9px;
		border: 1px solid var(--border);
		border-radius: var(--radius-sm, 6px);
		background: var(--surface-2);
		color: var(--text);
		font: 400 12.5px var(--sans);
		letter-spacing: normal;
		text-transform: none;
	}

	.custom :global(button:not(.close-btn):not(.icon-btn)) {
		min-height: 32px;
		padding: 5px 10px;
		border: 1px solid var(--border);
		border-radius: var(--radius-sm, 6px);
		background: var(--surface-3);
		color: var(--text);
		font: 500 12px var(--sans);
		cursor: pointer;
	}

	.custom :global(details),
	.custom :global(p) {
		margin: 0;
		color: var(--muted);
		font-size: 11px;
		line-height: 1.45;
	}

	.custom :global(summary) {
		cursor: pointer;
	}

	.custom :global(summary:focus-visible) {
		outline: 2px solid var(--accent-bright);
		outline-offset: 2px;
	}
</style>