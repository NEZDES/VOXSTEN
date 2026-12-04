<script lang="ts">
	import { onMount } from 'svelte';
	import { invoke } from '@tauri-apps/api/core';
	import { save } from '@tauri-apps/plugin-dialog';
	import { writeTextFile } from '@tauri-apps/plugin-fs';
	import { modelTitle } from './ui/catalog-copy.js';
	import Icon from './ui/Icon.svelte';
	let { id, name, locale, blocked, onclose, onbusy }: {
		id: string;
		name: string;
		locale: 'ru' | 'en';
		blocked: boolean;
		onclose: () => void;
		onbusy: (busy: boolean) => void;
	} = $props();
	const tr = (ru: string, en: string) => locale === 'ru' ? ru : en;
	type Variant = {
		id: string;
		display_name?: string;
		precision: string;
		backend?: string;
		installed: boolean;
	};
	type Run = {
		variant_id: string;
		backend?: string;
		provider?: string;
		device_name?: string;
		fallback_reason?: string | null;
		peak_vram_mb?: number | null;
		gpu_nodes?: number;
		cpu_nodes?: number;
		load_seconds: number;
		process_seconds: number;
		real_time_factor: number | null;
		transcript: string;
		word_error_rate: number | null;
		character_error_rate: number | null;
		scoring_skipped?: boolean;
	};
	type Report = { audio_seconds: number; elapsed_seconds?: number; runs: Run[] };
	let models = $state<Variant[]>([]);
	let selected = $state<string[]>([]);
	let reference = $state('');
	let report = $state<Report | null>(null);
	let error = $state('');
	let loading = $state(true);
	let running = $state(false);
	let cancelling = $state(false);
	let showDiff = $state(false);
	let savingText = $state(false);
	let savedVariant = $state('');

	async function saveResult(result: Run) {
		if (savingText || !result.transcript) return;
		savingText = true;
		savedVariant = '';
		error = '';
		try {
			const stem = name.replace(/\.[^.]+$/, '').replace(/[<>:"/\\|?*]/g, '_');
			const variant = result.variant_id.replace(/[^a-z0-9._-]/gi, '-');
			const path = await save({ defaultPath: `${stem || 'transcript'}-${variant}.txt`, filters: [{ name: tr('Текст', 'Text'), extensions: ['txt'] }] });
			if (!path) return;
			await writeTextFile(path, result.transcript);
			savedVariant = result.variant_id;
		} catch (cause) {
			error = `${tr('Не удалось сохранить текст.', 'Could not save the text.')} ${String(cause)}`;
		} finally { savingText = false; }
	}

	onMount(() => {
		void Promise.allSettled([
			invoke<{ variants: Variant[] }>('list_asr_models'),
			invoke<Report | null>('load_asr_comparison', { id })
		]).then(([catalog, latest]) => {
			if (catalog.status === 'fulfilled') {
				models = catalog.value?.variants?.filter((model) => model.installed) ?? [];
				selected = models.slice(0, 4).map((model) => model.id);
			} else error = String(catalog.reason);
			if (latest.status === 'fulfilled') report = latest.value ?? null;
			else if (!error) error = String(latest.reason);
			loading = false;
		});
	});

	async function run() {
		if (running || blocked || loading || selected.length < 2) return;
		running = true;
		onbusy(true);
		error = '';
		savedVariant = '';
		try {
			report = await invoke<Report>('compare_asr_models', {
				id,
				variants: $state.snapshot(selected),
				referenceText: reference.trim() || null
			});
		} catch (cause) {
			error = cancelling && String(cause).includes('cancelled')
				? tr('Сравнение отменено.', 'Comparison cancelled.')
				: String(cause);
		} finally {
			running = false;
			cancelling = false;
			onbusy(false);
		}
	}

	async function cancel() {
		cancelling = true;
		try {
			await invoke('cancel_asr_comparison', { id });
		} catch (cause) {
			error = String(cause);
			cancelling = false;
		}
	}

	type DiffToken = { word: string; kind: 'same' | 'added' | 'removed' };

	function diffWords(baseText: string, candText: string): DiffToken[] {
		const a = baseText.trim().split(/\s+/).filter(Boolean);
		const b = candText.trim().split(/\s+/).filter(Boolean);
		if (a.length * b.length > 60_000) {
			return b.map((word) => ({ word, kind: 'same' }));
		}
		const dp: number[][] = Array.from({ length: a.length + 1 }, () => Array(b.length + 1).fill(0));
		for (let i = a.length - 1; i >= 0; i--) {
			for (let j = b.length - 1; j >= 0; j--) {
				dp[i][j] = a[i].toLowerCase() === b[j].toLowerCase()
					? dp[i + 1][j + 1] + 1
					: Math.max(dp[i + 1][j], dp[i][j + 1]);
			}
		}
		const out: DiffToken[] = [];
		let i = 0;
		let j = 0;
		while (i < a.length && j < b.length) {
			if (a[i].toLowerCase() === b[j].toLowerCase()) {
				out.push({ word: b[j], kind: 'same' });
				i++;
				j++;
			} else if (dp[i + 1][j] >= dp[i][j + 1]) {
				out.push({ word: a[i], kind: 'removed' });
				i++;
			} else {
				out.push({ word: b[j], kind: 'added' });
				j++;
			}
		}
		while (i < a.length) out.push({ word: a[i++], kind: 'removed' });
		while (j < b.length) out.push({ word: b[j++], kind: 'added' });
		return out;
	}

	function modelLabel(result: Run) {
		const model = models.find((entry) => entry.id === result.variant_id);
		return modelTitle(result.variant_id, locale, model?.display_name ?? '');
	}

	function percent(value: number | null | undefined) {
		return value == null || !Number.isFinite(value) ? '—' : `${(value * 100).toFixed(1)}%`;
	}
	function channelMetrics(result: Run) {
		return [
			{ label: 'WER', value: percent(result.word_error_rate), missing: result.word_error_rate == null },
			{ label: 'CER', value: percent(result.character_error_rate), missing: result.character_error_rate == null },
			{ label: 'RTF', value: result.real_time_factor == null ? '—' : result.real_time_factor.toFixed(2), missing: result.real_time_factor == null },
			{ label: tr('Обработка', 'Processing'), value: `${result.process_seconds.toFixed(2)} s`, missing: false }
		];
	}

	type MatrixRow = { label: string; values: string[]; best: boolean[]; numeric: boolean };

	function buildMatrix(): MatrixRow[] {
		const current = report;
		if (!current?.runs.length) return [];
		const runs = current.runs;
		const numbers = (pick: (result: Run) => number | null | undefined) => runs.map((result) => {
			const value = pick(result);
			return value == null || !Number.isFinite(value) ? null : Number(value);
		});
		const bestFlags = (values: Array<number | null>) => {
			const present = values.filter((value): value is number => value != null);
			if (present.length < 2 || Math.min(...present) === Math.max(...present)) return values.map(() => false);
			const lowest = Math.min(...present);
			return values.map((value) => value != null && value === lowest);
		};
		const seconds = (value: number | null) => value == null ? '—' : `${value.toFixed(2)} s`;
		const percent = (value: number | null) => value == null ? '—' : `${(value * 100).toFixed(1)}%`;
		const wer = numbers((result) => result.word_error_rate);
		const cer = numbers((result) => result.character_error_rate);
		const rtf = numbers((result) => result.real_time_factor);
		const vram = numbers((result) => result.peak_vram_mb);
		return [
			{ label: 'WER', values: wer.map(percent), best: bestFlags(wer), numeric: true },
			{ label: 'CER', values: cer.map(percent), best: bestFlags(cer), numeric: true },
			{ label: tr('Загрузка', 'Load'), values: runs.map((result) => seconds(result.load_seconds)), best: runs.map(() => false), numeric: true },
			{ label: tr('Обработка', 'Processing'), values: runs.map((result) => seconds(result.process_seconds)), best: runs.map(() => false), numeric: true },
			{ label: 'RTF', values: rtf.map((value) => value == null ? '—' : value.toFixed(2)), best: bestFlags(rtf), numeric: true },
			{ label: 'VRAM', values: vram.map((value) => value == null ? '—' : `${Math.round(value)} MB`), best: runs.map(() => false), numeric: true },
			{ label: tr('Устройство', 'Device'), values: runs.map((result) => result.device_name ?? result.provider ?? '—'), best: runs.map(() => false), numeric: false }
		];
	}

	let matrix = $derived(buildMatrix());
	let hasGaps = $derived(matrix.some((row) => row.values.includes('—')));

</script>

<section class="compare" aria-label={tr('Сравнение моделей', 'Compare models')}>
	<header class="bench-head">
		<div class="bench-id">
			<p class="eyebrow">{tr('Стенд распознавания', 'Recognition bench')}</p>
			<h2>{name || tr('Сравнение моделей', 'Model comparison')}</h2>
			<p class="lede">{tr('Одна и та же запись проходит через выбранные модели по очереди. Исходная расшифровка не меняется.', 'The same recording runs through the chosen models one at a time. The original transcript is not changed.')}</p>
		</div>
		<button type="button" class="icon-button" aria-label={tr('Закрыть сравнение', 'Close comparison')} disabled={running} onclick={onclose}>
			<Icon name="x" size={15}/>
		</button>
	</header>

	{#if loading}
		<p class="state" role="status"><span class="pulse" aria-hidden="true"></span>{tr('Проверяю модели…', 'Checking models…')}</p>
	{:else if models.length < 2}
		<div class="notice">
			<p class="notice-title">{tr('Недостаточно установленных моделей', 'Not enough installed models')}</p>
			<p>{tr('Установите минимум две модели (например INT8 и FP32) в настройках. Уже сохранённый результат остаётся доступен.', 'Install at least two models (e.g. INT8 and FP32) in Settings. Saved results remain available.')}</p>
		</div>
	{:else}
		<div class="setup">
			<div class="setup-head">
				<div class="setup-title">
					<p class="eyebrow">{tr('Конфигурация', 'Setup')}</p>
					<h3>{tr('Модели для сравнения', 'Models to compare')}</h3>
				</div>
				<span class="count">{tr(`Выбрано ${selected.length} из ${models.length}`, `${selected.length} of ${models.length} selected`)}</span>
			</div>
			<div class="model-grid" role="group" aria-label={tr('Выбор моделей для сравнения', 'Model selection for comparison')}>
				{#each models as model (model.id)}
					<label class="model-card" class:chosen={selected.includes(model.id)} class:locked={running}>
						<input type="checkbox" bind:group={selected} value={model.id} disabled={running} />
						<span class="model-check" aria-hidden="true">
							<svg viewBox="0 0 12 12" focusable="false"><path d="M2.4 6.3 4.9 8.8 9.6 3.4" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" /></svg>
						</span>
						<span class="model-body">
							<span class="model-name">{modelTitle(model.id, locale, model.display_name ?? model.precision.toUpperCase())}</span>
							<span class="model-meta">
								<span class="tag">{model.precision.toUpperCase()}</span>
								{#if model.backend}<span class="model-backend">{model.backend}</span>{/if}
							</span>
						</span>
					</label>
				{/each}
			</div>
			<p class="hint">{tr('Отметьте минимум две модели. Они обработают одну запись последовательно.', 'Select at least two models. They process one recording sequentially.')}</p>
			<details class="reference">
				<summary>
					<span>{tr('Эталонный текст', 'Reference text')}</span>
					<span class="summary-hint">{tr('необязательно', 'optional')}</span>
					<span class="chev" aria-hidden="true">
						<svg viewBox="0 0 12 12" focusable="false" width="11" height="11"><path d="M4.5 2.5 8 6 4.5 9.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
					</span>
				</summary>
				<div class="reference-body">
					<p class="hint">{tr('Доля ошибок считается только по заданному вами эталону.', 'Error rates are only computed against your reference transcript.')}</p>
					<textarea aria-label={tr('Эталонный текст', 'Reference text')} rows="3" maxlength="6000" bind:value={reference} disabled={running} placeholder={tr('Вставьте точный текст расшифровки…', 'Paste the exact transcript…')}></textarea>
				</div>
			</details>
			<div class="actions">
				<button type="button" class="primary" disabled={running || blocked || selected.length < 2} onclick={() => void run()}>
					<Icon name="play" size={11}/>
					{tr('Начать сравнение', 'Start comparison')}
				</button>
				{#if running}
					<button type="button" class="ghost" disabled={cancelling} onclick={() => void cancel()}>{tr('Отменить', 'Cancel')}</button>
					<span class="status" role="status"><span class="pulse" aria-hidden="true"></span>{cancelling ? tr('Отмена…', 'Cancelling…') : tr('Модели работают по очереди…', 'Running models sequentially…')}</span>
				{:else if blocked}
					<span class="hint blocked-note">{tr('Недоступно, пока идёт запись или загрузка модели.', 'Unavailable while recording or a model is downloading.')}</span>
				{/if}
			</div>
		</div>
	{/if}
	{#if error}<p role="alert" class="err">{error}</p>{/if}

	{#if report}
		<section class="report" aria-label={tr('Результаты сравнения', 'Comparison results')}>
			<div class="report-head">
				<div class="report-copy">
					<p class="eyebrow">{tr('Результаты', 'Results')}</p>
					<h3 class="report-title">{tr('Сравнение расшифровок', 'Transcript comparison')}</h3>
				</div>
				<dl class="report-meta">
					<div><dt>{tr('Аудио', 'Audio')}</dt><dd>{report.audio_seconds.toFixed(2)} s</dd></div>
					{#if report.elapsed_seconds != null}<div><dt>{tr('Весь прогон', 'Total wall time')}</dt><dd>{report.elapsed_seconds.toFixed(2)} s</dd></div>{/if}
				</dl>
			</div>

			{#if report.runs.length >= 2}
				<details class="metric-board" aria-label={tr('Технические метрики', 'Technical metrics')}>
					<summary class="block-head">
						<h4>{tr('Технические метрики', 'Technical metrics')}</h4>
						<span class="block-note">{tr('по столбцам моделей', 'by model column')}</span>
					</summary>
					<div class="matrix-wrap">
						<table class="matrix">
							<caption class="sr-only">{tr('Сводка метрик по моделям', 'Metric summary by model')}</caption>
							<thead>
								<tr>
									<th scope="col">{tr('Метрика', 'Metric')}</th>
									{#each report.runs as run (run.variant_id)}
										<th scope="col"><span class="matrix-model">{modelLabel(run)}</span></th>
									{/each}
								</tr>
							</thead>
							<tbody>
								{#each matrix as row (row.label)}
									<tr>
										<th scope="row">{row.label}</th>
										{#each row.values as value, vi}
											<td class:best={row.best[vi]} class:mono={row.numeric} class:text={!row.numeric}>{value}</td>
										{/each}
									</tr>
								{/each}
							</tbody>
						</table>
					</div>
					<p class="board-foot">
						{tr('Меньше — лучше для WER, CER и RTF.', 'Lower is better for WER, CER and RTF.')}
						{#if hasGaps}{tr(' Прочерк означает, что метрика недоступна.', ' A dash means the metric is unavailable.')}{/if}
					</p>
				</details>
			{/if}

			<div class="results-head">
				<p class="eyebrow">{tr('Расшифровки моделей', 'Model transcripts')}</p>
				{#if report.runs.length >= 2}
					<label class="toggle">
						<input type="checkbox" bind:checked={showDiff} />
						<span class="switch" aria-hidden="true"></span>
						<span>{tr('Подсветить различия', 'Highlight diff')}</span>
					</label>
				{/if}
			</div>
			{#if showDiff && report.runs.length >= 2}
				<p class="legend"><span class="sr-only">{tr('Обозначения различий:', 'Diff legend:')}</span><span><span class="swatch added" aria-hidden="true"></span>{tr('добавлено', 'added')}</span><span><span class="swatch removed" aria-hidden="true"></span>{tr('удалено', 'removed')}</span></p>
			{/if}

			<div class="channels runs" style={`--channels:${report.runs.length}`}>
				{#each report.runs as run, idx (run.variant_id)}
					{@const baseline = report.runs[0]?.transcript ?? ''}
					{@const label = modelLabel(run)}
					<article class="channel run" aria-label={tr(`Результат ${idx + 1}: ${label}`, `Result ${idx + 1}: ${label}`)}>
						<header class="channel-head">
							<span class="run-index" aria-hidden="true">{String(idx + 1).padStart(2, '0')}</span>
							<div class="run-title">
								<h4>{label}</h4>
								<p class="run-sub">{run.variant_id}{run.provider ? ` · ${run.provider}` : ''}{run.device_name ? ` · ${run.device_name}` : ''}</p>
								{#if showDiff && idx === 0 && baseline && report.runs.length >= 2}
									<span class="baseline-tag">{tr('Опорная расшифровка', 'Baseline transcript')}</span>
								{/if}
							</div>
						</header>

						<details class="channel-technical run-details">
							<summary>{tr('Технические метрики', 'Technical metrics')}</summary>
							<div class="channel-metrics">
							{#each channelMetrics(run) as metric (metric.label)}
								<div class="metric">
									<span class="metric-label">{metric.label}</span>
									<strong class="metric-value" class:missing={metric.missing}>{metric.value}</strong>
								</div>
							{/each}
							</div>
						</details>

						<div class="transcript">
							<p class="transcript-label">{tr('Текст', 'Text')}</p>
							{#if showDiff && idx > 0 && baseline && run.transcript}
								<p class="result diff">
									{#each diffWords(baseline, run.transcript) as tok, ti (ti)}
										{#if tok.kind === 'added'}<ins>{tok.word}</ins>{' '}
										{:else if tok.kind === 'removed'}<del>{tok.word}</del>{' '}
										{:else}{tok.word}{' '}
										{/if}
									{/each}
								</p>
							{:else}
								<p class="result" class:empty={!run.transcript}>{run.transcript || tr('Речь не распознана.', 'No speech recognized.')}</p>
							{/if}
						</div>

						{#if run.transcript}
							<div class="run-actions">
								<button type="button" class="ghost small" disabled={savingText} onclick={() => void saveResult(run)}>
									<Icon name="download" size={12}/>
									{tr('Сохранить текст', 'Save text')}
								</button>
								{#if savedVariant === run.variant_id}<span class="saved" role="status">{tr('Текст сохранён', 'Text saved')}</span>{/if}
							</div>
						{/if}

						<details class="run-details">
							<summary>{tr('Сведения об обработке', 'Processing details')}</summary>
							<dl class="detail-grid">
								<div><dt>{tr('Модель', 'Model')}</dt><dd class="mono">{run.variant_id}</dd></div>
								{#if run.provider}<div><dt>{tr('Провайдер', 'Provider')}</dt><dd>{run.provider}</dd></div>{/if}
								{#if run.device_name}<div><dt>{tr('Устройство', 'Device')}</dt><dd>{run.device_name}</dd></div>{/if}
								<div><dt>{tr('Загрузка', 'Load')}</dt><dd class="mono">{run.load_seconds.toFixed(2)} s</dd></div>
								<div><dt>{tr('Обработка', 'Processing')}</dt><dd class="mono">{run.process_seconds.toFixed(2)} s</dd></div>
								<div><dt>RTF</dt><dd class="mono">{run.real_time_factor?.toFixed(2) ?? '—'}</dd></div>
								{#if run.peak_vram_mb != null}<div><dt>{tr('Пиковая VRAM', 'Peak VRAM')}</dt><dd class="mono">{run.peak_vram_mb} MB</dd></div>{/if}
								{#if (run.gpu_nodes ?? 0) > 0}<div><dt>GPU/CPU</dt><dd class="mono">{run.gpu_nodes}/{run.cpu_nodes ?? 0}</dd></div>{/if}
								{#if run.word_error_rate != null && run.character_error_rate != null}
									<div><dt>WER</dt><dd class="mono">{(run.word_error_rate * 100).toFixed(1)}%</dd></div>
									<div><dt>CER</dt><dd class="mono">{(run.character_error_rate * 100).toFixed(1)}%</dd></div>
								{/if}
							</dl>
							{#if run.fallback_reason}<p class="warn">{run.fallback_reason}</p>{/if}
							{#if run.word_error_rate == null && run.scoring_skipped}
								<p class="hint">{tr('WER/CER не рассчитаны: эталон пуст после нормализации или слишком длинный.', 'WER/CER were not computed: the normalized reference is empty or too long.')}</p>
							{/if}
						</details>
					</article>
				{/each}
			</div>
		</section>
	{/if}
</section>

<style>
	.compare {
		--serif: Georgia, "Iowan Old Style", "Times New Roman", serif;
		display: grid;
		gap: 13px;
		min-width: 0;
		padding: clamp(12px, 2vw, 16px);
		border: 1px solid var(--border, #3b3b3b);
		border-radius: var(--radius-md, 5px);
		background: var(--surface, #202020);
		box-shadow: inset 0 1px 0 var(--hairline, rgb(255 255 255 / 9%));
		color: var(--text, #ededed);
		font: 13px/1.5 var(--sans, "Segoe UI", sans-serif);
	}
	.compare * { box-sizing: border-box; }
	.bench-head {
		display: flex;
		align-items: flex-start;
		justify-content: space-between;
		gap: 12px;
		padding-bottom: 11px;
		border-bottom: 1px solid var(--border, #3b3b3b);
	}
	.bench-id { display: grid; gap: 4px; min-width: 0; }
	.eyebrow {
		display: flex;
		align-items: center;
		gap: 6px;
		margin: 0;
		color: var(--muted, #b0b0b0);
		font: 600 10px/1.4 var(--mono, Consolas, monospace);
		letter-spacing: 0.14em;
		text-transform: uppercase;
	}
	.eyebrow::before { content: ""; flex: none; width: 5px; height: 5px; background: var(--accent, #8f2445); }
	h2 {
		margin: 0;
		font: 600 clamp(19px, 2vw, 23px)/1.16 var(--sans, "Segoe UI", sans-serif);
		letter-spacing: -0.02em;
		overflow-wrap: anywhere;
	}
	.lede { margin: 0; max-width: 74ch; color: var(--muted, #b0b0b0); font-size: 12px; line-height: 1.5; }
	.icon-button {
		flex: none;
		display: grid;
		place-items: center;
		width: var(--icon-btn, 36px);
		height: var(--icon-btn, 36px);
		padding: 0;
		border: 1px solid var(--border, #3b3b3b);
		border-radius: var(--radius-sm, 3px);
		background: var(--surface-2, #191919);
		color: var(--muted, #b0b0b0);
		cursor: pointer;
		transition: color 120ms ease, border-color 120ms ease, background 120ms ease;
	}
	.icon-button:not(:disabled):hover { color: var(--text, #ededed); border-color: var(--accent, #8f2445); background: var(--surface-3, #2a2a2a); }
	.icon-button:disabled { opacity: 0.45; cursor: default; }
	button:focus-visible, textarea:focus-visible, summary:focus-visible { outline: 2px solid var(--focus, #e9afbf); outline-offset: 2px; }
	.model-card input:focus-visible + .model-check, .toggle input:focus-visible + .switch { outline: 2px solid var(--focus, #e9afbf); outline-offset: 2px; }
	.state { display: flex; align-items: center; gap: 8px; margin: 2px 0; color: var(--muted, #b0b0b0); font-size: 12px; }
	.pulse { flex: none; width: 5px; height: 5px; background: var(--accent-bright, #e9afbf); animation: pulse 1.4s ease-in-out infinite; }
	@keyframes pulse { 50% { opacity: 0.28; } }
	.notice {
		display: grid;
		gap: 4px;
		max-width: 74ch;
		padding: 10px 12px;
		border: 1px solid var(--border, #3b3b3b);
		border-left: 2px solid var(--accent, #8f2445);
		border-radius: 0 var(--radius-md, 5px) var(--radius-md, 5px) 0;
		background: var(--surface-2, #191919);
	}
	.notice-title { margin: 0; font: 600 12px/1.4 var(--sans, "Segoe UI", sans-serif); color: var(--text, #ededed); }
	.notice p:not(.notice-title) { margin: 0; font-size: 11.5px; line-height: 1.55; color: var(--muted, #b0b0b0); }
	.setup {
		display: grid;
		gap: 8px;
		padding: 10px;
		border: 1px solid var(--border, #3b3b3b);
		border-radius: var(--radius-md, 5px);
		background: var(--surface-2, #191919);
	}
	.setup-head { display: flex; align-items: baseline; justify-content: space-between; flex-wrap: wrap; gap: 4px 12px; }
	.setup-title { display: grid; gap: 3px; min-width: 0; }
	.setup-title h3 { margin: 0; font: 600 12px/1.4 var(--sans, "Segoe UI", sans-serif); letter-spacing: 0.01em; color: var(--text, #ededed); }
	.count { color: var(--muted, #b0b0b0); font: 500 10px var(--mono, Consolas, monospace); font-variant-numeric: tabular-nums; letter-spacing: 0.06em; text-transform: uppercase; }
	.hint { margin: 0; color: var(--muted, #b0b0b0); font-size: 11px; line-height: 1.5; }
	.model-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 9.5rem), 1fr)); gap: 5px; }
	.model-card {
		position: relative;
		display: grid;
		grid-template-columns: 16px minmax(0, 1fr);
		align-items: center;
		gap: 8px;
		min-height: 44px;
		padding: 6px 8px;
		border: 1px solid var(--border, #3b3b3b);
		border-radius: var(--radius-sm, 3px);
		background: var(--surface, #202020);
		cursor: pointer;
		transition: border-color 120ms ease, background 120ms ease;
	}
	.model-card:hover:not(.locked) { border-color: var(--accent-border, #82364b); background: var(--surface-3, #2a2a2a); }
	.model-card.chosen { border-color: var(--accent, #8f2445); background: var(--accent-soft, rgb(143 36 69 / 15%)); }
	.model-card.locked { opacity: 0.6; cursor: default; }
	.model-card input { position: absolute; width: 1px; height: 1px; margin: 0; opacity: 0; }
	.model-check {
		display: grid;
		place-items: center;
		width: 16px;
		height: 16px;
		border: 1px solid var(--border, #3b3b3b);
		border-radius: 2px;
		background: var(--surface-2, #191919);
		color: var(--on-accent, #fff);
	}
	.model-check svg { width: 10px; height: 10px; opacity: 0; }
	.model-card.chosen .model-check { background: var(--accent, #8f2445); border-color: var(--accent, #8f2445); }
	.model-card.chosen .model-check svg { opacity: 1; }
	.model-body { display: grid; gap: 1px; min-width: 0; }
	.model-name { color: var(--text, #ededed); font: 600 11.5px/1.35 var(--sans, "Segoe UI", sans-serif); overflow-wrap: anywhere; }
	.model-meta { display: flex; flex-wrap: wrap; align-items: center; gap: 3px 6px; min-width: 0; }
	.tag {
		padding: 0 4px;
		border: 1px solid var(--border, #3b3b3b);
		border-radius: 2px;
		color: var(--muted, #b0b0b0);
		font: 600 8.5px/1.6 var(--mono, Consolas, monospace);
		letter-spacing: 0.08em;
		text-transform: uppercase;
	}
	.model-backend { color: var(--muted, #b0b0b0); font: 500 9.5px/1.4 var(--mono, Consolas, monospace); overflow-wrap: anywhere; }
	.reference { border-top: 1px solid var(--border, #3b3b3b); }
	.reference > summary {
		display: flex;
		align-items: center;
		gap: 7px;
		min-height: 30px;
		padding: 6px 0 0;
		list-style: none;
		cursor: pointer;
		color: var(--text, #ededed);
		font: 600 11.5px var(--sans, "Segoe UI", sans-serif);
	}
	.reference > summary::-webkit-details-marker { display: none; }
	.summary-hint { color: var(--muted, #b0b0b0); font: 500 9px var(--mono, Consolas, monospace); letter-spacing: 0.1em; text-transform: uppercase; }
	.chev { display: grid; place-items: center; margin-left: auto; color: var(--muted, #b0b0b0); transition: transform 120ms ease; }
	.reference[open] .chev { transform: rotate(90deg); }
	.reference-body { display: grid; gap: 6px; padding-top: 6px; }
	textarea {
		width: 100%;
		min-height: 64px;
		padding: 7px 8px;
		resize: vertical;
		border: 1px solid var(--border, #3b3b3b);
		border-radius: var(--radius-sm, 3px);
		background: var(--surface, #202020);
		color: var(--text, #ededed);
		font: 12px/1.55 var(--sans, "Segoe UI", sans-serif);
	}
	textarea::placeholder { color: var(--muted-2, #969696); }
	.actions { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; padding-top: 9px; border-top: 1px solid var(--border, #3b3b3b); }
	.primary, .ghost {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		gap: 6px;
		min-height: var(--control, 36px);
		padding: 0 12px;
		border: 1px solid transparent;
		border-radius: var(--radius-sm, 3px);
		cursor: pointer;
		font: 600 12px var(--sans, "Segoe UI", sans-serif);
		transition: background 120ms ease, border-color 120ms ease, color 120ms ease;
	}
	.primary { background: var(--accent, #8f2445); border-color: var(--accent, #8f2445); color: var(--on-accent, #fff); }
	.primary:not(:disabled):hover { background: var(--accent-hover, #a83054); border-color: var(--accent-hover, #a83054); }
	.ghost { background: transparent; border-color: var(--border, #3b3b3b); color: var(--text, #ededed); }
	.ghost:not(:disabled):hover { border-color: var(--accent, #8f2445); background: var(--surface-3, #2a2a2a); }
	.primary:disabled, .ghost:disabled { opacity: 0.45; cursor: default; }
	.status { display: inline-flex; align-items: center; gap: 6px; color: var(--muted, #b0b0b0); font-size: 11px; }
	.blocked-note { color: var(--warn, #d6a452); }
	.err {
		margin: 0;
		padding: 7px 10px;
		border-left: 2px solid var(--accent, #8f2445);
		border-radius: 0 var(--radius-sm, 3px) var(--radius-sm, 3px) 0;
		background: var(--accent-soft, rgb(143 36 69 / 15%));
		color: var(--accent-bright, #e9afbf);
		font-size: 11.5px;
		line-height: 1.5;
		overflow-wrap: anywhere;
	}
	.report { display: grid; gap: 10px; min-width: 0; padding-top: 11px; border-top: 1px solid var(--border, #3b3b3b); }
	.report-head { display: flex; align-items: flex-end; justify-content: space-between; flex-wrap: wrap; gap: 8px 14px; }
	.report-copy { display: grid; gap: 3px; }
	.report-title { margin: 0; color: var(--text, #ededed); font: 600 15px/1.2 var(--sans, "Segoe UI", sans-serif); letter-spacing: -0.01em; }
	.report-meta { display: flex; flex-wrap: wrap; gap: 4px; margin: 0; }
	.report-meta div { display: flex; align-items: baseline; gap: 5px; padding: 3px 7px; border: 1px solid var(--border, #3b3b3b); border-radius: var(--radius-sm, 3px); background: var(--surface-2, #191919); }
	.report-meta dt { color: var(--muted, #b0b0b0); font: 600 9px var(--mono, Consolas, monospace); letter-spacing: 0.08em; text-transform: uppercase; }
	.report-meta dd { margin: 0; color: var(--text, #ededed); font: 500 11px var(--mono, Consolas, monospace); font-variant-numeric: tabular-nums; }
	.metric-board { min-width: 0; border: 1px solid var(--border, #3b3b3b); border-radius: var(--radius-md, 5px); background: var(--surface-2, #191919); overflow: hidden; }
	.block-head { display: flex; align-items: baseline; justify-content: space-between; gap: 8px; padding: 6px 9px; border-bottom: 1px solid var(--border, #3b3b3b); }
	.block-head h4 { margin: 0; color: var(--text, #ededed); font: 600 10.5px var(--sans, "Segoe UI", sans-serif); letter-spacing: 0.02em; }
	.metric-board > summary { cursor: pointer; list-style: none; min-height: 32px; box-sizing: border-box; align-items: center; }
	.metric-board > summary::-webkit-details-marker { display: none; }
	.metric-board > summary::before { content: ''; width: 4px; height: 4px; flex: none; border-right: 1.5px solid currentColor; border-bottom: 1.5px solid currentColor; transform: rotate(-45deg); }
	.metric-board[open] > summary::before { transform: rotate(45deg); }
	.metric-board > summary h4 { flex: 1; }
	.metric-board:not([open]) > summary { border-bottom: 0; }
	.channel-technical { margin-top: 0; }
	.block-note { color: var(--muted, #b0b0b0); font: 500 9px var(--mono, Consolas, monospace); letter-spacing: 0.08em; text-transform: uppercase; }
	.matrix-wrap { overflow-x: auto; }
	.matrix { width: 100%; min-width: 27rem; border-collapse: collapse; font-size: 11px; }
	.matrix th, .matrix td { padding: 5px 9px; text-align: left; white-space: nowrap; border-bottom: 1px solid var(--border, #3b3b3b); }
	.matrix thead th { vertical-align: bottom; background: var(--surface-3, #2a2a2a); color: var(--muted, #b0b0b0); font: 600 9px/1.5 var(--mono, Consolas, monospace); letter-spacing: 0.08em; text-transform: uppercase; }
	.matrix thead th:first-child { position: sticky; left: 0; z-index: 2; }
	.matrix tbody th { position: sticky; left: 0; z-index: 1; border-right: 1px solid var(--border, #3b3b3b); background: var(--surface-2, #191919); color: var(--muted, #b0b0b0); font: 500 11px var(--sans, "Segoe UI", sans-serif); }
	.matrix td { text-align: right; color: var(--text, #ededed); font-variant-numeric: tabular-nums; }
	.matrix td.mono { font-family: var(--mono, Consolas, monospace); font-size: 11px; }
	.matrix td.text { text-align: left; white-space: normal; min-width: 7rem; font-family: var(--sans, "Segoe UI", sans-serif); }
	.matrix td.best { color: var(--accent-bright, #e9afbf); font-weight: 600; }
	.matrix tbody tr:last-child th, .matrix tbody tr:last-child td { border-bottom: 0; }
	.matrix-model { display: block; max-width: 10rem; white-space: normal; overflow-wrap: anywhere; color: var(--text, #ededed); font: 600 10.5px var(--sans, "Segoe UI", sans-serif); letter-spacing: 0; text-transform: none; }
	.board-foot { margin: 0; padding: 5px 9px 6px; border-top: 1px solid var(--border, #3b3b3b); color: var(--muted, #b0b0b0); font: 500 9.5px/1.45 var(--mono, Consolas, monospace); letter-spacing: 0.02em; }
	.results-head { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 8px; margin-top: 1px; }
	.results-head .eyebrow { color: var(--muted, #b0b0b0); }
	.toggle { display: inline-flex; align-items: center; gap: 7px; color: var(--text, #ededed); font-size: 11.5px; cursor: pointer; user-select: none; }
	.toggle input { position: absolute; width: 1px; height: 1px; opacity: 0; }
	.switch { position: relative; flex: none; width: 26px; height: 14px; border: 1px solid var(--border, #3b3b3b); border-radius: 2px; background: var(--surface-3, #2a2a2a); transition: background 120ms ease, border-color 120ms ease; }
	.switch::after { content: ""; position: absolute; top: 2px; left: 2px; width: 8px; height: 8px; border-radius: 1px; background: var(--muted, #b0b0b0); transition: transform 120ms ease, background 120ms ease; }
	.toggle input:checked + .switch { background: var(--accent, #8f2445); border-color: var(--accent, #8f2445); }
	.toggle input:checked + .switch::after { transform: translateX(12px); background: var(--on-accent, #fff); }
	.legend { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; margin: -3px 0 0; color: var(--muted, #b0b0b0); font-size: 10.5px; }
	.legend span { display: inline-flex; align-items: center; gap: 4px; }
	.swatch { display: inline-block; width: 9px; height: 9px; border-radius: 1px; }
	.swatch.added { background: color-mix(in srgb, var(--ok, #4eac82) 30%, transparent); }
	.swatch.removed { background: color-mix(in srgb, var(--danger, #dc5866) 26%, transparent); }
	.channels { display: grid; grid-template-columns: repeat(var(--channels, 1), minmax(0, 1fr)); align-items: stretch; gap: 6px; min-width: 0; }
	.channel {
		display: flex;
		flex-direction: column;
		gap: 6px;
		min-width: 0;
		padding: 8px;
		border: 1px solid var(--border, #3b3b3b);
		border-radius: var(--radius-md, 5px);
		background: var(--surface-2, #191919);
	}
	.channel-head { display: grid; grid-template-columns: auto minmax(0, 1fr); align-items: start; gap: 7px; min-height: 2.4rem; }
	.run-index { padding-top: 1px; color: var(--accent-bright, #e9afbf); font: 600 9.5px/1.5 var(--mono, Consolas, monospace); letter-spacing: 0.05em; }
	.run-title { min-width: 0; }
	.run-title h4 { margin: 0; color: var(--text, #ededed); font: 600 12.5px/1.3 var(--sans, "Segoe UI", sans-serif); overflow-wrap: anywhere; }
	.run-sub { margin: 2px 0 0; color: var(--muted, #b0b0b0); font: 500 9.5px/1.4 var(--mono, Consolas, monospace); overflow-wrap: anywhere; }
	.baseline-tag {
		display: inline-block;
		margin-top: 3px;
		padding: 0 4px;
		border: 1px solid var(--accent-border, #82364b);
		border-radius: 2px;
		color: var(--accent-bright, #e9afbf);
		font: 600 8.5px/1.6 var(--mono, Consolas, monospace);
		letter-spacing: 0.06em;
		text-transform: uppercase;
	}
	.channel-metrics {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: 1px;
		border: 1px solid var(--border, #3b3b3b);
		border-radius: var(--radius-sm, 3px);
		background: var(--border, #3b3b3b);
		overflow: hidden;
	}
	.metric { display: grid; gap: 0; min-width: 0; padding: 3px 6px 4px; background: var(--surface, #202020); }
	.metric-label { color: var(--muted, #b0b0b0); font: 600 8.5px/1.4 var(--mono, Consolas, monospace); letter-spacing: 0.08em; text-transform: uppercase; overflow-wrap: anywhere; }
	.metric-value { color: var(--text, #ededed); font: 600 12px/1.3 var(--mono, Consolas, monospace); font-variant-numeric: tabular-nums; }
	.metric-value.missing { color: var(--muted-2, #969696); font-weight: 500; }
	.transcript { display: grid; gap: 3px; min-width: 0; flex: 1; }
	.transcript-label { margin: 0; color: var(--muted, #b0b0b0); font: 600 8.5px var(--mono, Consolas, monospace); letter-spacing: 0.1em; text-transform: uppercase; }
	.result {
		margin: 0;
		height: clamp(9rem, 25vh, 14rem);
		overflow: auto;
		padding: 6px 7px;
		border: 1px solid var(--border, #3b3b3b);
		border-radius: var(--radius-sm, 3px);
		background: var(--surface, #202020);
		color: var(--text, #ededed);
		font: 400 14px/1.6 var(--serif, Georgia, serif);
		white-space: pre-wrap;
		overflow-wrap: anywhere;
	}
	.result.empty { color: var(--muted, #b0b0b0); font-style: italic; }
	.diff ins { padding: 0 0.12em; border-radius: 1px; background: color-mix(in srgb, var(--ok, #4eac82) 22%, transparent); color: var(--ok, #4eac82); text-decoration: none; }
	.diff del { padding: 0 0.12em; border-radius: 1px; background: color-mix(in srgb, var(--danger, #dc5866) 20%, transparent); color: var(--danger, #dc5866); text-decoration: line-through; opacity: 0.85; }
	.run-actions { display: flex; flex-wrap: wrap; align-items: center; gap: 6px; }
	.ghost.small { min-height: 28px; padding: 0 8px; font-size: 10.5px; gap: 5px; }
	.saved { color: var(--ok, #4eac82); font-size: 10px; }
	.run-details { padding-top: 5px; border-top: 1px solid var(--border, #3b3b3b); margin-top: auto; }
	.run-details > summary { display: flex; align-items: center; gap: 5px; min-height: 26px; list-style: none; cursor: pointer; color: var(--muted, #b0b0b0); font: 600 10.5px var(--sans, "Segoe UI", sans-serif); }
	.run-details > summary::-webkit-details-marker { display: none; }
	.run-details > summary::before { content: ""; flex: none; width: 4px; height: 4px; margin-left: 1px; border-right: 1.5px solid currentColor; border-bottom: 1.5px solid currentColor; transform: rotate(-45deg); transition: transform 120ms ease; }
	.run-details[open] > summary::before { transform: rotate(45deg); }
	.run-details > summary:hover { color: var(--text, #ededed); }
	.detail-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 4px 8px; margin: 5px 0 0; }
	.detail-grid div { display: grid; gap: 0; min-width: 0; }
	.detail-grid dt { color: var(--muted, #b0b0b0); font: 600 8.5px var(--mono, Consolas, monospace); letter-spacing: 0.06em; text-transform: uppercase; overflow-wrap: anywhere; }
	.detail-grid dd { margin: 0; color: var(--text, #ededed); font-size: 10.5px; overflow-wrap: anywhere; }
	.detail-grid dd.mono { font-family: var(--mono, Consolas, monospace); font-variant-numeric: tabular-nums; }
	.warn { margin: 6px 0 0; color: var(--warn, #d6a452); font-size: 10.5px; overflow-wrap: anywhere; }
	.run-details .hint { margin-top: 6px; font-size: 10px; }
	.sr-only { position: absolute; width: 1px; height: 1px; padding: 0; margin: -1px; overflow: hidden; clip: rect(0 0 0 0); white-space: nowrap; border: 0; }
	@media (max-width: 860px) {
		.channels { grid-template-columns: 1fr; }
		.result { height: 12rem; }
		.channel { gap: 7px; }
	}
	@media (max-width: 620px) {
		.compare { gap: 11px; padding: 10px; }
		.bench-head { padding-bottom: 9px; }
		.setup { padding: 8px; }
		.report-head { align-items: flex-start; }
		.block-note { display: none; }
	}
	@media (max-width: 460px) {
		h2 { font-size: 18px; }
		.actions .primary { flex: 1 1 100%; }
		.model-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); }
		.metric { padding: 3px 5px 4px; }
		.metric-value { font-size: 11.5px; }
	}
	@media (prefers-reduced-motion: reduce) {
		.pulse { animation: none; }
		.icon-button, .model-card, .chev, .primary, .ghost, .switch, .switch::after, .run-details > summary::before { transition: none; }
	}
</style>
