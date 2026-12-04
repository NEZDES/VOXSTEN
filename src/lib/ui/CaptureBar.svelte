<script lang="ts">
	import Icon from './Icon.svelte';
	import { modelTitle } from './catalog-copy';
	import { buildComputeStatus, type ComputeStatusInput } from './compute-status';

	type Props = {
		locale: 'ru' | 'en';
		recording: boolean;
		paused: boolean;
		finalizing: boolean;
		busy: boolean;
		elapsedMs: number;
		micLevel: number;
		systemLevel: number;
		showMicrophone: boolean;
		showSystem: boolean;
		sourceLabel: string;
		/** Optional secondary label (selected app name) that never replaces the mode label. */
		sourceDetail?: string;
		/** Visual name of the second channel; aria labels stay system-level for compatibility. */
		systemLabel?: string;
		ready: boolean;
		hasSession: boolean;
		optionsOpen: boolean;
		modelLabel?: string;
		gpuLabel?: string;
		gpuActive?: boolean;
		/**
		 * Live `runtime_telemetry` sample plus policy flags from the parent.
		 * When present it replaces the legacy gpuLabel chip with the honest
		 * status row; without it the legacy chip renders.
		 */
		runtimeStatus?: ComputeStatusInput;
		micRms?: number;
		systemRms?: number;
		onrecord: () => void;
		onpause: () => void;
		onstop: () => void;
		onopen: () => void;
		onoptions: () => void;
	};

	let {
		locale = 'ru',
		recording = false,
		paused = false,
		finalizing = false,
		busy = false,
		elapsedMs = 0,
		micLevel = 0,
		systemLevel = 0,
		showMicrophone = true,
		showSystem = true,
		sourceLabel = '',
		sourceDetail = '',
		systemLabel = '',
		ready = false,
		hasSession = false,
		optionsOpen = false,
		modelLabel = '', gpuLabel = '', gpuActive = false,
		runtimeStatus,
		micRms, systemRms,
		onrecord = () => {},
		onpause = () => {},
		onstop = () => {},
		onopen = () => {},
		onoptions = () => {}
	}: Props = $props();

	type CaptureState = 'idle' | 'recording' | 'paused' | 'finalizing';

	let state: CaptureState = $derived(
		finalizing ? 'finalizing' : recording ? (paused ? 'paused' : 'recording') : 'idle'
	);

	const t = (ru: string, en: string) => (locale === 'ru' ? ru : en);

	function formatDuration(ms: number): string {
		const seconds = Math.max(0, Math.floor((Number.isFinite(ms) ? ms : 0) / 1000));
		const h = Math.floor(seconds / 3600);
		const m = Math.floor((seconds % 3600) / 60);
		const s = seconds % 60;
		const mm = String(m).padStart(2, '0');
		return `${String(h).padStart(2, '0')}:${mm}:${String(s).padStart(2, '0')}`;
	}



	let timerText = $derived(formatDuration(elapsedMs));

	let statusLabel = $derived(
		state === 'finalizing'
			? t('Завершение…', 'Finishing…')
			: state === 'paused'
				? t('Пауза', 'Paused')
				: state === 'recording'
					? t('Идёт запись', 'Recording')
					: ready
						? t('Готово к записи', 'Ready to record')
						: t('Запись недоступна', 'Recording unavailable')
	);

	let pauseLabel = $derived(paused ? t('Продолжить', 'Resume') : t('Пауза', 'Pause'));
	let stopLabel = $derived(t('Остановить запись', 'Stop recording'));
	let openLabel = $derived(t('К тексту', 'Open transcript'));
	let optionsLabel = $derived(t('Параметры записи', 'Recording options'));
	function db(rms: number) { return rms > 0 && Number.isFinite(rms) ? Math.max(-60, Math.min(0, 20 * Math.log10(rms))) : -60; }
	let tracks = $derived([
		...(showMicrophone ? [{ name: t('Микрофон', 'Microphone'), aria: t('Уровень микрофона', 'Microphone level'), rms: micRms ?? micLevel / 4 }] : []),
		...(showSystem ? [{ name: systemLabel || t('Система', 'System'), aria: t('Уровень системы', 'System level'), rms: systemRms ?? systemLevel / 4 }] : [])
	]);
	let signalActive = $derived(recording && !paused && !finalizing);
	/** Honest last-report status row; null keeps the legacy gpuLabel chip. */
	let status = $derived(runtimeStatus ? buildComputeStatus(runtimeStatus, locale) : null);
	let actualModel = $derived(runtimeStatus?.remote ? null : runtimeStatus?.telemetry?.active_model);
	let hasActualModel = $derived(actualModel && (status?.state === 'running' || status?.state === 'last_run' || status?.state === 'loading') && status?.tone !== 'stale');
</script>

<section
	class="capture-bar"
	data-testid="capture-bar"
	data-state={state}
	data-ready={ready ? 'true' : 'false'}
	aria-label={t('Панель записи', 'Recording toolbar')}
>
	<div class="transport-main">
		<div class="clock">
			<div class="status-line"><span class="status-light" aria-hidden="true"></span><span role="status">{state === 'recording' ? 'REC' : state === 'idle' && ready ? t('Ожидание', 'Standby') : statusLabel}</span></div>
			<time aria-label={`${t('Прошло', 'Elapsed')} ${timerText}`}>{timerText}</time>
		</div>
		<div class="signal-section">
			<div class="signal-source" title={sourceDetail ? `${sourceLabel} · ${sourceDetail}` : sourceLabel}><Icon name="waveform" size={16}/><span>{sourceLabel}</span>{#if sourceDetail}<em>{sourceDetail}</em>{/if}</div>
			<div class="signal-tracks">
				{#each tracks as track (track.aria)}
					<div class="signal-meter" role="meter" aria-label={track.aria} aria-valuemin="-60" aria-valuemax="0" aria-valuenow={signalActive ? Math.round(db(track.rms)) : -60} aria-valuetext={signalActive && track.rms > 0 ? `${Math.round(db(track.rms))} dBFS` : '−∞ dBFS'}>
						<span class="track-name">{track.name}</span>
						<span class="signal-track" aria-hidden="true">{#each Array(24) as _, index}<i class:lit={signalActive && index < Math.round((db(track.rms) + 60) / 60 * 24)} class:warm={index >= 19 && index < 22} class:hot={index >= 22}></i>{/each}</span>
						<span class="decibels" aria-hidden="true">{signalActive && track.rms > 0 ? `${Math.round(db(track.rms))}` : '−∞'} <small>dB</small></span>
					</div>
				{/each}
			</div>
		</div>
		<div class="transport-actions">
			<button type="button" class="transport-btn settings" data-capture-options-trigger="true" aria-expanded={optionsOpen} aria-controls="recording-options-popover" aria-label={optionsLabel} title={optionsLabel} onclick={onoptions} disabled={recording || finalizing || busy}><Icon name="settings" size={17}/></button>
			{#if state === 'idle'}
				<button type="button" class="transport-btn primary record" aria-label={t('Записать', 'Record')} onclick={onrecord} disabled={!ready || busy}><Icon name="record" size={15}/><span>{t('Записать', 'Record')}</span></button>
			{:else}
				<button type="button" class="transport-btn pause" class:pressed={paused} aria-label={pauseLabel} title={pauseLabel} onclick={onpause} disabled={busy || finalizing}><Icon name={paused ? 'play' : 'pause'} size={19}/></button>
				<button type="button" class="transport-btn primary stop" aria-label={stopLabel} title={stopLabel} onclick={onstop} disabled={busy || finalizing}><Icon name="stop" size={15}/><span>{t('Стоп', 'Stop')}</span></button>
			{/if}
		</div>
	</div>
	<div class="engine-strip">

		<span class="model-label" title={`${t('Выбрано', 'Selected')}: ${modelLabel}${hasActualModel ? ` · ${t('Факт', 'Actual')}: ${actualModel}` : ''}`}><span class="model-prefix">{hasActualModel ? status?.state === 'last_run' ? t('Посл.', 'Last') : t('Модель', 'Active') : t('Выбрано', 'Selected')}</span><span class="model-name">{hasActualModel ? modelTitle(actualModel ?? '', locale, actualModel ?? '') : modelLabel || t('Модель не выбрана', 'No model selected')}</span></span>
		<span class="compute-status" data-testid="compute-status" data-tone={status?.tone} title={status?.tooltip}>
			{#if status}
				<span class="chip mode">{status.mode}</span>
				{#if status.hybrid}<span class="chip hybrid">{status.hybrid}</span>{/if}
				{#if status.device}<span class="chip device">{status.device}</span>{/if}
				<span class="chip memory">{status.memory}</span>
				<span class="chip load">{status.load}</span>
				<span class="chip ram">{status.ram}</span>
			{:else}
				<span class="gpu-label" class:accelerated={gpuActive} title={gpuLabel}><i aria-hidden="true"></i>{gpuLabel || 'GPU…'}</span>
			{/if}
		</span>
		{#if state !== 'idle'}<button type="button" class="transcript-link" aria-label={openLabel} onclick={onopen} disabled={!hasSession || busy}><Icon name="file" size={14}/><span>{t('К текущей расшифровке', 'Current transcript')}</span></button>{/if}
	</div>
</section>

<style>
	/* Capture instrument: dark display, grouped keys, graphite chassis.
	   Height contract: fills the shell topbar without hardcoding 112/128 px;
	   the adaptive sibling exposes --ui-capture-height with --capture-height as alias. */
	.capture-bar {
		box-sizing: border-box;
		width: 100%;
		height: 100%;
		max-height: var(--ui-capture-height, var(--capture-height, none));
		min-height: 0;
		max-width: 100%;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 0;
		overflow: hidden;
		background: var(--surface-2);
		border: 1px solid var(--border);
		border-radius: var(--radius-md);
		box-shadow: inset 0 1px 0 rgb(255 255 255 / 4%), 0 1px 2px rgb(0 0 0 / 14%);
		font-family: var(--sans);
	}

	/* Upper assembly: dark display + control bank */
	.transport-main {
		flex: 1 1 auto;
		min-height: 0;
		display: flex;
		align-items: stretch;
		gap: var(--ui-space-2, .625rem);
		padding: var(--ui-space-2, .5rem) var(--ui-space-2, .5rem) var(--ui-space-1, .4375rem);
	}

	.clock {
		position: relative;
		flex: 0 0 auto;
		display: flex;
		flex-direction: column;
		justify-content: center;
		min-width: clamp(8.5rem, 14vw, 11.5rem);
		padding: var(--ui-space-1, .3125rem) var(--ui-space-3, .875rem) var(--ui-space-1, .375rem);
		background: var(--display-bg);
		border: 1px solid var(--display-border);
		border-radius: var(--radius-sm);
		box-shadow: inset 0 0 0 1px rgb(0 0 0 / 35%), inset 0 2px 10px rgb(0 0 0 / 45%);
	}
	.status-line {
		display: flex;
		align-items: center;
		gap: var(--ui-space-1, .4375rem);
		font: 600 var(--ui-font-xs, .625rem)/1.2 var(--mono);
		letter-spacing: .16em;
		text-transform: uppercase;
		color: var(--display-muted);
		white-space: nowrap;
	}
	.status-light { width: clamp(5px, .45vw, 7px); height: clamp(5px, .45vw, 7px); flex: none; border-radius: 50%; background: var(--display-muted); box-shadow: 0 0 0 2px rgb(255 255 255 / 4%); }
	.capture-bar[data-state="recording"] .status-light { background: #d2486d; box-shadow: none; }
	.capture-bar[data-state="recording"] .status-line { color: #e9afbf; }
	.capture-bar[data-state="paused"] .status-light { background: #c9a227; box-shadow: 0 0 0 2px rgb(201 162 39 / 18%); }
	.capture-bar[data-state="finalizing"] .status-light { animation: vx-blink 1s steps(2, end) infinite; }
	@keyframes vx-blink { 50% { opacity: .25; } }
	.clock time {
		display: block;
		margin-top: var(--ui-space-1, .1875rem);
		color: var(--display-text);
		font: 600 var(--ui-font-title, clamp(1.75rem, 2.5vw, 2.25rem))/1 var(--mono);
		letter-spacing: .045em;
		font-variant-numeric: tabular-nums;

	}
	.capture-bar[data-state="idle"] .clock time { color: var(--display-muted); }

	/* Channels: real RMS-derived meters only */
	.signal-section {
		flex: 1 1 auto;
		min-width: 0;
		display: flex;
		flex-direction: column;
		justify-content: center;
		gap: var(--ui-space-1, .375rem);
		padding: var(--ui-space-1, .1875rem) var(--ui-space-1, .125rem);
	}
	.signal-source {
		display: flex;
		align-items: center;
		gap: var(--ui-space-1, .375rem);
		min-width: 0;
		font: 600 var(--ui-font-xs, .625rem)/1.2 var(--sans);
		color: var(--muted);
	}
	.signal-source :global(svg) { flex: none; width: var(--ui-icon, 1rem); height: var(--ui-icon, 1rem); color: var(--accent-bright); }
	.signal-source span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
	.signal-source em { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--text-faint); font: 500 var(--ui-font-xs, .625rem)/1.2 var(--mono); font-style: normal; }
	.signal-source em::before { content: '·'; margin-right: var(--ui-space-1, .3125rem); color: var(--muted-2); }
	.signal-tracks { display: flex; flex-direction: column; gap: var(--ui-space-1, .25rem); }
	.signal-meter {
		display: grid;
		grid-template-columns: minmax(0, 3.875rem) minmax(24px, 1fr) max-content;
		align-items: center;
		gap: var(--ui-space-2, .5rem);
		min-width: 0;
	}
	.track-name { font: 600 var(--ui-font-xs, .5625rem)/1.2 var(--mono); letter-spacing: .05em; text-transform: uppercase; color: var(--muted-2); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
	.signal-track { display: grid; grid-template-columns: repeat(24, minmax(0, 1fr)); gap: 2px; height: clamp(.25rem, .45vw, .5rem); width: 100%; max-width: var(--ui-meter-max, 20rem); min-width: 0; background: var(--display-bg); border: 1px solid var(--display-border); border-radius: 1px; overflow: hidden; }
	.signal-track i { background: var(--display-border); }
	.signal-track i.lit { background: var(--accent); }
	.signal-track i.lit.warm { background: #c9a227; }
	.signal-track i.lit.hot { background: #d2486d; }
	.decibels { font: 600 var(--ui-font-xs, .5625rem)/1 var(--mono); text-align: right; color: var(--display-muted); font-variant-numeric: tabular-nums; }
	.decibels small { color: var(--muted-2); font-size: var(--ui-font-xs, .5rem); }

	/* Key bank: grouped controls */
	.transport-actions { display: flex; align-items: center; gap: var(--ui-space-1, .375rem); flex: none; }
	.transport-btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: var(--ui-space-1, .4375rem);
		height: var(--ui-control, var(--control, 2.375rem));
		box-sizing: border-box;
		padding: 0 var(--ui-space-2, .6875rem);
		border: 1px solid var(--border);
		border-radius: var(--radius-sm);
		background: var(--surface-3);
		color: var(--text);
		font: 600 var(--ui-font-sm, .71875rem)/1 var(--sans);
		white-space: nowrap;
		cursor: pointer;
	}
	.transport-btn :global(svg) { flex: none; width: var(--ui-icon, 1.0625rem); height: var(--ui-icon, 1.0625rem); }
	.transport-btn:hover:not(:disabled) { border-color: var(--accent-border); background: var(--surface-hover); }
	.transport-btn:disabled { opacity: .42; cursor: not-allowed; }
	.transport-btn:focus-visible { outline: 2px solid var(--accent-bright); outline-offset: 2px; }
	.transport-btn.settings { width: var(--ui-control, var(--control, 2.375rem)); padding: 0; color: var(--muted); }
	.transport-btn.settings[aria-expanded="true"] { color: var(--accent-bright); border-color: var(--accent-border); }
	.transport-btn.pause { width: var(--ui-control, var(--control, 2.375rem)); padding: 0; }
	.transport-btn.pause.pressed { color: var(--accent-bright); border-color: var(--accent-border); background: var(--accent-soft); }
	.transport-btn.primary.record { background: var(--accent); border-color: var(--accent); color: var(--on-accent); box-shadow: inset 0 1px 0 rgb(255 255 255 / 12%); }
	.transport-btn.primary.record:hover:not(:disabled) { background: var(--accent-hover); border-color: var(--accent-hover); }
	.transport-btn.primary.record :global(svg) { color: var(--on-accent); }
	/* Separate, prominent Stop */
	.transport-btn.primary.stop { background: var(--surface-2); border-color: var(--accent-border); color: var(--text); box-shadow: inset 0 0 0 1px rgb(143 36 69 / 18%); }
	.transport-btn.primary.stop:hover:not(:disabled) { background: var(--accent); border-color: var(--accent); color: var(--on-accent); }
	.transport-btn.primary.stop :global(svg) { color: var(--accent-bright); }
	.transport-btn.primary.stop:hover:not(:disabled) :global(svg) { color: var(--on-accent); }

	/* Engine strip: real model / GPU labels */
	.engine-strip {
		flex: none;
		display: flex;
		align-items: center;
		gap: var(--ui-space-2, .5rem);
		min-width: 0;
		min-height: var(--ui-space-6, 1.5rem);
		box-sizing: border-box;
		padding: 0 var(--ui-space-2, .625rem);
		background: var(--surface);
		border-top: 1px solid var(--border);
		box-shadow: inset 0 1px 0 rgb(255 255 255 / 3%);
	}
	.model-label, .gpu-label {
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		font: 500 var(--ui-font-xs, .625rem)/1 var(--mono);
		color: var(--muted);
	}
	.model-label { flex: 1 1 auto; display: inline-flex; align-items: center; gap: var(--ui-space-1, .375rem); }
	.model-prefix { flex: none; color: var(--muted-2); font-size: var(--ui-font-xs, .5625rem); letter-spacing: .08em; text-transform: uppercase; }
	.model-name { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
	.gpu-label { flex: 0 0 auto; display: inline-flex; align-items: center; gap: var(--ui-space-1, .375rem); max-width: 42%; }
	.gpu-label i { width: clamp(4px, .4vw, 6px); height: clamp(4px, .4vw, 6px); flex: none; border-radius: 50%; background: var(--muted-2); }
	.gpu-label.accelerated { color: var(--text); }
	.gpu-label.accelerated i { background: var(--accent-bright); }
	/* Honest compute status (replaces the legacy gpuLabel chip when a
	   runtimeStatus snapshot is supplied): last-report provider/device/VRAM
	   plus explicit n/a for load and RAM — no fabricated live values.
	   Chips shrink with ellipsis so the row stays one line on desktop and the
	   transcript link is never pushed out of the shell slot. */
	.compute-status {
		flex: 0 1 auto;
		min-width: 0;
		display: inline-flex;
		align-items: center;
		gap: var(--ui-space-2, .375rem);
		overflow: hidden;
		font: 500 var(--ui-font-xs, .625rem)/1 var(--mono);
		color: var(--muted);
	}
	/* Tone dot only exists when a snapshot status is rendered (legacy chip
	   keeps its own dot). */
	.compute-status[data-tone]::before {
		content: '';
		width: clamp(4px, .4vw, 6px);
		height: clamp(4px, .4vw, 6px);
		flex: none;
		border-radius: 50%;
		background: var(--muted-2);
	}
	.compute-status .chip {
		flex: 0 1 auto;
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.compute-status .chip + .chip::before {
		content: '·';
		margin-right: var(--ui-space-1, .3125rem);
		color: var(--muted-2);
	}
	.compute-status[data-tone='active'] { color: var(--text); }
	.compute-status[data-tone='active']::before { background: var(--accent-bright); }
	.compute-status[data-tone='ready']::before { background: var(--ok); }
	.compute-status[data-tone='fallback'] { color: var(--warn-text); }
	.compute-status[data-tone='fallback']::before { background: var(--warn); }
	.compute-status[data-tone='cpu']::before { background: var(--muted); }
	.compute-status[data-tone='idle']::before { background: var(--muted-2); }
	.compute-status[data-tone='stale'] { color: var(--warn-text); }
	.compute-status[data-tone='stale']::before { background: var(--warn); }
	/* Legacy gpuLabel path keeps its original width cap (was 42% of the strip). */
	.compute-status:not([data-tone]) { max-width: 42%; }
	.compute-status:not([data-tone]) .gpu-label { max-width: 100%; }
	.transcript-link {
		flex: 0 0 auto;
		display: inline-flex;
		align-items: center;
		gap: var(--ui-space-1, .3125rem);
		min-height: calc(var(--ui-control, var(--control, 2.375rem)) * .53);
		padding: 0 var(--ui-space-1, .375rem);
		border: 0;
		border-left: 1px solid var(--border);
		border-radius: 0;
		background: transparent;
		color: var(--muted);
		font: 600 var(--ui-font-xs, .625rem)/1 var(--sans);
		cursor: pointer;
	}
	.transcript-link :global(svg) { width: var(--ui-icon, .875rem); height: var(--ui-icon, .875rem); }
	.transcript-link:hover:not(:disabled) { color: var(--accent-bright); }
	.transcript-link:disabled { opacity: .4; cursor: not-allowed; }
	.transcript-link span { max-width: 8rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

	@media(max-width: 740px) {
		.transport-main { flex-wrap: wrap; gap: var(--ui-space-1, .375rem); align-content: center; padding: var(--ui-space-1, .4375rem); }
		.clock { flex: 1 1 auto; min-width: clamp(8.25rem, 28vw, 9rem); padding: var(--ui-space-1, .25rem) var(--ui-space-2, .625rem) var(--ui-space-1, .3125rem); }
		.clock time { font-size: clamp(1.5rem, 5vw, 1.75rem); }
		.status-line { font-size: var(--ui-font-xs, .5625rem); letter-spacing: .1em; }
		.signal-section { flex: 1 1 100%; order: 3; gap: var(--ui-space-1, .25rem); padding: var(--ui-space-1, .125rem) 0 0; }
		.signal-source { display: none; }
		.signal-meter { grid-template-columns: minmax(0, 3.375rem) minmax(20px, 1fr) max-content; gap: var(--ui-space-1, .375rem); }
		.transport-actions { flex: 0 0 auto; margin-left: auto; }
		.transport-btn { height: var(--ui-control, var(--control, 2.75rem)); padding: 0 var(--ui-space-2, .5625rem); font-size: var(--ui-font-xs, .6875rem); }
		.transport-btn.settings, .transport-btn.pause { width: var(--ui-control, var(--control, 2.75rem)); padding: 0; }
		/* Mobile only: the status row is allowed to wrap to a second line.
		   min-height (not height) keeps the wrapped row from being clipped;
		   if the shell slot clips it, --ui-capture-height needs +1 line here. */
		.engine-strip { min-height: var(--ui-space-6, 1.375rem); height: auto; flex-wrap: wrap; row-gap: var(--ui-space-1, .25rem); gap: var(--ui-space-1, .375rem) var(--ui-space-2, .375rem); padding: var(--ui-space-1, .25rem) var(--ui-space-2, .5rem); }
		.model-label, .gpu-label, .compute-status { font-size: var(--ui-font-xs, .5625rem); }
		.gpu-label { max-width: 38%; }
		.compute-status:not([data-tone]) { max-width: 38%; }
		.compute-status[data-tone] { flex: 1 1 100%; flex-wrap: wrap; overflow: visible; line-height: 1.4; gap: 2px var(--ui-space-2); }
		.compute-status[data-tone] .chip { flex: 0 0 auto; max-width: 100%; }
		.transcript-link span { display: none; }
	}
	@media(max-width: 420px) {
		.transport-main { gap: var(--ui-space-1, .3125rem); padding: var(--ui-space-1, .375rem); }
		.clock { min-width: clamp(7.5rem, 34vw, 8.25rem); padding: var(--ui-space-1, .25rem) var(--ui-space-2, .5rem); }
		.clock time { font-size: clamp(1.5rem, 6.5vw, 1.75rem); }
		.transport-btn { height: var(--ui-control, var(--control, 2.75rem)); padding: 0 var(--ui-space-1, .5rem); }
		.transport-btn.settings, .transport-btn.pause { width: var(--ui-control, var(--control, 2.75rem)); }
		.transport-btn.primary.record span, .transport-btn.primary.stop span { display: none; }
		.transport-btn.primary.record, .transport-btn.primary.stop { width: var(--ui-control, var(--control, 2.75rem)); padding: 0; }
	}
</style>
