<script lang="ts">
	import { onMount } from 'svelte';
	import { invoke } from '@tauri-apps/api/core';
	import { save } from '@tauri-apps/plugin-dialog';
	import { writeTextFile } from '@tauri-apps/plugin-fs';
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
			const path = await save({ defaultPath: `${stem || 'transcript'}-${variant}.txt`, filters: [{ name: 'Text', extensions: ['txt'] }] });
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
</script>

<section class="compare" aria-label={tr('Сравнение моделей', 'Compare models')}>
	<div class="head">
		<h2>{tr('Сравнение моделей', 'Compare models')}</h2>
		<button type="button" aria-label={tr('Закрыть сравнение', 'Close comparison')} disabled={running} onclick={onclose}>×</button>
	</div>
	<p class="source">{name}</p>
	<p class="muted">{tr('Модели обрабатывают одну и ту же запись по очереди. Исходная расшифровка не меняется.', 'Models process the same recording one at a time. The original transcript is not changed.')}</p>
	{#if loading}
		<p role="status">{tr('Проверяю модели…', 'Checking models…')}</p>
	{:else if models.length < 2}
		<p>{tr('Установите минимум две модели (например INT8 и FP32) в настройках. Уже сохранённый результат остаётся доступен.', 'Install at least two models (e.g. INT8 and FP32) in Settings. Saved results remain available.')}</p>
	{:else}
		<div class="choices">
			{#each models as model (model.id)}
				<label class="chip">
					<input type="checkbox" bind:group={selected} value={model.id} disabled={running} />
					<span>{model.display_name ? `${model.display_name}` : model.precision.toUpperCase()}</span>
				</label>
			{/each}
		</div>
		<details class="reference">
			<summary>{tr('Эталонный текст (необязательно)', 'Reference text (optional)')}</summary>
			<p class="muted">{tr('Доля ошибок считается только по заданному вами эталону.', 'Error rates are only computed against your reference transcript.')}</p>
			<textarea aria-label={tr('Эталонный текст', 'Reference text')} rows="2" maxlength="6000" bind:value={reference} disabled={running}></textarea>
		</details>
		<div class="choices">
			<button type="button" class="primary" disabled={running || blocked || selected.length < 2} onclick={() => void run()}>
				{tr('Начать сравнение', 'Start comparison')}
			</button>
			{#if running}
				<button type="button" disabled={cancelling} onclick={() => void cancel()}>{tr('Отменить', 'Cancel')}</button>
				<span role="status">{cancelling ? tr('Отмена…', 'Cancelling…') : tr('Модели работают по очереди…', 'Running models sequentially…')}</span>
			{/if}
			{#if report && report.runs.length >= 2}
				<label class="chip">
					<input type="checkbox" bind:checked={showDiff} />
					<span>{tr('Подсветить различия', 'Highlight diff')}</span>
				</label>
			{/if}
		</div>
	{/if}
	{#if error}<p role="alert" class="err">{error}</p>{/if}
	{#if report}
		<p class="summary-meta">
			{tr('Аудио', 'Audio')}: {report.audio_seconds.toFixed(2)} s
			{#if report.elapsed_seconds != null} · {tr('Весь прогон', 'Total wall time')}: {report.elapsed_seconds.toFixed(2)} s{/if}
		</p>
		<div class="runs">
			{#each report.runs as run, idx (run.variant_id)}
				{@const baseline = report.runs[0]?.transcript ?? ''}
				<article>
					<div class="run-head">
						<h3>{models.find((model) => model.id === run.variant_id)?.display_name ?? run.variant_id}</h3>
						<small class="muted">{tr('Обработка', 'Processing')}: {run.process_seconds.toFixed(2)} s</small>
					</div>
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
						<p class="result">{run.transcript || tr('Речь не распознана.', 'No speech recognized.')}</p>
					{/if}
					{#if run.transcript}<div class="choices">
						<button type="button" disabled={savingText} onclick={() => void saveResult(run)}>{tr('Сохранить текст', 'Save text')}</button>
						{#if savedVariant === run.variant_id}<span role="status" class="muted">{tr('Текст сохранён', 'Text saved')}</span>{/if}
					</div>{/if}
					<details class="run-details">
						<summary>{tr('Сведения об обработке', 'Processing details')}</summary>
						<p class="metrics">{run.variant_id}{run.provider ? ` · ${run.provider}` : ''}{run.device_name ? ` · ${run.device_name}` : ''}</p>
						<p class="metrics">{tr('Загрузка', 'Load')}: {run.load_seconds.toFixed(2)} s · RTF {run.real_time_factor?.toFixed(2) ?? '—'}
							{#if run.peak_vram_mb != null} · VRAM {run.peak_vram_mb} MB{/if}
							{#if (run.gpu_nodes ?? 0) > 0} · GPU/CPU {run.gpu_nodes}/{run.cpu_nodes ?? 0}{/if}
						</p>
						{#if run.fallback_reason}<p class="warn">{run.fallback_reason}</p>{/if}
						{#if run.word_error_rate != null && run.character_error_rate != null}
							<p class="metrics">WER {(run.word_error_rate * 100).toFixed(1)}% · CER {(run.character_error_rate * 100).toFixed(1)}%</p>
						{:else if run.scoring_skipped}
							<p class="muted">{tr('WER/CER не рассчитаны: эталон пуст после нормализации или слишком длинный.', 'WER/CER were not computed: the normalized reference is empty or too long.')}</p>
						{/if}
					</details>
				</article>
			{/each}
		</div>
	{/if}
</section>

<style>
	.compare { padding: 16px; border: 1px solid var(--border, #38323e); border-radius: 8px; display: grid; gap: 12px; background: var(--surface, #1e1c22); }
	.head,.choices,.run-head { display: flex; flex-wrap: wrap; align-items: center; gap: .55rem; }
	.head,.run-head { justify-content: space-between; }
	h2,h3,p { margin: 0; }
	.muted,.metrics,.summary-meta { font-size: .82rem; color: var(--muted, #64748b); }
	.chip { display: inline-flex; align-items: center; gap: .35rem; font-size: .84rem; cursor: pointer; }
	summary { cursor: pointer; font-size: .85rem; color: var(--muted); }
	details[open] summary { margin-bottom: .35rem; }
	.reference textarea { margin-top: .35rem; }
	.run-details { border-top: 1px solid var(--border); padding-top: .5rem; overflow-wrap: anywhere; }
	button { min-height: 32px; padding: .25rem .7rem; border-radius: 6px; border: 1px solid var(--border); background: var(--surface); }
	button:not(:disabled) { cursor: pointer; }
	button:not(:disabled):hover { border-color: var(--accent); }
	button.primary { background: #8f2445; color: #fff; border-color: #8f2445; }
	button.primary:not(:disabled):hover { background: #ad3458; }
	button:disabled { opacity: .5; }
	textarea { width: 100%; resize: vertical; color: inherit; background: var(--surface-2, #f8fafc); box-sizing: border-box; border: 1px solid var(--border, #e2e8f0); border-radius: 8px; padding: .5rem; }
	.runs { display: grid; grid-template-columns: repeat(auto-fit,minmax(min(100%,17rem),1fr)); gap: .75rem; }
	article { min-width: 0; padding: .75rem; border: 1px solid var(--border, #e2e8f0); border-radius: 10px; display: grid; gap: .4rem; background: var(--surface-2, #f8fafc); }
	.source { overflow-wrap: anywhere; font-weight: 600; }
	.result { margin-top: .2rem; max-height: 19rem; overflow: auto; white-space: pre-wrap; overflow-wrap: anywhere; line-height: 1.5; }
	.diff ins { background: color-mix(in srgb, #2e9a62 24%, transparent); text-decoration: none; padding: 0 .15rem; border-radius: .2rem; }
	.diff del { background: color-mix(in srgb, #e5534b 22%, transparent); opacity: .75; padding: 0 .15rem; border-radius: .2rem; }
	.warn { font-size: .8rem; color: var(--warn, #d29922); }
	.err { font-size: .84rem; color: var(--danger, #e5534b); }
</style>
