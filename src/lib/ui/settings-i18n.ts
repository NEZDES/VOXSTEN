// RU/EN strings for the settings workspace. Pure data — no runtime dependencies.
type Pair = { ru: string; en: string };
export const s = {
	settings: { ru: 'Настройки', en: 'Settings' },
	workstationSettings: { ru: 'Настройки рабочей станции', en: 'Workstation settings' },
	intro: { ru: 'Настройки применяются сразу. Изменения сохраняются кнопкой «Сохранить» внизу.', en: 'Settings apply immediately. Use Save at the bottom to persist changes.' },
	workspace: { ru: 'Рабочее пространство', en: 'Workspace' },
	sectionAppearance: { ru: 'Оформление', en: 'Appearance' },
	sectionRecognition: { ru: 'Модели распознавания', en: 'Recognition models' },
	sectionRuntime: { ru: 'Среда выполнения', en: 'Runtime' },
	sectionExternal: { ru: 'Внешние сервисы', en: 'External services' },
	sectionBehavior: { ru: 'Запись и поведение', en: 'Workflow & behavior' },
	sectionSummary: { ru: 'Саммаризация', en: 'Summarization' },
	sectionData: { ru: 'Данные и о программе', en: 'Data & About' },
	close: { ru: 'Закрыть', en: 'Close' },
	save: { ru: 'Сохранить', en: 'Save' },
	cancel: { ru: 'Отмена', en: 'Cancel' },
	unsaved: { ru: 'Есть несохранённые изменения', en: 'Unsaved changes' },
	allSaved: { ru: 'Все изменения сохранены', en: 'All changes saved' },
	beta: { ru: 'BETA', en: 'BETA' }
} satisfies Record<string, Pair>;

export type SettingsLocale = 'ru' | 'en';
export function tr(pair: Pair, locale: SettingsLocale): string {
	return locale === 'ru' ? pair.ru : pair.en;
}
