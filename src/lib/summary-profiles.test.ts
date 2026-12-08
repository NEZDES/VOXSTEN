import { describe, expect, it } from 'vitest';
import {
	PROVIDER_PRESETS,
	buildDiagnostics,
	clampProfile,
	duplicateProfile,
	filterModels,
	mergePromptPresets,
	newProfile,
	parseSummaryEvent,
	resolveRunPrompt,
	type PromptPreset,
	type SummaryMetrics
} from './summary-profiles.ts';

const preset = (id: string, prompt: string, builtin = true): PromptPreset => ({
	id,
	name_ru: id,
	name_en: id,
	prompt,
	builtin
});

describe('summary profiles', () => {
	it('ships the six connection presets and a fresh profile with backend defaults', () => {
		expect(PROVIDER_PRESETS.map((entry) => entry.id)).toEqual(['openrouter', 'nvidia_nim', 'cheapvibecode', 'ollama', 'lm_studio', 'custom']);
		const profile = newProfile('ollama');
		expect(profile).toMatchObject({ kind: 'ollama', endpoint: 'http://127.0.0.1:11434', max_tokens: 8192, timeout_secs: 300, has_key: false });
	});

	it('duplicates a profile without copying the stored key', () => {
		const source = { ...newProfile('openrouter'), has_key: true, name: 'Work' };
		const copy = duplicateProfile(source, 'en', 'copy-id');
		expect(copy).toMatchObject({ id: 'copy-id', name: 'Work (copy)', has_key: false, endpoint: source.endpoint });
		expect(source.has_key).toBe(true);
	});

	it('clamps invalid numbers and preserves an explicitly saved legacy value', () => {
		const clamped = clampProfile({ ...newProfile('custom'), temperature: 9, max_tokens: Number.NaN, timeout_secs: 1 });
		expect(clamped.temperature).toBe(2);
		expect(clamped.max_tokens).toBe(8192);
		expect(clamped.timeout_secs).toBe(15);
		expect(clampProfile({ ...newProfile('custom'), max_tokens: 4096 }).max_tokens).toBe(4096);
	});

	it('merges built-ins ahead of user prompts and ignores duplicate ids', () => {
		const merged = mergePromptPresets([preset('brief', 'B'), preset('meeting', 'M')], [preset('brief', 'overridden'), preset('mine', 'X', false)]);
		expect(merged.map((entry) => entry.id)).toEqual(['brief', 'meeting', 'mine']);
		expect(merged[0].prompt).toBe('B');
		expect(merged[2].builtin).toBe(false);
	});

	it('resolves the run prompt from the named preset or custom text', () => {
		const presets = [preset('brief', 'BRIEF'), preset('mine', 'MINE', false)];
		expect(resolveRunPrompt(presets, 'brief', 'ignored')).toBe('BRIEF');
		expect(resolveRunPrompt(presets, 'custom', '  typed  ')).toBe('typed');
		expect(resolveRunPrompt(presets, 'missing', 'fallback')).toBe('fallback');
	});

	it('filters models but always keeps the current value visible', () => {
		expect(filterModels(['qwen3:4b', 'llama3:8b', 'qwen3:4b'], 'QWEN', 'saved-model')).toEqual(['saved-model', 'qwen3:4b']);
		expect(filterModels([], '', 'saved-model')).toEqual(['saved-model']);
	});

	it('parses stream events with the operation id and ignores unknown payloads', () => {
		expect(parseSummaryEvent({ id: 'tx-1', kind: 'delta', text: 'hi' })).toEqual({ id: 'tx-1', kind: 'delta', text: 'hi' });
		expect(parseSummaryEvent({ kind: 'delta', text: 'no id' })).toBeNull();
		expect(parseSummaryEvent({ id: 'tx-1', kind: 'unknown' })).toBeNull();
	});

	it('builds diagnostics without transcript text, streamed deltas or keys', () => {
		const metrics: SummaryMetrics = {
			provider: 'ollama', model: 'qwen3.5:4b', strategy: 'single', chunks: 1, chunk_index: 0,
			request_ms: 120, ttft_ms: 40, tokens_per_second: 12.5, input_tokens: 10, output_tokens: 20,
			reasoning_tokens: null, finish_reason: 'stop', http_status: 200, retry: 0, truncated: false
		};
		const text = buildDiagnostics({
			operation: 'summarize · meeting.wav',
			profile: { ...newProfile('openrouter'), endpoint: 'https://user:pass@example.test/v1?key=sk-aaaaaaaaaaaa' },
			metrics,
			logs: [{ at: 0, text: 'retry with sk-aaaaaaaaaaaa' }],
			error: 'auth failed for sk-aaaaaaaaaaaa'
		});
		expect(text).toContain('HTTP 200');
		expect(text).toContain('[redacted]');
		expect(text).toContain('https://example.test/v1');
		expect(text).not.toContain('user:pass');
		expect(text).not.toContain('sk-aaaaaaaaaaaa');
		expect(text).not.toContain('key=');
	});
});
