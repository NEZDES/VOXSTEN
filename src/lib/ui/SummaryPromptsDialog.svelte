<script lang="ts">
	import { untrack } from 'svelte';
	import { newId, promptLabel, type PromptPreset } from '#lib/summary-profiles.ts';

	let {
		locale = 'ru',
		builtin,
		userPresets,
		activeId,
		onsave,
		onclose
	}: {
		locale: 'ru' | 'en';
		builtin: PromptPreset[];
		userPresets: PromptPreset[];
		activeId: string;
		onsave: (presets: PromptPreset[], activeId: string) => void;
		onclose: () => void;
	} = $props();

	const T = (ru: string, en: string) => (locale === 'ru' ? ru : en);
	let items = $state<PromptPreset[]>(untrack(() => userPresets.map((preset) => ({ ...preset }))));
	let selectedId = $state(untrack(() => userPresets[0]?.id ?? ''));
	let active = $state(untrack(() => activeId));
	const selected = $derived(items.find((item) => item.id === selectedId));

	function add() {
		const preset: PromptPreset = {
			id: newId(),
			name_ru: T('Мой промпт', 'My prompt'),
			name_en: 'My prompt',
			prompt: '',
			builtin: false
		};
		items = [...items, preset];
		selectedId = preset.id;
	}

	function duplicate() {
		if (!selected) return;
		const copy: PromptPreset = {
			...selected,
			id: newId(),
			name_ru: `${selected.name_ru} (${T('копия', 'copy')})`,
			name_en: `${selected.name_en} (copy)`
		};
		items = [...items, copy];
		selectedId = copy.id;
	}

	function remove() {
		if (!selected) return;
		const id = selected.id;
		items = items.filter((item) => item.id !== id);
		if (active === id) active = 'brief';
		selectedId = items[0]?.id ?? '';
	}

	function save() {
		const clean = items.filter((item) => item.prompt.trim());
		const keep = clean.some((item) => item.id === active) ? active : 'brief';
		onsave(clean, keep);
	}
</script>

<div class="prompts-wrap">
	<button type="button" class="backdrop" aria-label={T('Закрыть промпты', 'Close prompts')} onclick={onclose}></button>
	<div class="prompts" role="dialog" aria-modal="true" aria-label={T('Пользовательские промпты', 'Custom prompts')}>
		<header>
			<div>
				<h2>{T('Именованные промпты', 'Named prompts')}</h2>
				<p class="hint">{T('Встроенные промпты неизменны. Свои можно создавать, дублировать и удалять.', 'Built-ins are read-only. Create, duplicate and delete your own.')}</p>
			</div>
			<button type="button" class="btn" onclick={onclose} aria-label={T('Закрыть', 'Close')}>×</button>
		</header>

		<div class="body">
			<div class="list">
				<div class="builtin">
					<span class="label">{T('Встроенные', 'Built-in')}</span>
					{#each builtin as preset (preset.id)}
						<button type="button" class="item" class:active={active === preset.id} onclick={() => { active = preset.id; }}>
							<span>{promptLabel(preset, locale)}</span>
							{#if active === preset.id}<em>{T('выбран', 'active')}</em>{/if}
						</button>
					{/each}
				</div>
				<div class="custom">
					<div class="custom-head"><span class="label">{T('Мои', 'Mine')}</span><button type="button" class="btn" onclick={add}>{T('Добавить', 'Add')}</button></div>
					{#each items as preset (preset.id)}
						<button type="button" class="item" class:active={selectedId === preset.id} onclick={() => { selectedId = preset.id; }}>
							<span>{promptLabel(preset, locale)}</span>
							{#if active === preset.id}<em>{T('выбран', 'active')}</em>{/if}
						</button>
					{:else}
						<p class="hint">{T('Своих промптов пока нет.', 'No custom prompts yet.')}</p>
					{/each}
				</div>
			</div>

			{#if selected}
				<div class="editor">
					<label class="field"><span class="field-label">{T('Название (RU)', 'Name (RU)')}</span><input bind:value={selected.name_ru} maxlength="80" /></label>
					<label class="field"><span class="field-label">{T('Название (EN)', 'Name (EN)')}</span><input bind:value={selected.name_en} maxlength="80" /></label>
					<label class="field"><span class="field-label">{T('Текст промпта', 'Prompt text')}</span><textarea rows="7" bind:value={selected.prompt} placeholder={T('Что извлечь из расшифровки…', 'What to extract from the transcript…')}></textarea></label>
					<div class="row">
						<button type="button" class="btn" onclick={() => { active = selected!.id; }} disabled={!selected.prompt.trim()}>{T('Сделать активным', 'Make active')}</button>
						<button type="button" class="btn" onclick={duplicate}>{T('Дублировать', 'Duplicate')}</button>
						<button type="button" class="btn" onclick={remove}>{T('Удалить', 'Delete')}</button>
					</div>
				</div>
			{:else}
				<p class="hint">{T('Выберите или добавьте промпт.', 'Select or add a prompt.')}</p>
			{/if}
		</div>

		<footer>
			<span class="hint">{T('Промпт применяется к следующему запуску.', 'The prompt applies to the next run.')}</span>
			<div class="row">
				<button type="button" class="btn" onclick={onclose}>{T('Отмена', 'Cancel')}</button>
				<button type="button" class="btn primary" onclick={save}>{T('Сохранить промпты', 'Save prompts')}</button>
			</div>
		</footer>
	</div>
</div>

<style>
	.prompts-wrap { position: fixed; inset: 0; z-index: 120; display: grid; place-items: center; padding: 16px; }
	.backdrop { position: absolute; inset: 0; border: 0; background: rgba(0, 0, 0, 0.55); cursor: pointer; }
	.prompts { position: relative; z-index: 1; width: min(760px, 100%); max-height: min(86dvh, 760px); display: grid; grid-template-rows: auto minmax(0, 1fr) auto; gap: 12px; padding: 16px; border: 1px solid var(--border); border-radius: 6px; background: var(--surface); color: var(--text); box-shadow: 0 24px 60px rgba(0, 0, 0, 0.45); }
	header { display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; }
	header h2 { margin: 0; font: 600 17px var(--sans, 'Segoe UI', Arial, sans-serif); }
	.hint { margin: 4px 0 0; color: var(--muted); font-size: 12px; line-height: 1.45; }
	.body { display: grid; grid-template-columns: minmax(180px, 0.8fr) minmax(0, 1.4fr); gap: 12px; min-height: 0; overflow: hidden; }
	.list { display: grid; align-content: start; gap: 10px; overflow: auto; padding-right: 4px; }
	.builtin, .custom { display: grid; gap: 3px; }
	.custom-head { display: flex; align-items: center; justify-content: space-between; gap: 8px; }
	.label { color: var(--muted); font: 600 11px var(--mono, Consolas, monospace); letter-spacing: 0.08em; text-transform: uppercase; }
	.item { display: flex; align-items: center; justify-content: space-between; gap: 8px; width: 100%; padding: 7px 8px; border: 1px solid transparent; border-radius: 3px; background: transparent; color: var(--text); text-align: left; font-size: 13px; cursor: pointer; }
	.item:hover { background: var(--surface-2); }
	.item.active { border-color: var(--accent-border, var(--border)); background: var(--accent-soft, var(--surface-2)); }
	.item em { color: var(--accent-bright, var(--accent)); font: 600 10px var(--mono, Consolas, monospace); text-transform: uppercase; }
	.editor { display: grid; align-content: start; gap: 10px; overflow: auto; min-width: 0; }
	.field { display: grid; gap: 4px; }
	.field-label { color: var(--muted); font-size: 11px; font-weight: 600; }
	.row { display: flex; gap: 8px; flex-wrap: wrap; }
	footer { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
	.btn { min-height: 32px; padding: 6px 12px; border: 1px solid var(--border); border-radius: 3px; background: var(--surface-3); color: var(--text); font: 600 13px var(--sans, 'Segoe UI', Arial, sans-serif); cursor: pointer; }
	.btn:disabled { opacity: 0.45; cursor: not-allowed; }
	.btn.primary { background: var(--accent); border-color: var(--accent); color: #fff; }
	.btn:focus-visible, .item:focus-visible, .backdrop:focus-visible { outline: 2px solid var(--accent-bright); outline-offset: 2px; }
	@media (max-width: 640px) { .body { grid-template-columns: minmax(0, 1fr); } }
</style>
