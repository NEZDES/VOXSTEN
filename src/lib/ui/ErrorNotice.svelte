<script lang="ts">
	let { error, locale, message }: { error: string; locale: 'ru' | 'en'; message?: string } = $props();
	let technical = $derived(error.length > 180 || /[\r\n]|(?:[A-Z]:\\)|(?:\.dll\b)|(?:backtrace|ExecutionProvider|Traceback|panic|0x[0-9a-f]{6})/i.test(error));
	let summary = $derived(message || (technical ? (locale === 'ru' ? 'Не удалось выполнить действие.' : 'The action could not be completed.') : error));
</script>

<div class="error-notice">
	<span>{summary}</span>
	{#if technical || message}<details class="technical-details"><summary>{locale === 'ru' ? 'Технические детали' : 'Technical details'}</summary><pre>{error}</pre></details>{/if}
</div>

<style>
.error-notice{min-width:0;max-width:100%;font-size:13px;overflow-wrap:anywhere}.error-notice>span{display:block;font-weight:600}.technical-details{margin-top:8px;font-size:12px}.technical-details summary{cursor:pointer;color:var(--muted);background:none;min-height:28px}.technical-details pre{white-space:pre-wrap;overflow-wrap:anywhere;max-height:240px;overflow:auto;text-align:left;font:11px/1.6 var(--mono);color:var(--display-text);padding:12px;border:1px solid var(--display-border);border-radius:var(--radius-sm);background:var(--display-bg)}
</style>
