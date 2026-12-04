import type { IconName } from './icons';

/** The five capture modes the live backend actually implements. */
export type CaptureSource =
	| 'microphone'
	| 'system'
	| 'application'
	| 'system_and_microphone'
	| 'application_and_microphone';

/**
 * Home also renders an import source. `file` is not a capture mode: it routes
 * to the file picker and never reaches `start_live`.
 */
export type CaptureSourceChoice = CaptureSource | 'file';

export type CaptureLocale = 'ru' | 'en';

export type CaptureSourceDescriptor = {
	id: CaptureSource;
	icon: IconName;
	label: Record<CaptureLocale, string>;
	hint: Record<CaptureLocale, string>;
	/** Captures a microphone track. */
	hasMicrophone: boolean;
	/** Captures the current default system output. */
	hasSystem: boolean;
	/** Requires a selected application/process. */
	usesApplication: boolean;
};

/**
 * Canonical ordering for the Home tile grid (3 + 2 on desktop) and the source
 * select. Labels are the mode identity: application names belong in a detail,
 * never in place of the "+ microphone" suffix.
 */
export const CAPTURE_SOURCES: readonly CaptureSourceDescriptor[] = [
	{
		id: 'microphone',
		icon: 'mic',
		label: { ru: 'Микрофон', en: 'Microphone' },
		hint: { ru: 'Ваш голос и комната', en: 'Your voice and the room' },
		hasMicrophone: true,
		hasSystem: false,
		usesApplication: false
	},
	{
		id: 'system',
		icon: 'speaker',
		label: { ru: 'Системный звук', en: 'System audio' },
		hint: { ru: 'Всё, что звучит на устройстве', en: 'Everything playing on your device' },
		hasMicrophone: false,
		hasSystem: true,
		usesApplication: false
	},
	{
		id: 'system_and_microphone',
		icon: 'waveform',
		label: { ru: 'Система + микрофон', en: 'System + microphone' },
		hint: { ru: 'Системный звук и ваш голос', en: 'Device audio and your voice' },
		hasMicrophone: true,
		hasSystem: true,
		usesApplication: false
	},
	{
		id: 'application',
		icon: 'window',
		label: { ru: 'Приложение', en: 'Application' },
		hint: { ru: 'Звук выбранного приложения', en: 'Audio from one application' },
		hasMicrophone: false,
		hasSystem: false,
		usesApplication: true
	},
	{
		id: 'application_and_microphone',
		icon: 'layers',
		label: { ru: 'Приложение + микрофон', en: 'Application + microphone' },
		hint: { ru: 'Звук приложения и ваш голос', en: 'Application audio and your voice' },
		hasMicrophone: true,
		hasSystem: false,
		usesApplication: true
	}
];

const CAPTURE_SOURCE_IDS = new Set<string>(CAPTURE_SOURCES.map((source) => source.id));

export function isCaptureSource(value: unknown): value is CaptureSource {
	return typeof value === 'string' && CAPTURE_SOURCE_IDS.has(value);
}

function descriptor(source: CaptureSourceChoice): CaptureSourceDescriptor | undefined {
	if (source === 'file') return undefined;
	return CAPTURE_SOURCES.find((item) => item.id === source);
}

export function sourceHasMicrophone(source: CaptureSourceChoice): boolean {
	return descriptor(source)?.hasMicrophone ?? false;
}

export function sourceHasSystem(source: CaptureSourceChoice): boolean {
	return descriptor(source)?.hasSystem ?? false;
}

export function sourceUsesApplication(source: CaptureSourceChoice): boolean {
	return descriptor(source)?.usesApplication ?? false;
}

export function captureSourceLabel(source: CaptureSourceChoice, locale: CaptureLocale): string {
	if (source === 'file') return locale === 'ru' ? 'Файл' : 'File';
	return descriptor(source)?.label[locale] ?? (locale === 'ru' ? 'Не выбран' : 'Not selected');
}

/**
 * Secondary line for the global bar. Keeps the mode label intact while naming
 * the concrete application (or the honest default output device).
 */
export function captureSourceDetail(
	source: CaptureSourceChoice,
	locale: CaptureLocale,
	applicationName?: string | null
): string {
	const app = descriptor(source)?.usesApplication ?? false;
	if (app) {
		const name = applicationName?.trim();
		if (name) return name;
		return locale === 'ru' ? 'Приложение не выбрано' : 'No application selected';
	}
	if (sourceHasSystem(source)) {
		return locale === 'ru' ? 'Устройство вывода по умолчанию' : 'Default output device';
	}
	return '';
}