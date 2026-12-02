/** Russian/English count wording for recordings. Keeps 1 запись / 2 записи / 5 записей correct. */
export function recordingCount(count: number, locale: 'ru' | 'en'): string {
	if (locale !== 'ru') return `${count} ${count === 1 ? 'recording' : 'recordings'}`;
	const mod10 = count % 10;
	const mod100 = count % 100;
	const word = mod10 === 1 && mod100 !== 11 ? 'запись'
		: mod10 >= 2 && mod10 <= 4 && !(mod100 >= 12 && mod100 <= 14) ? 'записи'
			: 'записей';
	return `${count} ${word}`;
}
