<script lang="ts">
	import type { Snippet } from 'svelte';
	let { label, title, variant = 'footer', children, trigger, items, value, onchange, disabled = false }: { label: string; title?: string; variant?: 'header' | 'footer' | 'primary' | 'select'; children?: Snippet; trigger?: Snippet; items?: { value: string; label: string }[]; value?: string; onchange?: (value: string) => void; disabled?: boolean } = $props();
</script>

<details class:header={variant === 'header'} class:primary={variant === 'primary'} class:select={variant === 'select'}>
	<summary aria-label={label} aria-disabled={disabled} {title} onclick={(event) => { if (disabled) event.preventDefault(); }}>{#if trigger}{@render trigger()}{:else}<span class="selected-label">{items?.find((item) => item.value === value)?.label ?? value ?? label}</span><svg class="chevron" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="m6 9 6 6 6-6"/></svg>{/if}</summary>
	<div class="menu" onclick={(event) => { if ((event.target as Element).closest('button,a')) event.currentTarget.closest('details')!.open = false; }} onkeydown={() => {}} role="presentation">{#if items}{#each items as item}<button type="button" aria-current={item.value === value ? 'true' : undefined} onclick={() => onchange?.(item.value)}>{item.label}</button>{/each}{:else if children}{@render children()}{/if}</div>
</details>

<style>
	details { position:relative; }
	summary { list-style:none; cursor:pointer; display:inline-flex; align-items:center; justify-content:center; gap:8px; min-height:var(--control); box-sizing:border-box; padding:7px 12px; border:1px solid var(--border); border-radius:var(--radius-sm); background:var(--surface-3); color:var(--text); font-family:var(--sans); font-size:13px; font-weight:600; line-height:18px; box-shadow:inset 0 1px 0 var(--hairline); transition:background 120ms,border-color 120ms; }
	summary::-webkit-details-marker { display:none; }
	.header summary { width:38px; padding:0; font-size:18px; }
	summary:hover:not([aria-disabled="true"]) { background:var(--surface-3);border-color:var(--muted); }
	summary:focus-visible { outline:2px solid var(--accent-bright);outline-offset:3px; }
	summary[aria-disabled="true"] { opacity:.45;cursor:not-allowed; }
	.primary summary { background:var(--accent); color:#fff; border-color:var(--accent); }
	.primary summary:hover:not([aria-disabled="true"]) { background:var(--accent-hover);border-color:var(--accent-hover); }
	.select { width:100%; min-width:0; max-width:100%; }
	.select summary { width:100%; justify-content:space-between; font-weight:400; overflow:hidden; }
	.selected-label { min-width:0; overflow:hidden; white-space:nowrap; text-overflow:ellipsis; text-align:left; }
	.chevron { flex:none; }
	.header summary { line-height:1; }
	.select summary[aria-disabled="true"] { opacity:.55; cursor:not-allowed; }
	.select .menu { top:calc(100% + 4px); bottom:auto; right:0; min-width:100%; box-sizing:border-box; max-height:240px; overflow:auto; }
	.menu { position:absolute; z-index:50; bottom:calc(100% + 6px); left:0; min-width:210px; max-width:min(360px,calc(100vw - 36px)); max-height:min(360px,60dvh); overflow:auto; display:flex; flex-direction:column; gap:2px; padding:4px; background:var(--surface); border:1px solid var(--border); border-radius:var(--radius-md); box-shadow:var(--shadow-pop); }
	.header .menu { top:calc(100% + 6px); bottom:auto; left:auto; right:0; min-width:160px; }
	.menu :global(button) { display:block; width:100%; min-height:38px; height:auto; padding:8px 10px; border:0 !important; border-radius:5px; background:transparent; color:var(--text); text-align:left; font-family:var(--sans); font-size:13px; font-weight:500; line-height:18px; cursor:pointer; white-space:normal; }
	.menu :global(button:hover), .menu :global(button:focus-visible) { background:var(--accent-soft); }
	.menu :global(button:focus-visible) { outline:2px solid var(--accent-bright); outline-offset:-2px; }
	@media(max-width:740px){summary,.menu :global(button){min-height:44px}.menu{max-width:calc(100vw - 36px)}}
	@media(prefers-reduced-motion:reduce){summary{transition:none}}
</style>
