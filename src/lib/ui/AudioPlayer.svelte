<script lang="ts">
	import Icon from './Icon.svelte';
	let { audio, locale, currentTime = 0, paused = true, duration = 0 }: { audio?: HTMLAudioElement; locale: 'ru' | 'en'; currentTime?: number; paused?: boolean; duration?: number } = $props();
	let rate = $state(1);
	let volume = $state(1);
	let muted = $state(false);
	let failure = $state('');
	let actualDuration = $state(0);
	const tr = (ru: string, en: string) => locale === 'ru' ? ru : en;
	let total = $derived(actualDuration > 0 ? actualDuration : duration);
	let progress = $derived(total > 0 ? Math.min(100, Math.max(0, currentTime / total * 100)) : 0);
	let level = $derived(muted ? 0 : Math.round(volume * 100));
	$effect(() => {
		if (!audio) return;
		const el = audio;
		const update = () => {
			actualDuration = Number.isFinite(el.duration) ? el.duration : 0;
			rate = el.playbackRate;
			volume = Number.isFinite(el.volume) ? el.volume : 1;
			muted = el.muted;
		};
		el.addEventListener('loadedmetadata', update);
		el.addEventListener('durationchange', update);
		el.addEventListener('ratechange', update);
		el.addEventListener('volumechange', update);
		update();
		return () => {
			el.removeEventListener('loadedmetadata', update);
			el.removeEventListener('durationchange', update);
			el.removeEventListener('ratechange', update);
			el.removeEventListener('volumechange', update);
		};
	});
	function clock(seconds: number) {
		const n = Math.max(0, Math.floor(Number.isFinite(seconds) ? seconds : 0));
		const h = Math.floor(n / 3600);
		const m = Math.floor((n % 3600) / 60);
		const s = n % 60;
		const mm = m.toString().padStart(2, '0');
		return h > 0 ? `${h}:${mm}:${s.toString().padStart(2, '0')}` : `${mm}:${s.toString().padStart(2, '0')}`;
	}
	async function toggle() {
		if (!audio) return;
		failure = '';
		if (!audio.paused) { audio.pause(); return; }
		try { await audio.play(); } catch { failure = tr('Не удалось воспроизвести аудио.', 'Audio could not be played.'); }
	}
	function seek(value: number) {
		if (!audio || !Number.isFinite(value)) return;
		audio.currentTime = Math.max(0, Math.min(total > 0 ? total : value, value));
	}
	function jump(delta: number) {
		seek((audio ? audio.currentTime : currentTime) + delta);
	}
	function cycleRate() {
		const rates = [1, 1.25, 1.5, 1.75, 2, .75];
		rate = rates[(rates.indexOf(rate) + 1) % rates.length];
		if (audio) audio.playbackRate = rate;
	}
	function changeVolume(value: number) {
		if (!audio || !Number.isFinite(value)) return;
		volume = Math.max(0, Math.min(1, value / 100));
		audio.volume = volume;
		if (volume > 0 && audio.muted) audio.muted = false;
	}
	function toggleMute() {
		if (!audio) return;
		audio.muted = !audio.muted;
		muted = audio.muted;
	}
</script>

<div class="transport" role="group" aria-label={tr('Аудиоплеер', 'Audio player')}>
	<div class="deck">
		<div class="readout">
			<time class="elapsed">{clock(currentTime)}</time>
			<span class="total">/ {total > 0 ? clock(total) : '--:--'}</span>
			<span class="remaining">{total > 0 ? `-${clock(Math.max(0, total - currentTime))}` : '--:--'}</span>
		</div>
		<div class="track">
			<input
				class="seek"
				type="range"
				min="0"
				max={total || 1}
				step="0.1"
				value={Math.min(currentTime, total || 1)}
				disabled={!audio || total <= 0}
				oninput={(event) => seek(Number(event.currentTarget.value))}
				aria-label={tr('Позиция воспроизведения', 'Playback position')}
				aria-valuetext={`${clock(currentTime)} / ${total > 0 ? clock(total) : '--:--'}`}
				style={`--played:${progress}%`}
			/>
		</div>
	</div>

	<div class="keys">
		<button class="skip" type="button" aria-label={tr('Назад на 10 секунд', 'Back 10 seconds')} title={tr('Назад на 10 секунд', 'Back 10 seconds')} disabled={!audio} onclick={() => jump(-10)}>
			<Icon name="skip-back" size={16}/>
		</button>
		<button class="play" type="button" aria-label={paused ? tr('Воспроизвести', 'Play') : tr('Пауза', 'Pause')} title={paused ? tr('Воспроизвести', 'Play') : tr('Пауза', 'Pause')} disabled={!audio} onclick={() => void toggle()}>
			<Icon name={paused ? 'play' : 'pause'} size={17}/>
		</button>
		<button class="skip" type="button" aria-label={tr('Вперёд на 10 секунд', 'Forward 10 seconds')} title={tr('Вперёд на 10 секунд', 'Forward 10 seconds')} disabled={!audio} onclick={() => jump(10)}>
			<Icon name="skip-forward" size={16}/>
		</button>
		<button class="rate" type="button" aria-label={tr('Скорость воспроизведения', 'Playback speed')} title={tr('Скорость: нажмите, чтобы изменить', 'Speed: click to cycle')} disabled={!audio} onclick={cycleRate}>{rate}×</button>
		<div class="gain">
			<button class="mute" type="button" aria-label={muted ? tr('Включить звук', 'Unmute') : tr('Выключить звук', 'Mute')} title={muted ? tr('Включить звук', 'Unmute') : tr('Выключить звук', 'Mute')} aria-pressed={muted} disabled={!audio} onclick={toggleMute}>
				<Icon name="volume" size={15}/>
				{#if muted || volume === 0}<span class="mute-slash" aria-hidden="true"></span>{/if}
			</button>
			<input
				class="volume"
				type="range"
				min="0"
				max="100"
				step="1"
				value={level}
				disabled={!audio}
				oninput={(event) => changeVolume(Number(event.currentTarget.value))}
				aria-label={tr('Громкость', 'Volume')}
				aria-valuetext={`${level}%`}
				style={`--level:${level}%`}
			/>
		</div>
	</div>
</div>
{#if failure}<p class="player-error" role="alert">{failure}</p>{/if}

<style>
	.transport {
		width: 100%;
		display: flex;
		flex-wrap: wrap;
		align-items: stretch;
		gap: var(--ui-space-1);
		min-width: 0;
		padding: var(--ui-space-1);
		background: var(--surface, #202020);
		border: 1px solid var(--border, #3b3b3b);
		border-radius: var(--radius-md, 5px);
		box-shadow: inset 0 1px 0 var(--hairline, rgb(255 255 255 / 9%));
	}
	.deck {
		flex: 1 1 15rem;
		min-width: 0;
		display: grid;
		gap: var(--ui-space-1);
		padding: var(--ui-space-1) var(--ui-space-2) var(--ui-space-2);
		background: var(--display-bg, #101010);
		border: 1px solid var(--display-border, #3b3b3b);
		border-radius: var(--radius-sm, 3px);
		color: var(--display-text, #ededed);
	}
	.readout {
		display: flex;
		align-items: baseline;
		gap: 6px;
		min-width: 0;
		font-family: var(--mono, Consolas, monospace);
		font-variant-numeric: tabular-nums;
	}
	.elapsed {
		color: var(--display-text, #ededed);
		font: 600 calc(var(--ui-font-base) * 0.95)/1.15 var(--mono, Consolas, monospace);
		letter-spacing: 0.01em;
	}
	.total {
		color: var(--display-muted, #a8a8a8);
		font: 500 var(--ui-font-xs)/1.3 var(--mono, Consolas, monospace);
	}
	.remaining {
		margin-left: auto;
		color: var(--display-muted, #a8a8a8);
		font: 500 var(--ui-font-xs)/1.3 var(--mono, Consolas, monospace);
		white-space: nowrap;
	}
	.track { display: flex; min-width: 0; align-items: center; }
	.seek {
		appearance: none;
		width: 100%;
		height: 18px;
		margin: 0;
		padding: 0;
		background: transparent;
		cursor: pointer;
	}
	.seek::-webkit-slider-runnable-track {
		height: 4px;
		border-radius: 1px;
		background: linear-gradient(90deg, var(--accent-bright, #e9afbf) 0 var(--played), var(--display-border, #3b3b3b) var(--played) 100%);
		box-shadow: inset 0 1px 0 rgb(0 0 0 / 35%);
	}
	.seek::-webkit-slider-thumb {
		appearance: none;
		width: 9px;
		height: 16px;
		margin-top: -6px;
		border: 1px solid var(--display-bg, #101010);
		border-radius: 2px;
		background: var(--display-text, #ededed);
	}
	.seek::-moz-range-track {
		height: 4px;
		border-radius: 1px;
		background: linear-gradient(90deg, var(--accent-bright, #e9afbf) 0 var(--played), var(--display-border, #3b3b3b) var(--played) 100%);
	}
	.seek::-moz-range-thumb {
		width: 7px;
		height: 14px;
		border: 1px solid var(--display-bg, #101010);
		border-radius: 2px;
		background: var(--display-text, #ededed);
	}
	.seek:disabled { cursor: not-allowed; opacity: 0.55; }
	.seek:focus-visible { outline: 2px solid var(--accent-bright, #e9afbf); outline-offset: 3px; }

	.keys {
		display: flex;
		align-items: center;
		gap: 3px;
		flex: 0 1 auto;
		min-width: 0;
	}
	.keys :global(svg) { width: var(--ui-icon); height: var(--ui-icon); }
	.keys button {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		flex: none;
		position: relative;
		width: var(--ui-icon-btn);
		height: var(--ui-icon-btn);
		padding: 0;
		border: 1px solid transparent;
		border-radius: var(--radius-sm, 3px);
		background: transparent;
		color: var(--muted, #b0b0b0);
		cursor: pointer;
		transition: background 120ms ease, border-color 120ms ease, color 120ms ease;
	}
	.keys button:hover:not(:disabled) {
		background: var(--surface-hover, #2a2a2a);
		border-color: var(--border, #3b3b3b);
		color: var(--text, #ededed);
	}
	.keys button:disabled { opacity: 0.4; cursor: not-allowed; }
	.keys button:focus-visible { outline: 2px solid var(--focus, #e9afbf); outline-offset: 1px; }
	.keys .play {
		background: var(--accent, #8f2445);
		border-color: var(--accent, #8f2445);
		color: var(--on-accent, #fff);
	}
	.keys .play:hover:not(:disabled) {
		background: var(--accent-hover, #a83054);
		border-color: var(--accent-hover, #a83054);
		color: var(--on-accent, #fff);
	}
	.keys .rate {
		width: calc(var(--ui-icon-btn) * 1.2);
		border-color: var(--border, #3b3b3b);
		background: var(--surface-2, #191919);
		color: var(--text, #ededed);
		font: 600 var(--ui-font-xs)/1 var(--mono, Consolas, monospace);
		font-variant-numeric: tabular-nums;
	}
	.gain {
		display: flex;
		align-items: center;
		gap: 1px;
		flex: 0 1 8.5rem;
		min-width: 6rem;
		height: var(--ui-control);
		padding: 0 4px 0 1px;
		border: 1px solid var(--border, #3b3b3b);
		border-radius: var(--radius-sm, 3px);
		background: var(--surface-2, #191919);
	}
	.gain .mute { width: calc(var(--ui-icon) * 1.55); height: calc(var(--ui-control-sm) - 2px); }
	.mute-slash {
		position: absolute;
		width: 16px;
		height: 1.5px;
		background: currentColor;
		transform: rotate(-45deg);
	}
	.volume {
		appearance: none;
		flex: 1 1 auto;
		min-width: 2.5rem;
		height: 18px;
		margin: 0;
		padding: 0;
		background: transparent;
		cursor: pointer;
	}
	.volume::-webkit-slider-runnable-track {
		height: 3px;
		border-radius: 1px;
		background: linear-gradient(90deg, var(--text, #ededed) 0 var(--level), var(--border, #3b3b3b) var(--level) 100%);
	}
	.volume::-webkit-slider-thumb {
		appearance: none;
		width: 8px;
		height: 14px;
		margin-top: -5.5px;
		border: 1px solid var(--surface-2, #191919);
		border-radius: 2px;
		background: var(--text, #ededed);
	}
	.volume::-moz-range-track {
		height: 3px;
		border-radius: 1px;
		background: linear-gradient(90deg, var(--text, #ededed) 0 var(--level), var(--border, #3b3b3b) var(--level) 100%);
	}
	.volume::-moz-range-thumb {
		width: 6px;
		height: 12px;
		border: 1px solid var(--surface-2, #191919);
		border-radius: 2px;
		background: var(--text, #ededed);
	}
	.volume:disabled { opacity: 0.45; cursor: not-allowed; }
	.volume:focus-visible { outline: 2px solid var(--focus, #e9afbf); outline-offset: 2px; }
	.player-error {
		margin: 4px 0 0;
		padding: 5px 9px;
		border-left: 2px solid var(--accent, #8f2445);
		border-radius: 0 var(--radius-sm, 3px) var(--radius-sm, 3px) 0;
		background: var(--accent-soft, rgb(143 36 69 / 15%));
		color: var(--accent-bright, #e9afbf);
		font: var(--ui-font-sm)/1.45 var(--sans, 'Segoe UI', sans-serif);
	}
	@media (max-width: 600px) {
		.transport { gap: var(--ui-space-1); }
		.deck { flex-basis: 100%; }
		.keys { flex: 1 1 100%; }
		.gain { flex: 1 1 auto; min-width: 0; }
		.keys .rate { width: calc(var(--ui-icon-btn) * 1.15); }
	}
	@media (max-width: 380px) {
		.elapsed { font-size: var(--ui-font-base); }
		.remaining { display: none; }
		.gain { min-width: 5rem; }
	}
	@media (prefers-reduced-motion: reduce) {
		.keys button { transition: none; }
	}
</style>