/*
 * Whole-library Google Drive backup panel.
 *
 * Self-contained: owns its IPC calls and polls the backend status while
 * mounted. Presentation follows the REFORGED workstation tokens; the parent
 * only decides whether Drive is connected.
 */
<script lang="ts">
	import { invoke } from '@tauri-apps/api/core';
	import { onMount } from 'svelte';
	import Icon from './Icon.svelte';

	type Progress = {
		operation: string;
		current: string;
		total: number;
		done: number;
		files: Record<string, [number, number]>;
	};
	type Status = {
		pending_backup: boolean;
		progress: Progress;
		prepared_restore: string | null;
		automatic: boolean;
		running: boolean;
		last_success_ms: number | null;
		error: string | null;
	};

	let {
		connected,
		locale,
		onnotify
	}: { connected: boolean; locale: 'ru' | 'en'; onnotify: (message: string) => void } = $props();

	const T = (ru: string, en: string) => (locale === 'ru' ? ru : en);

	let status = $state<Status | null>(null);
	let busy = $state(false);
	let prepared = $state<string | null>(null);
	let confirmOpen = $state(false);
	let failure = $state('');
	let poll = 0;

	async function refresh() {
		try {
			status = await invoke<Status>('library_backup_status');
			if (status.error) failure = status.error;
		} catch (cause) {
			failure = String(cause);
		}
	}

	async function saveNow() {
		if (busy) return;
		busy = true;
		failure = '';
		try {
			await invoke('library_backup_save_now');
			await refresh();
			onnotify(T('Библиотека сохранена и проверена.', 'Library saved and verified.'));
		} catch (cause) {
			failure = String(cause);
		} finally {
			busy = false;
		}
	}

	async function prepareRestore() {
		if (busy) return;
		busy = true;
		failure = '';
		prepared = null;
		try {
			prepared = await invoke<string>('library_backup_prepare_restore');
			await refresh();
		} catch (cause) {
			failure = String(cause);
		} finally {
			busy = false;
		}
	}

	async function applyRestore() {
		if (!prepared) return;
		busy = true;
		failure = '';
		try {
			await invoke('library_backup_apply_restore', { id: prepared });
		} catch (cause) {
			failure = String(cause);
			busy = false;
			confirmOpen = false;
		}
	}

	async function toggleAutomatic() {
		if (!status || busy) return;
		const next = !status.automatic;
		try {
			await invoke('library_backup_set_automatic', { enabled: next });
			await refresh();
		} catch (cause) {
			failure = String(cause);
		}
	}

	function when(ms: number | null): string {
		if (!ms) return T('ещё не сохранялась', 'not saved yet');
		const date = new Date(ms);
		return date.toLocaleString(locale === 'ru' ? 'ru-RU' : 'en-GB', {
			day: '2-digit',
			month: 'short',
			hour: '2-digit',
			minute: '2-digit'
		});
	}

	onMount(() => {
		void refresh();
		poll = window.setInterval(() => void refresh(), 1500);
		return () => window.clearInterval(poll);
	});

	const percent = $derived.by(() => {
		const progress = status?.progress;
		if (!progress || progress.total === 0) return 0;
		return Math.min(100, Math.max(0, Math.round((100 * progress.done) / progress.total)));
	});
	const active = $derived(Boolean(status?.running));
</script>

<section class="library-backup" aria-label={T('Резервная копия библиотеки', 'Library backup')}>
	<header>
		<div class="title">
			<Icon name="cloud" size={15} />
			<strong>{T('Резервная копия библиотеки', 'Library backup')}</strong>
			<span class="state" class:verified={Boolean(status?.last_success_ms)}>
				{status?.running
					? T('выполняется', 'running')
					: status?.pending_backup
						? T('ожидает отправки', 'waiting to upload')
						: T('готова', 'ready')}
			</span>
		</div>
		<label class="auto">
			<input
				type="checkbox"
				checked={Boolean(status?.automatic)}
				disabled={!connected || busy}
				onchange={() => void toggleAutomatic()}
			/>
			{T('Автоматически', 'Automatic')}
		</label>
	</header>

	<p class="meta">
		{T('Последняя проверенная копия', 'Last verified backup')}:
		<strong>{when(status?.last_success_ms ?? null)}</strong>
	</p>

	{#if active}
		<div class="progress" role="status" aria-live="polite">
			<progress max="100" value={percent}></progress>
			<span class="percent">{percent}%</span>
			<span class="file">{status?.progress.current || T('подготовка', 'preparing')}</span>
		</div>
	{/if}

	<div class="actions">
		<button
			class="primary"
			disabled={!connected || busy}
			onclick={() => void saveNow()}
		>
			{busy && !prepared ? T('Сохранение…', 'Saving…') : T('Сохранить сейчас', 'Save now')}
		</button>
		<button class="ghost" disabled={!connected || busy} onclick={() => void prepareRestore()}>
			{prepared ? T('Проверить заново', 'Verify again') : T('Восстановить всё', 'Restore everything')}
		</button>
	</div>

	{#if prepared && !confirmOpen}
		<div class="prepared" role="status">
			<p>
				{T(
					'Копия подготовлена и проверена в отдельном каталоге. Текущая библиотека не изменилась.',
					'Backup prepared and verified in a separate folder. The current library is unchanged.'
				)}
			</p>
			<button class="danger-ghost" onclick={() => (confirmOpen = true)}>
				{T('Заменить библиотеку', 'Replace library')}
			</button>
		</div>
	{/if}

	{#if confirmOpen}
		<div class="confirm" role="alertdialog" aria-label={T('Заменить библиотеку?', 'Replace library?')}>
			<p>
				{T(
					'Приложение перезапустится и заменит текущую библиотеку проверенной копией. Прежние файлы сохраняются для отката.',
					'The app restarts and replaces the current library with the verified copy. Previous files are kept for rollback.'
				)}
			</p>
			<div class="confirm-actions">
				<button class="ghost" disabled={busy} onclick={() => (confirmOpen = false)}>
					{T('Отмена', 'Cancel')}
				</button>
				<button class="danger-solid" disabled={busy} onclick={() => void applyRestore()}>
					{busy ? T('Перезапуск…', 'Restarting…') : T('Заменить и перезапустить', 'Replace and restart')}
				</button>
			</div>
		</div>
	{/if}

	{#if failure}
		<p class="error" role="alert">{failure}</p>
	{/if}

	<p class="hint">
		{T(
			'Односторонний бэкап: звук, изображения заметок, расшифровки, спикеры и структура библиотеки. Изменённые файлы заменяются на Диске, неизменённые пропускаются.',
			'One-way backup: audio, note images, transcripts, speakers and library structure. Changed files are replaced on Drive, unchanged ones are skipped.'
		)}
	</p>
</section>

<style>
	.library-backup {
		border: 1px solid var(--border);
		border-radius: 10px;
		background: var(--surface);
		padding: 16px 18px;
		display: flex;
		flex-direction: column;
		gap: 10px;
		max-width: 720px;
	}
	header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
		flex-wrap: wrap;
	}
	.title {
		display: flex;
		align-items: center;
		gap: 8px;
		color: var(--text);
	}
	.title strong {
		font: 600 13.5px var(--sans);
	}
	.state {
		font: 500 11px var(--mono);
		color: var(--muted);
		border: 1px solid var(--border);
		border-radius: 999px;
		padding: 1px 8px;
	}
	.state.verified {
		color: var(--accent-bright);
		border-color: color-mix(in srgb, var(--accent-bright) 45%, var(--border));
	}
	.auto {
		display: inline-flex;
		align-items: center;
		gap: 7px;
		font-size: 12px;
		color: var(--muted);
		cursor: pointer;
	}
	.meta {
		margin: 0;
		font-size: 12.5px;
		color: var(--muted);
	}
	.meta strong {
		color: var(--text);
		font-weight: 500;
	}
	.progress {
		display: flex;
		align-items: center;
		gap: 10px;
		font-size: 12px;
		color: var(--muted);
	}
	.progress progress {
		flex: 1;
		height: 6px;
		accent-color: var(--accent);
	}
	.percent {
		font: 500 11.5px var(--mono);
		color: var(--text);
	}
	.file {
		max-width: 45%;
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
		direction: rtl;
	}
	.actions {
		display: flex;
		gap: 8px;
		flex-wrap: wrap;
	}
	.prepared,
	.confirm {
		border: 1px solid var(--border);
		border-radius: 8px;
		background: var(--surface-2);
		padding: 12px 14px;
		font-size: 12.5px;
		color: var(--text);
	}
	.prepared p,
	.confirm p {
		margin: 0 0 10px;
		line-height: 1.5;
	}
	.confirm-actions {
		display: flex;
		gap: 8px;
		justify-content: flex-end;
	}
	.error {
		margin: 0;
		font-size: 12.5px;
		color: var(--danger, #c4553f);
	}
	.hint {
		margin: 0;
		font-size: 11.5px;
		line-height: 1.5;
		color: var(--muted);
	}
	button.primary,
	button.ghost,
	button.danger-solid,
	button.danger-ghost {
		font: 500 12.5px var(--sans);
		min-height: 32px;
		padding: 0 12px;
		border-radius: 6px;
		cursor: pointer;
	}
	button.primary {
		background: var(--accent);
		color: #fff;
		border: 1px solid var(--accent);
	}
	button.primary:hover:not(:disabled) {
		background: var(--accent-hover);
		border-color: var(--accent-hover);
	}
	button.ghost {
		background: var(--surface-2);
		color: var(--text);
		border: 1px solid var(--border);
	}
	button.ghost:hover:not(:disabled) {
		background: var(--surface-3);
	}
	button.danger-ghost {
		background: transparent;
		color: var(--danger, #c4553f);
		border: 1px solid color-mix(in srgb, var(--danger, #c4553f) 40%, var(--border));
	}
	button.danger-solid {
		background: var(--danger, #c4553f);
		color: #fff;
		border: 1px solid var(--danger, #c4553f);
	}
	button:disabled {
		opacity: 0.5;
		cursor: not-allowed;
	}
	button:focus-visible,
	.auto input:focus-visible {
		outline: 2px solid var(--accent-bright);
		outline-offset: 2px;
	}
</style>
