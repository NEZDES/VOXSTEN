/**
 * VØXSTEN vector icon definitions.
 *
 * All icons are drawn on a 24×24 grid and inherit `currentColor`. There is no
 * icon-font or runtime dependency. Keep new paths on the same optical grid.
 */
export type IconPath = {
	/** SVG path data. */
	d: string;
	/** Paint the path as a solid shape instead of a stroke. */
	filled?: boolean;
};

export type IconDefinition = {
	paths: readonly IconPath[];
	/** Optional optical stroke-width override for dense glyphs. */
	strokeWidth?: number;
};

const close: IconDefinition = {
	paths: [{ d: 'm6 6 12 12' }, { d: 'M18 6 6 18' }]
};

const chevronDown: IconDefinition = {
	paths: [{ d: 'm6 9 6 6 6-6' }]
};

const chevronUp: IconDefinition = {
	paths: [{ d: 'm6 15 6-6 6 6' }]
};

const arrowLeft: IconDefinition = {
	paths: [{ d: 'M19 12H5' }, { d: 'm11 6-6 6 6 6' }]
};

const arrowRight: IconDefinition = {
	paths: [{ d: 'M5 12h14' }, { d: 'm13 6 6 6-6 6' }]
};

const check: IconDefinition = {
	paths: [{ d: 'm5 12.5 4.5 4.5L19 7' }]
};

const plus: IconDefinition = {
	paths: [{ d: 'M12 5v14' }, { d: 'M5 12h14' }]
};

const minus: IconDefinition = {
	paths: [{ d: 'M5 12h14' }]
};

const play: IconDefinition = {
	paths: [{ d: 'M8 5.5v13l10-6.5z', filled: true }]
};

const pause: IconDefinition = {
	paths: [
		{ d: 'M8 5.5h3v13H8z', filled: true },
		{ d: 'M13 5.5h3v13h-3z', filled: true }
	]
};

const record: IconDefinition = {
	paths: [{ d: 'M12 7.5a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9Z', filled: true }]
};

const stop: IconDefinition = {
	paths: [{ d: 'M7 7h10v10H7z', filled: true }]
};

/**
 * Public icon names. The names after the first block are intentional aliases
 * used by common UI states; they resolve to the same geometry.
 */
const iconDefinitions = {
	// Core navigation and capture.
	plus,
	home: {
		paths: [
			{ d: 'M3.5 10.5 12 3.5l8.5 7' },
			{ d: 'M5.5 9.5V20h13V9.5' },
			{ d: 'M9.5 20v-5.5h5V20' }
		]
	},
	history: {
		paths: [
			{ d: 'M3.5 12a8.5 8.5 0 1 0 2.4-5.9' },
			{ d: 'M3.5 4.5V9H8' },
			{ d: 'M12 7.5V12l3 2' }
		]
	},
	compare: {
		paths: [
			{ d: 'M8 4 4 8l4 4' },
			{ d: 'M4 8h10' },
			{ d: 'M16 20l4-4-4-4' },
			{ d: 'M20 16H10' }
		]
	},
	settings: {
		paths: [
			{ d: 'M4 7h5' },
			{ d: 'M13 7h7' },
			{ d: 'M4 12h3' },
			{ d: 'M11 12h9' },
			{ d: 'M4 17h9' },
			{ d: 'M17 17h3' },
			{ d: 'M11 7a2 2 0 1 0 4 0 2 2 0 0 0-4 0Z' },
			{ d: 'M7 12a2 2 0 1 0 4 0 2 2 0 0 0-4 0Z' },
			{ d: 'M13 17a2 2 0 1 0 4 0 2 2 0 0 0-4 0Z' }
		]
	},
	layers: {
		paths: [
			{ d: 'm12 3 8.5 4.7L12 12.4 3.5 7.7 12 3Z' },
			{ d: 'm3.5 12 8.5 4.7 8.5-4.7' },
			{ d: 'm3.5 16.3 8.5 4.7 8.5-4.7' }
		]
	},
	cpu: {
		paths: [
			{ d: 'M7.5 7.5h9v9h-9z' },
			{ d: 'M10 10h4v4h-4z' },
			{ d: 'M9 4v3.5M15 4v3.5M9 16.5V20M15 16.5V20' },
			{ d: 'M4 9h3.5M4 15h3.5M16.5 9H20M16.5 15H20' }
		]
	},
	mic: {
		paths: [
			{ d: 'M12 3.5a3 3 0 0 0-3 3v5a3 3 0 0 0 6 0v-5a3 3 0 0 0-3-3Z' },
			{ d: 'M5.5 11.5a6.5 6.5 0 0 0 13 0' },
			{ d: 'M12 18v3' },
			{ d: 'M9 21h6' }
		]
	},
	speaker: {
		paths: [
			{ d: 'M4 9.5h3.5L12 6v12l-4.5-3.5H4z' },
			{ d: 'M15.5 9a4 4 0 0 1 0 6' },
			{ d: 'M18 6.5a7.5 7.5 0 0 1 0 11' }
		]
	},
	window: {
		paths: [
			{ d: 'M3.5 5.5h17v13h-17z' },
			{ d: 'M3.5 9h17' },
			{ d: 'M6.5 7.25h.01' },
			{ d: 'M9 7.25h.01' }
		]
	},
	upload: {
		paths: [
			{ d: 'M12 16V4' },
			{ d: 'm7 9 5-5 5 5' },
			{ d: 'M4 15v4.5h16V15' }
		]
	},
	file: {
		paths: [
			{ d: 'M6 3.5h8l4 4v13H6z' },
			{ d: 'M14 3.5v4h4' },
			{ d: 'M9 12h6' },
			{ d: 'M9 16h6' }
		]
	},
	check,
	'chevron-right': {
		paths: [{ d: 'm9 5 7 7-7 7' }]
	},
	'chevron-left': {
		paths: [{ d: 'm15 5-7 7 7 7' }]
	},
	play,
	pause,
	volume: {
		paths: [
			{ d: 'M4 9.5h3L11 6v12l-4-3.5H4z' },
			{ d: 'M15 9a4 4 0 0 1 0 6' },
			{ d: 'M17.5 6.5a7.5 7.5 0 0 1 0 11' }
		]
	},
	'skip-back': {
		paths: [{ d: 'M6 5v14' }, { d: 'M18 6 9 12l9 6V6z', filled: true }]
	},
	'skip-forward': {
		paths: [{ d: 'M18 5v14' }, { d: 'M6 6l9 6-9 6V6z', filled: true }]
	},
	sun: {
		paths: [
			{ d: 'M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8Z' },
			{ d: 'M12 2v2M12 20v2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M2 12h2M20 12h2M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4' }
		]
	},
	moon: {
		paths: [{ d: 'M20 14.5A8.5 8.5 0 0 1 9.5 4 8.5 8.5 0 1 0 20 14.5Z' }]
	},
	monitor: {
		paths: [
			{ d: 'M3.5 4.5h17v11h-17z' },
			{ d: 'M8 20h8' },
			{ d: 'M12 15.5V20' }
		]
	},
	globe: {
		paths: [
			{ d: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z' },
			{ d: 'M3.5 12h17' },
			{ d: 'M12 3c2.6 2.5 4 5.5 4 9s-1.4 6.5-4 9c-2.6-2.5-4-5.5-4-9s1.4-6.5 4-9Z' }
		]
	},
	search: {
		paths: [
			{ d: 'M10.5 4a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13Z' },
			{ d: 'm16 16 4.5 4.5' }
		]
	},
	folder: {
		paths: [{ d: 'M3.5 6.5h5.5l2 2h9.5v11h-17z' }]
	},
	download: {
		paths: [
			{ d: 'M12 4v12' },
			{ d: 'm7 11 5 5 5-5' },
			{ d: 'M4 20h16' }
		]
	},
	copy: {
		paths: [{ d: 'M8 8h11v11H8z' }, { d: 'M5 16H4V5h11v1' }]
	},
	more: {
		strokeWidth: 2.8,
		paths: [{ d: 'M6 12h.01' }, { d: 'M12 12h.01' }, { d: 'M18 12h.01' }]
	},
	close,

	// Additional workstation states.
	record,
	stop,
	edit: {
		paths: [
			{ d: 'm4 20 4.4-1.1L19 8.3 15.7 5 5.1 15.6 4 20Z' },
			{ d: 'M13.5 7.2 16.8 10.5' }
		]
	},
	trash: {
		paths: [
			{ d: 'M4 7h16' },
			{ d: 'M9 7V4h6v3' },
			{ d: 'm6 7 1 14h10l1-14' },
			{ d: 'M10 11v6M14 11v6' }
		]
	},
	warning: {
		paths: [
			{ d: 'M12 3.5 21.5 20h-19L12 3.5Z' },
			{ d: 'M12 9v4.5' },
			{ d: 'M12 17h.01' }
		]
	},
	info: {
		paths: [
			{ d: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z' },
			{ d: 'M12 11v5' },
			{ d: 'M12 7.5h.01' }
		]
	},
	refresh: {
		paths: [
			{ d: 'M20 11a8 8 0 0 0-14.7-3.8L3 10' },
			{ d: 'M3 4.5V10h5.5' },
			{ d: 'M4 13a8 8 0 0 0 14.7 3.8L21 14' },
			{ d: 'M21 19.5V14h-5.5' }
		]
	},
	cloud: {
		paths: [{ d: 'M7 18h10a4 4 0 0 0 .6-8 6 6 0 0 0-11.6 1.5A3.5 3.5 0 0 0 7 18Z' }]
	},
	link: {
		paths: [
			{ d: 'M10 13.5a4 4 0 0 0 5.7 0l2.8-2.8a4 4 0 0 0-5.7-5.7L11.5 6.3' },
			{ d: 'M14 10.5a4 4 0 0 0-5.7 0l-2.8 2.8a4 4 0 0 0 5.7 5.7l1.3-1.3' }
		]
	},
	external: {
		paths: [
			{ d: 'M14 4h6v6' },
			{ d: 'M20 4 11 13' },
			{ d: 'M18 14v5H5V6h5' }
		]
	},
	clock: {
		paths: [{ d: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Z' }, { d: 'M12 7v5l3 2' }]
	},
	waveform: {
		paths: [{ d: 'M4 10v4M8 7v10M12 4v16M16 7v10M20 10v4' }]
	},
	headphones: {
		paths: [
			{ d: 'M4 14v-2a8 8 0 0 1 16 0v2' },
			{ d: 'M4 14h2.5v5H5.5A1.5 1.5 0 0 1 4 17.5z' },
			{ d: 'M20 14h-2.5v5h1a1.5 1.5 0 0 0 1.5-1.5z' }
		]
	},
	grid: {
		paths: [
			{ d: 'M4 4h7v7H4z' },
			{ d: 'M13 4h7v7h-7z' },
			{ d: 'M4 13h7v7H4z' },
			{ d: 'M13 13h7v7h-7z' }
		]
	},
	list: {
		paths: [
			{ d: 'M9 6h11M9 12h11M9 18h11' },
			{ d: 'M4.5 6h.01M4.5 12h.01M4.5 18h.01' }
		]
	},

	// Aliases.
	x: close,
	'chevron-down': chevronDown,
	'chevron-up': chevronUp,
	'arrow-left': arrowLeft,
	'arrow-right': arrowRight,
	minus
} satisfies Record<string, IconDefinition>;

export type IconName = keyof typeof iconDefinitions;

/**
 * Widened lookup table: keys stay a literal union, values expose the common
 * `IconDefinition` shape so component access is type-safe.
 */
export const icons: Record<IconName, IconDefinition> = iconDefinitions;

export const iconNames = Object.keys(icons) as IconName[];
