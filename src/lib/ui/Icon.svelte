<script lang="ts">
	import { icons, type IconName } from './icons';

	type Props = {
		/** Icon name from the shared vector set. */
		name: IconName;
		/** Rendered edge length in pixels (or any CSS length). */
		size?: number | string;
		/** Optional optical stroke-width override. */
		strokeWidth?: number;
		/** Accessible name. Omit for decorative icons inside labelled controls. */
		label?: string;
		/** Tooltip/accessible fallback when `label` is not supplied. */
		title?: string;
		class?: string;
	};

	let { name, size = 18, strokeWidth, label, title, class: className = '' }: Props = $props();

	let icon = $derived(icons[name] ?? icons.more);
	let accessibleName = $derived(label ?? title ?? '');
</script>

<svg
	class="vx-icon {className}"
	width={size}
	height={size}
	viewBox="0 0 24 24"
	fill="none"
	stroke="currentColor"
	stroke-width={strokeWidth ?? icon.strokeWidth ?? 1.7}
	stroke-linecap="round"
	stroke-linejoin="round"
	role={accessibleName ? 'img' : undefined}
	aria-hidden={accessibleName ? undefined : 'true'}
	aria-label={accessibleName || undefined}
	focusable="false"
>
	{#if accessibleName}<title>{accessibleName}</title>{/if}
	{#each icon.paths as path}
		<path
			d={path.d}
			fill={path.filled ? 'currentColor' : 'none'}
			stroke={path.filled ? 'none' : 'currentColor'}
		/>
	{/each}
</svg>

<style>
	.vx-icon {
		display: block;
		flex: none;
		overflow: visible;
	}
</style>
