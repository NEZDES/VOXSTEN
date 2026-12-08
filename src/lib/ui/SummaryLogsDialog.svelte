<script lang="ts">
	import { buildDiagnostics, metricsLines, type SummaryMetrics, type SummaryProfile } from '#lib/summary-profiles.ts';

	let {
		locale = 'ru',
		operation,
		profile,
		metrics,
		logs,
		error,
		reasoning = '',
		onclose
	}: {
		locale: 'ru' | 'en';
		operation: string;
		profile?: SummaryProfile;
		metrics: SummaryMetrics | null;
		logs: Array<{ at: number; text: string }>;
		error?: string;
		reasoning?: string;
		onclose: () => void;
	} = $props();

	const T = (ru: string, en: string) => (locale === 'ru' ? ru : en);
	let copied = $state(false);

	async function copy() {
		const text = buildDiagnostics({ operation, profile, metrics, logs, error });
		try {
			await navigator.clipboard.writeText(text);
			copied = true;
			setTimeout(() => { copied = false; }, 2500);
		} catch {
			copied = false;
		}
	}
</script>

<div class="logs-wrap">
	<button type="button" class="backdrop" aria-label={T('Закрыть журнал', 'Close log')} onclick={onclose}></button>
	<div class="logs" role="dialog" aria-modal="true" aria-label={T('Журнал саммаризации', 'Summarization log')}>
		<header>
			<div>
				<h2>{T('Журнал операции', 'Operation log')}</h2>
				<p class="hint">{T('Этапы и метрики. Расшифровка и ключи сюда не попадают.', 'Stages and metrics. Transcript text and keys never appear here.')}</p>
			</div>
			<button type="button" class="btn" onclick={onclose} aria-label={T('Закрыть', 'Close')}>×</button>
		</header>
		{#if metrics}
			<div class="metrics">
				{#each metricsLines(metrics) as line}<span>{line}</span>{/each}
			</div>
		{/if}
		{#if error}<p class="error" role="alert">{error}</p>{/if}
		<ol class="entries">
			{#each logs as entry, index (index)}
				<li><time>{new Date(entry.at).toLocaleTimeString(locale === 'ru' ? 'ru-RU' : 'en-GB')}</time><span>{entry.text}</span></li>
			{:else}
				<li class="empty">{T('Пока нет событий.', 'No events yet.')}</li>
			{/each}
		</ol>
		{#if reasoning}
			<details><summary>{T('Рассуждения модели — только для этой операции', 'Model reasoning — this operation only')}</summary><p class="hint">{T('Может содержать фрагменты исходного текста. Не сохраняется и не копируется в диагностику.', 'May quote source text. Not persisted or included in copied diagnostics.')}</p><pre>{reasoning}</pre></details>
		{/if}
		<footer>
			<span class="hint">{operation}</span>
			<button type="button" class="btn primary" onclick={copy}>{copied ? T('Скопировано', 'Copied') : T('Копировать диагностику', 'Copy diagnostics')}</button>
		</footer>
	</div>
</div>

<style>
	.logs-wrap { position: fixed; inset: 0; z-index: 120; display: grid; place-items: center; padding: 16px; }
	.backdrop { position: absolute; inset: 0; border: 0; background: rgba(0, 0, 0, 0.55); cursor: pointer; }
	.logs { position: relative; z-index: 1; width: min(620px, 100%); max-height: min(80dvh, 720px); display: grid; grid-template-rows: auto auto minmax(0, 1fr) auto; gap: 12px; padding: 16px; border: 1px solid var(--border); border-radius: 6px; background: var(--surface); color: var(--text); box-shadow: 0 24px 60px rgba(0, 0, 0, 0.45); }
	header { display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; }
	header h2 { margin: 0; font: 600 17px var(--sans, 'Segoe UI', Arial, sans-serif); }
	.hint { margin: 4px 0 0; color: var(--muted); font-size: 12px; line-height: 1.45; }
	.metrics { display: flex; flex-wrap: wrap; gap: 6px; }
	.metrics span { padding: 2px 7px; border: 1px solid var(--border); border-radius: 3px; background: var(--surface-2); font: 500 11px var(--mono, Consolas, monospace); }
	.error { margin: 0; padding: 8px 10px; border-left: 2px solid var(--danger, #DC5866); background: var(--surface-2); color: var(--text); font-size: 12px; overflow-wrap: anywhere; }
	.entries { margin: 0; padding: 0; list-style: none; overflow: auto; display: grid; gap: 4px; align-content: start; }
	.entries li { display: grid; grid-template-columns: 74px minmax(0, 1fr); gap: 8px; padding: 5px 6px; border-bottom: 1px solid var(--border); font: 12px/1.45 var(--mono, Consolas, monospace); overflow-wrap: anywhere; }
	.entries time { color: var(--muted); }
	.entries .empty { display: block; color: var(--muted); }
	pre { max-height: 180px; overflow: auto; white-space: pre-wrap; overflow-wrap: anywhere; font: 12px/1.5 var(--mono, monospace); }
	details summary { cursor: pointer; }
	footer { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
	.btn { min-height: 32px; padding: 6px 12px; border: 1px solid var(--border); border-radius: 3px; background: var(--surface-3); color: var(--text); font: 600 13px var(--sans, 'Segoe UI', Arial, sans-serif); cursor: pointer; }
	.btn.primary { background: var(--accent); border-color: var(--accent); color: #fff; }
	.btn:focus-visible, .backdrop:focus-visible { outline: 2px solid var(--accent-bright); outline-offset: 2px; }
</style>
