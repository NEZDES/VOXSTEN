/**
 * Persisted interface scale for the workstation.
 *
 * `auto` is viewport-fluid (see adaptive.css). Manual factors pin the desktop
 * baseline. Values are stored as strings so `localStorage` round-trips without
 * coercion surprises and the DOM carries the same vocabulary in
 * `documentElement.dataset.uiScale`.
 */
export const UI_SCALE_STORAGE_KEY = 'voxsten-ui-scale';

export const UI_SCALE_VALUES = ['auto', '100', '110', '125', '150'] as const;

export type UiScale = (typeof UI_SCALE_VALUES)[number];

export const DEFAULT_UI_SCALE: UiScale = 'auto';

export function isUiScale(value: unknown): value is UiScale {
	return typeof value === 'string' && (UI_SCALE_VALUES as readonly string[]).includes(value);
}

export function normalizeUiScale(value: unknown): UiScale {
	return isUiScale(value) ? value : DEFAULT_UI_SCALE;
}

/** Read the persisted scale. SSR-safe: returns `auto` without a document. */
export function loadUiScale(): UiScale {
	if (typeof window === 'undefined') return DEFAULT_UI_SCALE;
	try {
		return normalizeUiScale(window.localStorage.getItem(UI_SCALE_STORAGE_KEY));
	} catch {
		return DEFAULT_UI_SCALE;
	}
}

/** Persist a normalized scale. Returns the value actually stored. */
export function saveUiScale(value: UiScale): UiScale {
	const next = normalizeUiScale(value);
	if (typeof window === 'undefined') return next;
	try {
		window.localStorage.setItem(UI_SCALE_STORAGE_KEY, next);
	} catch {
		/* Private mode / quota: the in-memory selection still applies. */
	}
	return next;
}

/**
 * Publish the scale to CSS via `data-ui-scale`. Styling stays in adaptive.css;
 * this function only sets the attribute. SSR-safe and idempotent.
 */
export function applyUiScale(value: UiScale): UiScale {
	const next = normalizeUiScale(value);
	if (typeof document === 'undefined') return next;
	document.documentElement.dataset.uiScale = next;
	return next;
}
