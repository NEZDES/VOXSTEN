<script lang="ts">
	import Icon from './Icon.svelte';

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
		ready: boolean;
		hasSession: boolean;
		optionsOpen: boolean;
		modelLabel?: string;
		gpuLabel?: string;
		gpuActive?: boolean;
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
		ready = false,
		hasSession = false,
		optionsOpen = false,
		modelLabel = '', gpuLabel = '', gpuActive = false,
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
		...(showSystem ? [{ name: t('Система', 'System'), aria: t('Уровень системы', 'System level'), rms: systemRms ?? systemLevel / 4 }] : [])
	]);
	let signalActive = $derived(recording && !paused && !finalizing);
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
			<div class="signal-source" title={sourceLabel}><Icon name="waveform" size={16}/><span>{sourceLabel}</span></div>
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
		<span class="model-label" title={modelLabel}>{modelLabel || t('Модель не выбрана', 'No model selected')}</span>
		<span class="gpu-label" class:accelerated={gpuActive} title={gpuLabel}><i aria-hidden="true"></i>{gpuLabel || 'GPU…'}</span>
		{#if state !== 'idle'}<button type="button" class="transcript-link" aria-label={openLabel} onclick={onopen} disabled={!hasSession || busy}><Icon name="file" size={14}/><span>{t('К текущей расшифровке', 'Current transcript')}</span></button>{/if}
	</div>
</section>

<style>
	/* Capture instrument: dark display, grouped keys, graphite chassis.
	   Height contract: parent owns --capture-height (132px / 146px mobile) and topbar space. */
	.capture-bar {
		box-sizing: border-box;
		width: 100%;
		height: 112px;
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
		gap: 10px;
		padding: 8px 8px 7px;
	}

	.clock {
		position: relative;
		flex: 0 0 auto;
		display: flex;
		flex-direction: column;
		justify-content: center;
		min-width: 170px;
		padding: 5px 14px 6px;
		background: var(--display-bg);
		border: 1px solid var(--display-border);
		border-radius: var(--radius-sm);
		box-shadow: inset 0 0 0 1px rgb(0 0 0 / 35%), inset 0 2px 10px rgb(0 0 0 / 45%);
	}
	.status-line {
		display: flex;
		align-items: center;
		gap: 7px;
		font: 600 8.5px/1.2 var(--mono);
		letter-spacing: .16em;
		text-transform: uppercase;
		color: var(--display-muted);
		white-space: nowrap;
	}
	.status-light { width: 6px; height: 6px; flex: none; border-radius: 50%; background: var(--display-muted); box-shadow: 0 0 0 2px rgb(255 255 255 / 4%); }
	.capture-bar[data-state="recording"] .status-light { background: #d2486d; box-shadow: none; }
	.capture-bar[data-state="recording"] .status-line { color: #e9afbf; }
	.capture-bar[data-state="paused"] .status-light { background: #c9a227; box-shadow: 0 0 0 2px rgb(201 162 39 / 18%); }
	.capture-bar[data-state="finalizing"] .status-light { animation: vx-blink 1s steps(2, end) infinite; }
	@keyframes vx-blink { 50% { opacity: .25; } }
	.clock time {
		display: block;
		margin-top: 3px;
		color: var(--display-text);
		font: 600 36px/1 var(--mono);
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
		gap: 6px;
		padding: 3px 2px;
	}
	.signal-source {
		display: flex;
		align-items: center;
		gap: 6px;
		min-width: 0;
		font: 600 10px/1.2 var(--sans);
		color: var(--muted);
	}
	.signal-source :global(svg) { color: var(--accent-bright); }
	.signal-source span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
	.signal-tracks { display: flex; flex-direction: column; gap: 4px; }
	.signal-meter {
		display: grid;
		grid-template-columns: 62px minmax(24px, 1fr) 56px;
		align-items: center;
		gap: 8px;
		min-width: 0;
	}
	.track-name { font: 600 9px/1.2 var(--mono); letter-spacing: .05em; text-transform: uppercase; color: var(--muted-2); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
	.signal-track { display: grid; grid-template-columns: repeat(24, minmax(0, 1fr)); gap: 2px; height: 6px; min-width: 0; background: var(--display-bg); border: 1px solid var(--display-border); border-radius: 1px; overflow: hidden; }
	.signal-track i { background: var(--display-border); }
	.signal-track i.lit { background: var(--accent); }
	.signal-track i.lit.warm { background: #c9a227; }
	.signal-track i.lit.hot { background: #d2486d; }
	.decibels { font: 600 9px/1 var(--mono); text-align: right; color: var(--display-muted); font-variant-numeric: tabular-nums; }
	.decibels small { color: var(--muted-2); font-size: 8px; }

	/* Key bank: grouped controls */
	.transport-actions { display: flex; align-items: center; gap: 6px; flex: none; }
	.transport-btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 7px;
		height: 38px;
		box-sizing: border-box;
		padding: 0 11px;
		border: 1px solid var(--border);
		border-radius: var(--radius-sm);
		background: var(--surface-3);
		color: var(--text);
		font: 600 11.5px/1 var(--sans);
		white-space: nowrap;
		cursor: pointer;
	}
	.transport-btn :global(svg) { flex: none; }
	.transport-btn:hover:not(:disabled) { border-color: var(--accent-border); background: var(--surface-hover); }
	.transport-btn:disabled { opacity: .42; cursor: not-allowed; }
	.transport-btn:focus-visible { outline: 2px solid var(--accent-bright); outline-offset: 2px; }
	.transport-btn.settings { width: 38px; padding: 0; color: var(--muted); }
	.transport-btn.settings[aria-expanded="true"] { color: var(--accent-bright); border-color: var(--accent-border); }
	.transport-btn.pause { width: 38px; padding: 0; }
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
		gap: 8px;
		min-width: 0;
		height: 24px;
		box-sizing: border-box;
		padding: 0 10px;
		background: var(--surface);
		border-top: 1px solid var(--border);
		box-shadow: inset 0 1px 0 rgb(255 255 255 / 3%);
	}
	.model-label, .gpu-label {
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		font: 500 10px/1 var(--mono);
		color: var(--muted);
	}
	.model-label { flex: 1 1 auto; }
	.model-label::before { content: 'ASR'; margin-right: 7px; color: var(--muted-2); font-size: 9px; letter-spacing: .08em; }
	.gpu-label { flex: 0 0 auto; display: inline-flex; align-items: center; gap: 6px; max-width: 42%; }
	.gpu-label i { width: 5px; height: 5px; flex: none; border-radius: 50%; background: var(--muted-2); }
	.gpu-label.accelerated { color: var(--text); }
	.gpu-label.accelerated i { background: var(--accent-bright); }
	.transcript-link {
		flex: 0 0 auto;
		display: inline-flex;
		align-items: center;
		gap: 5px;
		min-height: 20px;
		padding: 0 6px;
		border: 0;
		border-left: 1px solid var(--border);
		border-radius: 0;
		background: transparent;
		color: var(--muted);
		font: 600 10px/1 var(--sans);
		cursor: pointer;
	}
	.transcript-link:hover:not(:disabled) { color: var(--accent-bright); }
	.transcript-link:disabled { opacity: .4; cursor: not-allowed; }
	.transcript-link span { max-width: 130px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

	@media(max-width: 740px) {
		.capture-bar { height: 128px; }
		.transport-main { flex-wrap: wrap; gap: 6px; align-content: center; padding: 7px; }
		.clock { flex: 1 1 auto; min-width: 132px; padding: 4px 10px 5px; }
		.clock time { font-size: 27px; }
		.status-line { font-size: 8px; letter-spacing: .1em; }
		.signal-section { flex: 1 1 100%; order: 3; gap: 4px; padding: 2px 0 0; }
		.signal-source { display: none; }
		.signal-meter { grid-template-columns: 54px minmax(20px, 1fr) 52px; gap: 6px; }
		.transport-actions { flex: 0 0 auto; margin-left: auto; }
		.transport-btn { height: 44px; padding: 0 9px; font-size: 11px; }
		.transport-btn.settings, .transport-btn.pause { width: 44px; padding: 0; }
		.engine-strip { height: 22px; padding: 0 8px; gap: 6px; }
		.model-label, .gpu-label { font-size: 9px; }
		.gpu-label { max-width: 38%; }
		.transcript-link span { display: none; }
	}
	@media(max-width: 420px) {
		.transport-main { gap: 5px; padding: 6px; }
		.clock { min-width: 120px; padding: 4px 8px; }
		.clock time { font-size: 27px; }
		.transport-btn { height: 44px; padding: 0 8px; }
		.transport-btn.settings, .transport-btn.pause { width: 44px; }
		.transport-btn.primary.record span, .transport-btn.primary.stop span { display: none; }
		.transport-btn.primary.record, .transport-btn.primary.stop { width: 44px; padding: 0; }
	}
</style>
