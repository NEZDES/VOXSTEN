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
		return `${h > 0 ? `${h}:` : ''}${mm}:${String(s).padStart(2, '0')}`;
	}

	function level(value: number): number {
		return Math.min(1, Math.max(0, Number.isFinite(value) ? value : 0));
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
</script>

<section
	class="capture-bar"
	data-testid="capture-bar"
	data-state={state}
	data-ready={ready ? 'true' : 'false'}
	aria-label={t('Панель записи', 'Recording toolbar')}
>
	<div class="bar-inner">
		<div class="status">
			<span class="dot" aria-hidden="true"></span>
			<span class="status-text" role="status">{statusLabel}</span>
			{#if state === 'idle'}
				<span class="source" title={sourceLabel}>
					<Icon name="waveform" size={13} />
					<span class="source-text">{sourceLabel}</span>
				</span>
			{:else}
				<time class="timer" aria-label={`${t('Прошло', 'Elapsed')} ${timerText}`}>{timerText}</time>
			{/if}
		</div>

		{#if state !== 'idle' && (showMicrophone || showSystem)}
			<div class="meters">
				{#if showMicrophone}
					<div
						class="meter meter--mic"
						role="meter"
						aria-label={t('Уровень микрофона', 'Microphone level')}
						aria-valuemin="0"
						aria-valuemax="100"
						aria-valuenow={Math.round(level(micLevel) * 100)}
					>
						<span class="meter-label" aria-hidden="true">{t('Мик', 'Mic')}</span>
						<span class="meter-track" aria-hidden="true">
							<i class="meter-fill" style={`--level:${level(micLevel)}`}></i>
						</span>
					</div>
				{/if}
				{#if showSystem}
					<div
						class="meter meter--system"
						role="meter"
						aria-label={t('Уровень системы', 'System level')}
						aria-valuemin="0"
						aria-valuemax="100"
						aria-valuenow={Math.round(level(systemLevel) * 100)}
					>
						<span class="meter-label" aria-hidden="true">{t('Сист', 'Sys')}</span>
						<span class="meter-track" aria-hidden="true">
							<i class="meter-fill" style={`--level:${level(systemLevel)}`}></i>
						</span>
					</div>
				{/if}
			</div>
		{/if}

		<div class="actions">
			{#if state === 'idle'}
				<button
					type="button"
					class="btn primary"
					onclick={onrecord}
					disabled={!ready || busy || finalizing}
				>
					<Icon name="record" size={14} />
					<span>{t('Записать', 'Record')}</span>
				</button>
			{:else}
				<button
					type="button"
					class="icon-btn"
					onclick={onpause}
					disabled={busy || finalizing}
					aria-label={pauseLabel}
					title={pauseLabel}
				>
					<Icon name={paused ? 'play' : 'pause'} size={15} />
				</button>
				<button
					type="button"
					class="icon-btn stop"
					onclick={onstop}
					disabled={busy || finalizing}
					aria-label={stopLabel}
					title={stopLabel}
				>
					<Icon name="stop" size={14} />
				</button>
				<button
					type="button"
					class="btn ghost transcript"
					onclick={onopen}
					disabled={!hasSession || busy}
					aria-label={openLabel}
					title={openLabel}
				>
					<Icon name="file" size={14} />
					<span class="btn-label">{openLabel}</span>
				</button>
			{/if}
			<button
				type="button"
				class="icon-btn quiet options"
				data-capture-options-trigger="true"
				aria-expanded={optionsOpen}
				aria-controls="recording-options-popover"
				aria-label={optionsLabel}
				title={optionsLabel}
				onclick={onoptions}
				disabled={recording || finalizing || busy}
			>
				<Icon name="settings" size={16} />
			</button>
		</div>
	</div>
</section>

<style>
	.capture-bar {
		display: flex;
		align-items: center;
		width: 100%;
		min-width: 0;
		height: 52px;
		min-height: 52px;
		max-height: 52px;
		color: var(--text);
		font-family: var(--sans, inherit);
		box-sizing: border-box;
	}

	.bar-inner {
		display: flex;
		align-items: center;
		flex-wrap: nowrap;
		gap: 12px;
		width: 100%;
		min-width: 0;
		height: 100%;
		overflow: hidden;
	}

	.status {
		display: flex;
		align-items: center;
		gap: 9px;
		min-width: 0;
		flex: 1 1 auto;
	}

	.dot {
		flex: none;
		width: 7px;
		height: 7px;
		border-radius: 50%;
		background: var(--muted);
		box-shadow: 0 0 0 3px color-mix(in srgb, var(--muted) 14%, transparent);
	}

	.capture-bar[data-state='idle'][data-ready='true'] .dot {
		background: var(--accent-bright);
		box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent-bright) 14%, transparent);
	}

	.capture-bar[data-state='recording'] .dot {
		background: var(--accent-bright);
		box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent-bright) 18%, transparent);
		animation: capture-pulse 1.8s ease-in-out infinite;
	}

	.capture-bar[data-state='paused'] .dot {
		background: var(--accent);
		box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 18%, transparent);
	}

	.capture-bar[data-state='finalizing'] .dot {
		background: var(--accent);
		box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 18%, transparent);
		animation: capture-pulse 1.4s ease-in-out infinite;
	}

	.status-text {
		min-width: 0;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		font-size: 12px;
		font-weight: 500;
		line-height: 1.2;
		color: var(--text);
	}

	.capture-bar[data-state='paused'] .status-text {
		color: var(--muted);
	}

	.capture-bar[data-state='finalizing'] .status-text {
		color: var(--accent-bright);
	}

	.source {
		display: inline-flex;
		align-items: center;
		gap: 6px;
		min-width: 0;
		padding-left: 10px;
		border-left: 1px solid var(--border);
		color: var(--muted);
		font-size: 12px;
		line-height: 1.2;
	}

	.source :global(svg) {
		flex: none;
		color: var(--muted);
	}

	.source-text {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.timer {
		flex: none;
		padding: 4px 8px;
		border: 1px solid var(--border);
		border-radius: 6px;
		background: var(--surface-2);
		color: var(--text);
		font-family: var(--mono);
		font-size: 12px;
		font-weight: 500;
		line-height: 1.1;
		font-variant-numeric: tabular-nums;
		letter-spacing: 0.02em;
	}

	.capture-bar[data-state='paused'] .timer {
		color: var(--muted);
	}

	.meters {
		display: flex;
		align-items: center;
		gap: 12px;
		flex: none;
	}

	.meter {
		display: flex;
		align-items: center;
		gap: 6px;
		min-width: 0;
	}

	.meter-label {
		font-size: 9px;
		font-weight: 600;
		line-height: 1;
		letter-spacing: 0.06em;
		text-transform: uppercase;
		color: var(--muted);
	}

	.meter-track {
		display: block;
		width: 56px;
		height: 6px;
		border-radius: 999px;
		background: var(--surface-3);
		box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--border) 65%, transparent);
		overflow: hidden;
	}

	.meter-fill {
		display: block;
		width: 100%;
		height: 100%;
		border-radius: inherit;
		transform: scaleX(var(--level, 0));
		transform-origin: left center;
		background: linear-gradient(90deg, var(--accent), var(--accent-bright));
		transition: transform 90ms linear;
	}

	.meter--system .meter-fill {
		opacity: 0.72;
	}

	.actions {
		display: flex;
		align-items: center;
		gap: 8px;
		flex: none;
		margin-left: auto;
	}

	.btn,
	.icon-btn {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		height: 32px;
		min-height: 32px;
		box-sizing: border-box;
		border: 1px solid var(--border);
		border-radius: 7px;
		background: var(--surface-2);
		color: var(--text);
		font-family: inherit;
		font-size: 12px;
		font-weight: 500;
		line-height: 1;
		white-space: nowrap;
		cursor: pointer;
		box-shadow: none;
		transition:
			background-color 120ms ease,
			border-color 120ms ease,
			color 120ms ease,
			opacity 120ms ease;
	}

	.btn {
		gap: 7px;
		padding: 0 13px;
	}

	.icon-btn {
		width: 32px;
		padding: 0;
	}

	.btn:hover:not(:disabled),
	.icon-btn:hover:not(:disabled) {
		background: var(--surface-3);
	}

	.btn.primary {
		border-color: var(--accent);
		background: var(--accent);
		color: #fff;
	}

	.btn.primary:hover:not(:disabled) {
		filter: brightness(1.12);
	}

	.btn.ghost {
		border-color: transparent;
		background: transparent;
		color: var(--muted);
	}

	.btn.ghost:hover:not(:disabled) {
		background: var(--surface-2);
		color: var(--text);
	}

	.icon-btn.stop {
		color: var(--accent-bright);
	}

	.icon-btn.quiet {
		border-color: transparent;
		background: transparent;
		color: var(--muted);
	}

	.icon-btn.quiet:hover:not(:disabled) {
		background: var(--surface-2);
		color: var(--text);
	}

	.btn:disabled,
	.icon-btn:disabled {
		opacity: 0.45;
		cursor: not-allowed;
		filter: none;
	}

	.btn:focus-visible,
	.icon-btn:focus-visible {
		outline: 2px solid var(--accent-bright);
		outline-offset: 2px;
	}

	@keyframes capture-pulse {
		0%,
		100% {
			opacity: 1;
		}
		50% {
			opacity: 0.35;
		}
	}

	@media (max-width: 1080px) {
		.source {
			padding-left: 0;
			border-left: 0;
		}

		.source-text {
			display: none;
		}
	}

	@media (max-width: 900px) {
		.bar-inner {
			gap: 9px;
		}

		.meters {
			gap: 9px;
		}

		.meter-track {
			width: 42px;
		}
	}

	@media (max-width: 760px) {
		.meter-label {
			display: none;
		}

		.meter-track {
			width: 36px;
		}

		.transcript .btn-label {
			display: none;
		}

		.transcript {
			width: 32px;
			padding: 0;
		}
	}

	@media (max-width: 560px) {
		.meters {
			display: none;
		}

		.bar-inner {
			gap: 8px;
		}

		.actions {
			gap: 6px;
		}

		.timer {
			padding: 4px 6px;
		}

		.btn {
			padding: 0 10px;
		}
	}

	@media (max-width: 430px) {
		.status-text {
			position: absolute;
			width: 1px;
			height: 1px;
			margin: -1px;
			padding: 0;
			overflow: hidden;
			clip-path: inset(50%);
			white-space: nowrap;
			border: 0;
		}

		.status {
			flex: 0 1 auto;
		}
	}

	@media (prefers-reduced-motion: reduce) {
		.dot {
			animation: none !important;
		}

		.meter-fill,
		.btn,
		.icon-btn {
			transition: none;
		}
	}
</style>
