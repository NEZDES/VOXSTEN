/** UI-owned translations for stable built-in catalogue identifiers.
 * User-defined names and unknown entries remain unchanged. No engine metadata is modified.
 */
const englishProfiles: Record<string, string> = {
	russian_fast: 'Russian · fast', russian_ultra: 'Russian · full precision',
	russian_readable: 'Russian · readable', multilingual: 'Multilingual',
	it_mixed: 'Technical conversations', meeting: 'Meeting', meetings: 'Meetings',
	voice_message: 'Voice message', private_offline: 'Private · offline', custom: 'Custom'
};
const englishModels: Record<string, string> = {
	'v3_e2e_ctc.int8': 'Everyday Russian speech and meetings with native punctuation and a smaller memory footprint. Check noise and mixed-language speech on your own recordings.',
	'v3_e2e_ctc.fp32': 'The same end-to-end CTC model with full-precision weights and native punctuation. Uses more memory; an accuracy improvement over INT8 has not been measured.',
	'v3_ctc.int8': 'Compact Russian CTC for quick drafts. No native punctuation: use local rules or the separate proofread workflow.',
	'v3_ctc.fp32': 'Full-precision Russian CTC for comparison with INT8. Uses more memory and has no native punctuation or measured accuracy advantage.',
	'multilingual_ctc.int8': 'Compact multilingual recognition. No native punctuation; language coverage and quality have not been independently verified.',
	'multilingual_large_ctc.int8': 'A larger multilingual model when the compact version is not sufficient. Uses more memory; no native punctuation. Language coverage and quality are not verified.',
	'v3_rnnt.fp32': 'Russian RNNT as an alternative to CTC. Requires the onnx-asr sidecar with Python 3.10–3.13 or Docker. No native punctuation.',
	'v3_e2e_rnnt.fp32': 'Russian end-to-end RNNT with native punctuation. Requires the onnx-asr sidecar with Python 3.10–3.13 or Docker; install its environment in Runtime first.'
};
const russianModelTitles: Record<string, string> = {
	'v3_e2e_ctc.int8': 'Стандарт · Русский E2E CTC (INT8)',
	'v3_e2e_ctc.fp32': 'Полная точность · Русский E2E CTC (FP32)',
	'v3_ctc.int8': 'Компактная · Русский CTC (INT8)',
	'v3_ctc.fp32': 'Полная точность · Русский CTC (FP32)',
	'multilingual_ctc.int8': 'Компактная · Мультиязычный CTC (INT8)',
	'multilingual_large_ctc.int8': 'Расширенная · Мультиязычный CTC (INT8)',
	'v3_rnnt.fp32': 'Русский RNNT (FP32)',
	'v3_e2e_rnnt.fp32': 'Русский E2E RNNT (FP32)'
};
const englishModelTitles: Record<string, string> = {
	'v3_e2e_ctc.int8': 'Standard · Russian E2E CTC (INT8)',
	'v3_e2e_ctc.fp32': 'Full precision · Russian E2E CTC (FP32)',
	'v3_ctc.int8': 'Compact · Russian CTC (INT8)',
	'v3_ctc.fp32': 'Full precision · Russian CTC (FP32)',
	'multilingual_ctc.int8': 'Compact · Multilingual CTC (INT8)',
	'multilingual_large_ctc.int8': 'Large · Multilingual CTC (INT8)',
	'v3_rnnt.fp32': 'Russian RNNT (FP32)',
	'v3_e2e_rnnt.fp32': 'Russian E2E RNNT (FP32)'
};
export function profileLabel(id: string, locale: 'ru' | 'en', original: string): string {
	return locale === 'en' ? englishProfiles[id] ?? original : original;
}
export function modelTitle(id: string, locale: 'ru' | 'en', fallback = ''): string {
	const table = locale === 'en' ? englishModelTitles : russianModelTitles;
	return table[id] ?? (fallback || id);
}
export function modelDescription(id: string, locale: 'ru' | 'en', original = ''): string {
	return locale === 'en' ? englishModels[id] ?? original : original;
}
