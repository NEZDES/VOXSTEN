<script lang="ts">
	import Icon from './Icon.svelte';
	let { audio, locale, currentTime = 0, paused = true, duration = 0 }: { audio?: HTMLAudioElement; locale: 'ru' | 'en'; currentTime?: number; paused?: boolean; duration?: number } = $props();
	let rate = $state(1);
	let failure = $state('');
	let muted = $state(false);
	let actualDuration = $state(0);
	const tr = (ru: string, en: string) => locale === 'ru' ? ru : en;
	let total = $derived(actualDuration > 0 ? actualDuration : duration);
	$effect(() => {
		if (!audio) return;
		const el = audio;
		const update = () => { actualDuration = Number.isFinite(el.duration) ? el.duration : 0; };
		el.addEventListener('loadedmetadata', update); el.addEventListener('durationchange', update); update();
		rate = el.playbackRate; muted = el.muted; failure = '';
		return () => { el.removeEventListener('loadedmetadata', update); el.removeEventListener('durationchange', update); };
	});
	function clock(seconds: number) { const n = Math.max(0, Math.floor(seconds || 0)); return `${Math.floor(n / 60).toString().padStart(2, '0')}:${(n % 60).toString().padStart(2, '0')}`; }
	async function toggle() { if (!audio) return; failure = ''; if (!audio.paused) { audio.pause(); return; } try { await audio.play(); } catch { failure = tr('Не удалось воспроизвести аудио.', 'Audio could not be played.'); } }
	function seek(value: number) { if (audio && Number.isFinite(value)) audio.currentTime = Math.max(0, Math.min(total || Infinity, value)); }
	function cycleRate() { const rates = [1, 1.25, 1.5, 1.75, 2, .75]; rate = rates[(rates.indexOf(rate) + 1) % rates.length]; if (audio) audio.playbackRate = rate; }
</script>
<div class="document-player" role="group" aria-label={tr('Аудиоплеер', 'Audio player')}>
	<button class="play-control" aria-label={paused ? tr('Воспроизвести', 'Play') : tr('Пауза', 'Pause')} disabled={!audio} onclick={() => void toggle()}><Icon name={paused ? 'play' : 'pause'} size={19}/></button>
	<button class="skip-control" aria-label={tr('Назад на 10 секунд', 'Back 10 seconds')} disabled={!audio} onclick={() => seek(currentTime - 10)}><Icon name="skip-back" size={17}/></button>
	<time class="elapsed">{clock(currentTime)}</time><input class="seek-slider" type="range" min="0" max={total || 1} step="0.1" value={Math.min(currentTime, total || 1)} disabled={!audio || total <= 0} oninput={(event) => seek(Number(event.currentTarget.value))} aria-label={tr('Позиция воспроизведения', 'Playback position')} style={`--played:${total ? currentTime / total * 100 : 0}%`}/><time class="total">{clock(total)}</time>
	<button class="speed-control" aria-label={tr('Скорость воспроизведения', 'Playback speed')} title={tr('Скорость воспроизведения', 'Playback speed')} disabled={!audio} onclick={cycleRate}>{rate}×</button><button class="volume-control" aria-label={muted ? tr('Включить звук', 'Unmute') : tr('Выключить звук', 'Mute')} aria-pressed={muted} disabled={!audio} onclick={() => { muted = !muted; if (audio) audio.muted = muted; }}><Icon name="volume" size={17}/>{#if muted}<span class="mute-slash"></span>{/if}</button>
</div>
{#if failure}<p class="player-error" role="alert">{failure}</p>{/if}
<style>
.document-player{width:100%;display:flex;align-items:center;gap:10px;padding:10px 14px;min-height:64px;background:var(--surface-2);border:1px solid var(--border);border-radius:8px}.document-player button{display:inline-flex;align-items:center;justify-content:center;flex:none;position:relative;width:36px;height:38px;background:transparent;border:1px solid transparent;border-radius:6px;color:var(--muted);padding:0;cursor:pointer;transition:background 120ms,border-color 120ms,color 120ms}.document-player button:hover:not(:disabled){background:var(--surface-3);border-color:var(--border);color:var(--text)}.document-player button:disabled{opacity:.45;cursor:not-allowed}.document-player button.play-control{width:40px;height:40px;background:var(--accent-soft);border-color:var(--accent-border,var(--border));color:var(--accent-bright)}.document-player button.play-control:hover:not(:disabled){background:var(--accent);border-color:var(--accent);color:#fff}.document-player time{font:500 12px/1.5 var(--mono);font-variant-numeric:tabular-nums;color:var(--muted);letter-spacing:.01em}.document-player .elapsed{color:var(--text)}.document-player .seek-slider{appearance:none;min-width:30px;flex:1;height:20px;padding:8px 0;border:0;border-radius:4px;background:linear-gradient(to right,var(--accent-bright) var(--played),var(--border) var(--played));background-clip:content-box;cursor:pointer;accent-color:var(--accent-bright)}.seek-slider::-webkit-slider-thumb{appearance:none;width:14px;height:14px;border-radius:50%;background:var(--accent-bright);border:2px solid var(--surface-2);box-shadow:0 0 0 1px var(--accent-bright)}.seek-slider::-moz-range-thumb{width:12px;height:12px;border:0;border-radius:50%;background:var(--accent-bright)}.seek-slider:focus-visible{outline:2px solid var(--accent-bright);outline-offset:2px}.document-player .speed-control{width:46px;font-size:12px;font-variant-numeric:tabular-nums;border-left:1px solid var(--border);border-radius:0}.mute-slash{position:absolute;height:20px;width:1px;background:var(--danger);transform:rotate(45deg)}.player-error{font-size:12px;color:var(--danger)}@media(max-width:600px){.document-player{gap:6px;padding:7px 10px;min-height:60px}.document-player .skip-control,.document-player .volume-control{display:none}.document-player button{width:40px;height:40px;min-width:40px;min-height:40px}.document-player button.play-control{width:42px;height:42px}.document-player time{font-size:12px}.document-player .speed-control{width:42px;font-size:12px}}
</style>
