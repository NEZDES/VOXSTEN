<script lang="ts">
	import { onMount } from 'svelte';
	import { invoke } from '@tauri-apps/api/core';
	import { save } from '@tauri-apps/plugin-dialog';
	import { writeTextFile } from '@tauri-apps/plugin-fs';
	import { modelTitle } from './ui/catalog-copy.js';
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
	<header class="masthead">
		<div class="mast-copy">
			<p class="eyebrow">{tr('Сравнение моделей', 'Model comparison')}</p>
			<h2>{name || tr('Сравнение моделей', 'Model comparison')}</h2>
			<p class="lede">{tr('Одна и та же запись проходит через выбранные модели по очереди. Исходная расшифровка не меняется.', 'The same recording runs through the chosen models one at a time. The original transcript is not changed.')}</p>
		</div>
		<button type="button" class="icon-button" aria-label={tr('Закрыть сравнение', 'Close comparison')} disabled={running} onclick={onclose}>
			<svg viewBox="0 0 16 16" aria-hidden="true" focusable="false"><path d="M4 4 12 12M12 4 4 12" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" /></svg>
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
			<div class="field">
				<div class="field-head">
					<h3>{tr('Модели для сравнения', 'Models to compare')}</h3>
					<span class="count">{tr(`Выбрано ${selected.length} из ${models.length}`, `${selected.length} of ${models.length} selected`)}</span>
				</div>
				<div class="model-grid" role="group" aria-label={tr('Выбор моделей для сравнения', 'Model selection for comparison')}>
					{#each models as model (model.id)}
						<label class="model-card" class:chosen={selected.includes(model.id)} class:locked={running}>
							<input type="checkbox" bind:group={selected} value={model.id} disabled={running} />
							<span class="model-check" aria-hidden="true"><svg viewBox="0 0 12 12" focusable="false"><path d="M2.4 6.3 4.9 8.8 9.6 3.4" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" /></svg></span>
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
			</div>
			<details class="reference">
				<summary>
					<span>{tr('Эталонный текст', 'Reference text')}</span>
					<span class="summary-hint">{tr('необязательно', 'optional')}</span>
					<svg class="chevron" viewBox="0 0 12 12" aria-hidden="true" focusable="false"><path d="M4.5 2.5 8 6 4.5 9.5" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" /></svg>
				</summary>
				<div class="reference-body">
					<p class="hint">{tr('Доля ошибок считается только по заданному вами эталону.', 'Error rates are only computed against your reference transcript.')}</p>
					<textarea aria-label={tr('Эталонный текст', 'Reference text')} rows="3" maxlength="6000" bind:value={reference} disabled={running} placeholder={tr('Вставьте точный текст расшифровки…', 'Paste the exact transcript…')}></textarea>
				</div>
			</details>
			<div class="actions">
				<button type="button" class="primary" disabled={running || blocked || selected.length < 2} onclick={() => void run()}>
					<svg viewBox="0 0 12 12" aria-hidden="true" focusable="false"><path d="M3 2.2 9.2 6 3 9.8Z" fill="currentColor" /></svg>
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
				<details class="metrics-details"><summary>{tr('Время обработки и технические метрики', 'Processing time and technical metrics')}</summary>
				<div class="matrix-wrap">
					<table class="matrix">
						<caption class="sr-only">{tr('Сводка метрик по моделям', 'Metric summary by model')}</caption>
						<thead>
							<tr>
								<th scope="col">{tr('Метрика', 'Metric')}</th>
								{#each report.runs as run, idx (run.variant_id)}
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
				{#if hasGaps}
					<p class="hint matrix-note">{tr('Прочерк означает, что метрика для этой модели недоступна.', 'A dash means the metric is unavailable for this model.')}</p>
				{/if}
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
			<div class="runs">
				{#each report.runs as run, idx (run.variant_id)}
					{@const baseline = report.runs[0]?.transcript ?? ''}
					{@const label = modelLabel(run)}
					<article class="run" aria-label={tr(`Результат ${idx + 1}: ${label}`, `Result ${idx + 1}: ${label}`)}>
						<header class="run-head">
							<span class="run-index" aria-hidden="true">{String(idx + 1).padStart(2, '0')}</span>
							<div class="run-title">
								<h4>{label}</h4>
								<p class="run-sub">{run.variant_id}{run.provider ? ` · ${run.provider}` : ''}{run.device_name ? ` · ${run.device_name}` : ''}</p>
							</div>
							<span class="run-time">{run.process_seconds.toFixed(2)} s</span>
						</header>
						{#if showDiff && idx === 0 && baseline && report.runs.length >= 2}
							<p class="baseline-tag">{tr('Опорная расшифровка', 'Baseline transcript')}</p>
						{/if}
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
									<svg viewBox="0 0 14 14" aria-hidden="true" focusable="false"><path d="M7 2v6M4.4 5.4 7 8l2.6-2.6M2.5 10.5h9" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round" /></svg>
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
	.metrics-details { border:1px solid var(--border);border-radius:6px;min-width:0; }
	.metrics-details > summary { cursor:pointer;font:500 12px/1.5 var(--sans);color:var(--muted);padding:10px 12px;min-height:40px; }
	.metrics-details .matrix-wrap { margin:0 10px 10px; }
	.compare {
		--serif: Georgia, "Iowan Old Style", "Times New Roman", serif;
		display: grid;
		gap: 16px;
		min-width: 0;
		padding: clamp(14px, 2.4vw, 20px);
		border: 1px solid var(--border, #38323e);
		border-radius: 10px;
		background: var(--surface, #1e1c22);
		color: var(--text, #f0edf2);
		font-family: var(--sans, "Segoe UI", system-ui, sans-serif);
		font-size: 14px;
		line-height: 1.5;
	}
	.compare * { box-sizing: border-box; }
	.masthead { display: flex; align-items: flex-start; justify-content: space-between; gap: 16px; padding-bottom: 14px; border-bottom: 1px solid var(--border, #38323e); }
	.mast-copy { display: grid; gap: 6px; min-width: 0; }
	.eyebrow { margin: 0; color: var(--accent-bright, #d97895); font: 700 12px/1.4 var(--mono, Consolas, monospace); letter-spacing: 0.14em; text-transform: uppercase; }
	h2 { margin: 0; font: 400 25px/1.14 var(--serif); letter-spacing: -0.02em; overflow-wrap: anywhere; }
	.lede { margin: 0; max-width: 72ch; color: var(--muted, #928b99); font-size: 12.5px; line-height: 1.5; }
	.icon-button { flex: none; display: grid; place-items: center; width: 36px; height: 36px; padding: 0; border: 1px solid var(--border, #38323e); border-radius: 7px; background: transparent; color: var(--muted, #928b99); cursor: pointer; transition: color 0.12s ease, border-color 0.12s ease, background 0.12s ease; }
	.icon-button svg { width: 16px; height: 16px; }
	.icon-button:not(:disabled):hover { color: var(--text, #f0edf2); border-color: var(--accent, #8f2445); background: var(--surface-3, #26232b); }
	.icon-button:disabled { opacity: 0.5; cursor: default; }
	button:focus-visible, textarea:focus-visible, summary:focus-visible { outline: 2px solid var(--accent-bright, #d97895); outline-offset: 2px; }
	.model-card input:focus-visible + .model-check, .toggle input:focus-visible + .switch { outline: 2px solid var(--accent-bright, #d97895); outline-offset: 2px; }
	.state { display: flex; align-items: center; gap: 8px; margin: 2px 0; color: var(--muted, #928b99); font-size: 12.5px; }
	.pulse { width: 6px; height: 6px; border-radius: 50%; background: var(--accent-bright, #d97895); animation: pulse 1.4s ease-in-out infinite; flex: none; }
	@keyframes pulse { 50% { opacity: 0.3; } }
	.notice { display: grid; gap: 5px; padding: 12px 14px; border: 1px solid var(--border, #38323e); border-left: 3px solid var(--accent, #8f2445); border-radius: 0 8px 8px 0; background: var(--surface-2, #19171d); max-width: 72ch; }
	.notice-title { margin: 0; font: 600 12.5px/1.4 var(--sans, "Segoe UI", sans-serif); color: var(--text, #f0edf2); }
	.notice p:not(.notice-title) { margin: 0; font-size: 12px; line-height: 1.55; color: var(--muted, #928b99); }
	.setup { display: grid; gap: 14px; }
	.field { display: grid; gap: 8px; }
	.field-head { display: flex; align-items: baseline; justify-content: space-between; flex-wrap: wrap; gap: 4px 12px; }
	.field-head h3 { margin: 0; font: 700 12px/1.4 var(--mono, Consolas, monospace); letter-spacing: 0.12em; text-transform: uppercase; color: var(--muted, #928b99); }
	.count { font: 500 12px var(--mono, Consolas, monospace); color: var(--muted-2, var(--muted, #928b99)); font-variant-numeric: tabular-nums; }
	.hint { margin: 0; color: var(--muted, #928b99); font-size: 12px; line-height: 1.5; }
	.model-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(min(100%, 10.5rem), 1fr)); gap: 8px; }
	.model-card { position: relative; display: grid; grid-template-columns: auto minmax(0, 1fr); align-items: center; gap: 10px; min-height: 56px; padding: 10px 12px; border: 1px solid var(--border, #38323e); border-radius: 8px; background: var(--surface-2, #19171d); cursor: pointer; transition: border-color 0.12s ease, background 0.12s ease; }
	.model-card:hover:not(.locked) { border-color: var(--accent, #8f2445); background: var(--surface-3, #26232b); }
	.model-card.chosen { border-color: var(--accent, #8f2445); background: var(--accent-soft, rgba(143, 36, 69, 0.16)); }
	.model-card.locked { opacity: 0.65; cursor: default; }
	.model-card input { position: absolute; width: 1px; height: 1px; margin: 0; opacity: 0; }
	.model-check { display: grid; place-items: center; width: 18px; height: 18px; border: 1px solid var(--border, #38323e); border-radius: 4px; background: var(--surface, #1e1c22); color: #fff; transition: background 0.12s ease, border-color 0.12s ease; }
	.model-check svg { width: 11px; height: 11px; opacity: 0; transform: scale(0.8); transition: opacity 0.1s ease, transform 0.1s ease; }
	.model-card.chosen .model-check { background: var(--accent, #8f2445); border-color: var(--accent, #8f2445); }
	.model-card.chosen .model-check svg { opacity: 1; transform: scale(1); }
	.model-body { display: grid; gap: 3px; min-width: 0; }
	.model-name { color: var(--text, #f0edf2); font: 600 13px/1.35 var(--sans, "Segoe UI", sans-serif); overflow-wrap: anywhere; }
	.model-meta { display: flex; flex-wrap: wrap; align-items: center; gap: 4px 8px; min-width: 0; }
	.tag { padding: 0 5px; border: 1px solid var(--border, #38323e); border-radius: 4px; color: var(--muted, #928b99); font: 600 11px/1.5 var(--mono, Consolas, monospace); letter-spacing: 0.08em; text-transform: uppercase; }
	.model-backend { color: var(--muted, #928b99); font-size: 12px; overflow-wrap: anywhere; }
	.reference { border: 1px solid var(--border, #38323e); border-radius: 8px; background: var(--surface-2, #19171d); }
	.reference > summary { display: flex; align-items: center; gap: 8px; padding: 10px 12px; list-style: none; cursor: pointer; color: var(--text, #f0edf2); font: 600 12.5px var(--sans, "Segoe UI", sans-serif); }
	.reference > summary::-webkit-details-marker { display: none; }
	.summary-hint { color: var(--muted, #928b99); font: 500 11px var(--mono, Consolas, monospace); letter-spacing: 0.1em; text-transform: uppercase; }
	.chevron { flex: none; width: 12px; height: 12px; margin-left: auto; color: var(--muted, #928b99); transition: transform 0.12s ease; }
	.reference[open] .chevron { transform: rotate(90deg); }
	.reference-body { display: grid; gap: 8px; padding: 0 12px 12px; }
	textarea { width: 100%; min-height: 76px; padding: 9px 10px; resize: vertical; border: 1px solid var(--border, #38323e); border-radius: 6px; background: var(--surface, #1e1c22); color: var(--text, #f0edf2); font: 13px/1.55 var(--sans, "Segoe UI", sans-serif); }
	textarea::placeholder { color: var(--muted-2, var(--muted, #928b99)); }
	.actions { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }
	.primary, .ghost { display: inline-flex; align-items: center; justify-content: center; gap: 7px; min-height: 40px; padding: 0 16px; border: 1px solid transparent; border-radius: 8px; cursor: pointer; font: 600 13px var(--sans, "Segoe UI", sans-serif); transition: background 0.12s ease, border-color 0.12s ease, color 0.12s ease; }
	.primary { background: var(--accent, #8f2445); border-color: var(--accent, #8f2445); color: #fff; }
	.primary:not(:disabled):hover { background: var(--accent-hover, #b63b60); border-color: var(--accent-hover, #b63b60); }
	.primary svg { width: 12px; height: 12px; }
	.ghost { background: transparent; border-color: var(--border, #38323e); color: var(--text, #f0edf2); }
	.ghost:not(:disabled):hover { border-color: var(--accent, #8f2445); background: var(--surface-3, #26232b); }
	.primary:disabled, .ghost:disabled { opacity: 0.5; cursor: default; }
	.status { display: inline-flex; align-items: center; gap: 7px; color: var(--muted, #928b99); font-size: 12px; }
	.blocked-note { color: var(--warn, #d6a452); }
	.err { margin: 0; padding: 8px 12px; border-left: 2px solid var(--danger, #dc5866); border-radius: 0 6px 6px 0; background: color-mix(in srgb, var(--danger, #dc5866) 9%, transparent); color: var(--danger, #dc5866); font-size: 12px; line-height: 1.5; overflow-wrap: anywhere; }
	.report { display: grid; gap: 14px; min-width: 0; padding-top: 16px; border-top: 1px solid var(--border, #38323e); }
	.report-head { display: flex; align-items: flex-end; justify-content: space-between; flex-wrap: wrap; gap: 10px 16px; }
	.report-copy { display: grid; gap: 4px; }
	.report-title { margin: 0; color: var(--text, #f0edf2); font: 400 19px/1.2 var(--serif); letter-spacing: -0.01em; }
	.report-meta { display: flex; flex-wrap: wrap; gap: 6px; margin: 0; }
	.report-meta div { display: flex; align-items: baseline; gap: 6px; padding: 4px 8px; border: 1px solid var(--border, #38323e); border-radius: 6px; background: var(--surface-2, #19171d); }
	.report-meta dt { color: var(--muted, #928b99); font: 600 12px var(--mono, Consolas, monospace); letter-spacing: 0.1em; text-transform: uppercase; }
	.report-meta dd { margin: 0; color: var(--text, #f0edf2); font: 500 12px var(--mono, Consolas, monospace); font-variant-numeric: tabular-nums; }
	.matrix-wrap { overflow-x: auto; border: 1px solid var(--border, #38323e); border-radius: 8px; background: var(--surface-2, #19171d); }
	.matrix { width: 100%; border-collapse: collapse; font-size: 12px; }
	.matrix th, .matrix td { padding: 8px 12px; text-align: left; white-space: nowrap; border-bottom: 1px solid var(--border, #38323e); }
	.matrix thead th { vertical-align: bottom; background: var(--surface-3, #26232b); color: var(--muted, #928b99); font: 600 12px var(--mono, Consolas, monospace); letter-spacing: 0.08em; text-transform: uppercase; }
	.matrix thead th:first-child { position: sticky; left: 0; z-index: 2; }
	.matrix tbody th { position: sticky; left: 0; z-index: 1; border-right: 1px solid var(--border, #38323e); background: var(--surface-2, #19171d); color: var(--muted, #928b99); font: 500 12px var(--sans, "Segoe UI", sans-serif); }
	.matrix td { text-align: right; color: var(--text, #f0edf2); font-variant-numeric: tabular-nums; }
	.matrix td.mono { font-family: var(--mono, Consolas, monospace); font-size: 12px; }
	.matrix td.text { text-align: left; white-space: normal; min-width: 8rem; font-family: var(--sans, "Segoe UI", sans-serif); }
	.matrix td.best { color: var(--accent-bright, #d97895); font-weight: 600; }
	.matrix tbody tr:last-child th, .matrix tbody tr:last-child td { border-bottom: 0; }
	.matrix-model { display: block; max-width: 14rem; white-space: normal; overflow-wrap: anywhere; color: var(--text, #f0edf2); font: 600 12px var(--sans, "Segoe UI", sans-serif); letter-spacing: 0; text-transform: none; }
	.matrix-note { margin: -8px 0 0; }
	.results-head { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 8px; }
	.results-head .eyebrow { color: var(--muted, #928b99); }
	.toggle { display: inline-flex; align-items: center; gap: 8px; color: var(--text, #f0edf2); font-size: 12px; cursor: pointer; user-select: none; }
	.toggle input { position: absolute; width: 1px; height: 1px; opacity: 0; }
	.switch { position: relative; flex: none; width: 30px; height: 17px; border: 1px solid var(--border, #38323e); border-radius: 999px; background: var(--surface-3, #26232b); transition: background 0.12s ease, border-color 0.12s ease; }
	.switch::after { content: ''; position: absolute; top: 2px; left: 2px; width: 11px; height: 11px; border-radius: 50%; background: var(--muted, #928b99); transition: transform 0.12s ease, background 0.12s ease; }
	.toggle input:checked + .switch { background: var(--accent, #8f2445); border-color: var(--accent, #8f2445); }
	.toggle input:checked + .switch::after { transform: translateX(13px); background: #fff; }
	.legend { display: flex; flex-wrap: wrap; align-items: center; gap: 12px; margin: 0; color: var(--muted, #928b99); font-size: 12px; }
	.legend span { display: inline-flex; align-items: center; gap: 5px; }
	.swatch { display: inline-block; width: 10px; height: 10px; border-radius: 2px; }
	.swatch.added { background: color-mix(in srgb, var(--ok, #4eac82) 30%, transparent); }
	.swatch.removed { background: color-mix(in srgb, var(--danger, #dc5866) 26%, transparent); }
	.runs { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(100%, 21rem), 1fr)); align-items: start; gap: 12px; }
	.run { display: grid; gap: 10px; min-width: 0; padding: 14px; border: 1px solid var(--border, #38323e); border-radius: 10px; background: var(--surface-2, #19171d); }
	.run-head { display: grid; grid-template-columns: auto minmax(0, 1fr) auto; align-items: start; gap: 10px; }
	.run-index { color: var(--accent-bright, #d97895); font: 600 11.5px/1.6 var(--mono, Consolas, monospace); letter-spacing: 0.06em; }
	.run-title { min-width: 0; }
	.run-title h4 { margin: 0; color: var(--text, #f0edf2); font: 400 17px/1.22 var(--serif); letter-spacing: -0.01em; overflow-wrap: anywhere; }
	.run-sub { margin: 2px 0 0; color: var(--muted, #928b99); font: 500 12px/1.4 var(--mono, Consolas, monospace); overflow-wrap: anywhere; }
	.run-time { color: var(--muted, #928b99); font: 500 12px/1.6 var(--mono, Consolas, monospace); font-variant-numeric: tabular-nums; white-space: nowrap; }
	.baseline-tag { justify-self: start; margin: 0; padding: 1px 6px; border: 1px solid var(--accent-border, var(--border, #38323e)); border-radius: 4px; color: var(--accent-bright, #d97895); font: 600 10.5px var(--mono, Consolas, monospace); letter-spacing: 0.08em; text-transform: uppercase; }
	.transcript { display: grid; gap: 4px; }
	.transcript-label { margin: 0; color: var(--muted-2, var(--muted, #928b99)); font: 600 12px var(--mono, Consolas, monospace); letter-spacing: 0.1em; text-transform: uppercase; }
	.result { margin: 0; max-height: 17rem; overflow: auto; padding-right: 4px; color: var(--text, #f0edf2); font: 400 15.5px/1.62 var(--serif); white-space: pre-wrap; overflow-wrap: anywhere; }
	.result.empty { color: var(--muted, #928b99); font-style: italic; }
	.diff ins { padding: 0 0.15rem; border-radius: 0.2rem; background: color-mix(in srgb, var(--ok, #4eac82) 24%, transparent); color: var(--ok, #4eac82); text-decoration: none; }
	.diff del { padding: 0 0.15rem; border-radius: 0.2rem; background: color-mix(in srgb, var(--danger, #dc5866) 22%, transparent); color: var(--danger, #dc5866); text-decoration: line-through; opacity: 0.85; }
	.run-actions { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }
	.ghost.small { min-height: 34px; padding: 0 12px; border-radius: 6px; font-size: 12px; }
	.ghost.small svg { width: 12px; height: 12px; }
	.saved { color: var(--ok, #4eac82); font-size: 12px; }
	.run-details { padding-top: 8px; border-top: 1px solid var(--border, #38323e); }
	.run-details > summary { display: flex; align-items: center; gap: 6px; min-height: 34px; list-style: none; cursor: pointer; color: var(--muted, #928b99); font: 600 12px var(--sans, "Segoe UI", sans-serif); }
	.run-details > summary::-webkit-details-marker { display: none; }
	.run-details > summary::before { content: ''; flex: none; width: 5px; height: 5px; margin-left: 1px; border-right: 1.5px solid currentColor; border-bottom: 1.5px solid currentColor; transform: rotate(-45deg); transition: transform 0.12s ease; }
	.run-details[open] > summary::before { transform: rotate(45deg); }
	.run-details > summary:hover { color: var(--text, #f0edf2); }
	.detail-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(8.5rem, 1fr)); gap: 8px 14px; margin: 10px 0 0; }
	.detail-grid div { display: grid; gap: 1px; min-width: 0; }
	.detail-grid dt { color: var(--muted, #928b99); font: 600 12px var(--mono, Consolas, monospace); letter-spacing: 0.08em; text-transform: uppercase; }
	.detail-grid dd { margin: 0; color: var(--text, #f0edf2); font-size: 12px; overflow-wrap: anywhere; }
	.detail-grid dd.mono { font-family: var(--mono, Consolas, monospace); font-variant-numeric: tabular-nums; }
	.warn { margin: 8px 0 0; color: var(--warn, #d6a452); font-size: 12px; overflow-wrap: anywhere; }
	.run-details .hint { margin-top: 8px; }
	.sr-only { position: absolute; width: 1px; height: 1px; padding: 0; margin: -1px; overflow: hidden; clip: rect(0 0 0 0); white-space: nowrap; border: 0; }
	@media (max-width: 620px) {
		.compare { gap: 14px; }
		.report-head { align-items: flex-start; }
		.runs { grid-template-columns: 1fr; }
	}
	@media (max-width: 460px) {
		h2 { font-size: 22px; }
		.actions .primary { flex: 1 1 100%; }
	}
	@media (prefers-reduced-motion: reduce) {
		.pulse { animation: none; }
		.icon-button, .model-card, .model-check, .model-check svg, .chevron, .primary, .ghost, .switch, .switch::after, .run-details > summary::before { transition: none; }
	}
</style>