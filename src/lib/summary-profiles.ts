// Summary provider profiles (settings v2) — pure helpers shared by the
// settings panel, the recording workspace and tests. No Tauri imports here so
// the logic stays unit-testable.

export type SummaryKind = 'api' | 'ollama' | 'gguf';
export type ThinkingLevel = 'default' | 'off' | 'low' | 'medium' | 'high';
export type ChunkStrategy = 'auto' | 'single' | 'chunked';

export type SummaryProfile = {
	id: string;
	name: string;
	preset: string;
	kind: SummaryKind;
	endpoint: string;
	model: string;
	model_path: string;
	temperature: number;
	max_tokens: number;
	context_tokens: number;
	timeout_secs: number;
	thinking: ThinkingLevel;
	chunk_strategy: ChunkStrategy;
	has_key: boolean;
};

export type PromptPreset = {
	id: string;
	name_ru: string;
	name_en: string;
	prompt: string;
	builtin: boolean;
};

export type SummarySettings = {
	version: number;
	active_profile_id: string;
	profiles: SummaryProfile[];
	prompt_presets: PromptPreset[];
	active_prompt_preset: string;
	custom_prompt: string;
	auto_summarize: boolean;
};

export type ProviderPreset = {
	id: string;
	name: string;
	name_ru: string;
	kind: SummaryKind;
	endpoint: string;
	model: string;
	context_tokens: number;
};

/** Connection presets mirrored from the Rust `PROVIDER_PRESETS` list. */
export const PROVIDER_PRESETS: ProviderPreset[] = [
	{ id: 'openrouter', name: 'OpenRouter', name_ru: 'OpenRouter', kind: 'api', endpoint: 'https://openrouter.ai/api/v1', model: 'openai/gpt-4o-mini', context_tokens: 32_768 },
	{ id: 'nvidia_nim', name: 'NVIDIA NIM', name_ru: 'NVIDIA NIM', kind: 'api', endpoint: 'https://integrate.api.nvidia.com/v1', model: 'meta/llama-3.3-70b-instruct', context_tokens: 32_768 },
	{ id: 'cheapvibecode', name: 'CheapVibeCode', name_ru: 'CheapVibeCode', kind: 'api', endpoint: 'https://ru.cheapvibecode.ru/v1', model: 'gpt-6.1-sol', context_tokens: 131_072 },
	{ id: 'ollama', name: 'Ollama (local)', name_ru: 'Ollama (локально)', kind: 'ollama', endpoint: 'http://127.0.0.1:11434', model: 'qwen3.5:4b', context_tokens: 32_768 },
	{ id: 'lm_studio', name: 'LM Studio (local)', name_ru: 'LM Studio (локально)', kind: 'api', endpoint: 'http://127.0.0.1:1234/v1', model: '', context_tokens: 32_768 },
	{ id: 'custom', name: 'Custom provider', name_ru: 'Свой провайдер', kind: 'api', endpoint: '', model: '', context_tokens: 32_768 }
];

export const THINKING_LEVELS: ThinkingLevel[] = ['default', 'off', 'low', 'medium', 'high'];
export const CHUNK_STRATEGIES: ChunkStrategy[] = ['auto', 'single', 'chunked'];

export function providerPreset(id: string): ProviderPreset | undefined {
	return PROVIDER_PRESETS.find((preset) => preset.id === id);
}

export function presetLabel(preset: ProviderPreset, locale: string): string {
	return locale === 'ru' ? preset.name_ru : preset.name;
}

export function newId(): string {
	const uuid = globalThis.crypto?.randomUUID?.();
	return uuid ? uuid.replace(/[^A-Za-z0-9_-]/g, '').slice(0, 64) : `p${Date.now().toString(36)}${Math.random().toString(36).slice(2, 8)}`;
}

export function newProfile(presetId: string, id = newId()): SummaryProfile {
	const preset = providerPreset(presetId) ?? PROVIDER_PRESETS[5];
	return {
		id,
		name: preset.name,
		preset: preset.id,
		kind: preset.kind,
		endpoint: preset.endpoint,
		model: preset.model,
		model_path: '',
		temperature: 0.2,
		max_tokens: 8192,
		context_tokens: preset.context_tokens,
		timeout_secs: 300,
		thinking: 'default',
		chunk_strategy: 'auto',
		has_key: false
	};
}

/** A duplicate never copies the credential: keys stay per profile id. */
export function duplicateProfile(profile: SummaryProfile, locale = 'ru', id = newId()): SummaryProfile {
	return {
		...profile,
		id,
		name: `${profile.name} (${locale === 'ru' ? 'копия' : 'copy'})`.slice(0, 120),
		has_key: false
	};
}

export function clampProfile(profile: SummaryProfile): SummaryProfile {
	const number = (value: number, fallback: number) => (Number.isFinite(value) ? value : fallback);
	return {
		...profile,
		name: profile.name.trim().slice(0, 120) || providerPreset(profile.preset)?.name || profile.name,
		temperature: Math.min(2, Math.max(0, number(profile.temperature, 0.2))),
		max_tokens: Math.min(65_536, Math.max(128, Math.round(number(profile.max_tokens, 8192)))),
		context_tokens: Math.min(2_000_000, Math.max(2_048, Math.round(number(profile.context_tokens, 32_768)))),
		timeout_secs: Math.min(1_800, Math.max(15, Math.round(number(profile.timeout_secs, 300)))),
		thinking: THINKING_LEVELS.includes(profile.thinking) ? profile.thinking : 'default',
		chunk_strategy: CHUNK_STRATEGIES.includes(profile.chunk_strategy) ? profile.chunk_strategy : 'auto'
	};
}

export function defaultSummarySettings(): SummarySettings {
	const profile = newProfile('ollama', 'default-ollama');
	return {
		version: 2,
		active_profile_id: profile.id,
		profiles: [profile],
		prompt_presets: [],
		active_prompt_preset: 'brief',
		custom_prompt: '',
		auto_summarize: false
	};
}

/** Built-ins always win; stored presets are user prompts and keep their ids. */
export function mergePromptPresets(builtin: PromptPreset[], stored: PromptPreset[]): PromptPreset[] {
	const merged = builtin.map((preset) => ({ ...preset, builtin: true }));
	const seen = new Set(merged.map((preset) => preset.id));
	for (const preset of stored) {
		if (preset.builtin || !preset.id || !preset.prompt.trim() || seen.has(preset.id)) continue;
		seen.add(preset.id);
		merged.push({ ...preset, builtin: false });
	}
	return merged;
}

export function customPromptPresets(presets: PromptPreset[]): PromptPreset[] {
	return presets.filter((preset) => !preset.builtin);
}

export function promptLabel(preset: PromptPreset, locale: string): string {
	return locale === 'ru' ? preset.name_ru : preset.name_en;
}

/** Prompt for one run: explicit preset text, then custom text, then nothing. */
export function resolveRunPrompt(presets: PromptPreset[], presetId: string, customText: string): string {
	if (presetId !== 'custom') {
		const preset = presets.find((entry) => entry.id === presetId);
		if (preset?.prompt.trim()) return preset.prompt;
	}
	return customText.trim();
}

/** Model list for the pickers: always keep the current value visible. */
export function filterModels(models: string[], query: string, current: string): string[] {
	const needle = query.trim().toLowerCase();
	const seen = new Set<string>();
	const result: string[] = [];
	for (const [index, model] of [current, ...models].entries()) {
		const value = model.trim();
		if (!value || seen.has(value)) continue;
		seen.add(value);
		if (index === 0 || !needle || value.toLowerCase().includes(needle)) result.push(value);
	}
	return result;
}

// ------------------------------------------------------------------ events

export type SummaryMetrics = {
	provider: string;
	model: string;
	strategy: string;
	chunks: number;
	chunk_index: number;
	request_ms: number;
	ttft_ms: number | null;
	tokens_per_second: number | null;
	input_tokens: number | null;
	output_tokens: number | null;
	reasoning_tokens: number | null;
	finish_reason: string | null;
	http_status: number | null;
	retry: number;
	truncated: boolean;
};

export type SummaryEvent =
	| { id: string; kind: 'stage'; stage: string; index: number; total: number; message: string }
	| { id: string; kind: 'delta'; text: string }
	| { id: string; kind: 'reasoning'; text: string }
	| { id: string; kind: 'metrics'; metrics: SummaryMetrics }
	| { id: string; kind: 'log'; level: string; message: string };

/** Tolerant parser: unknown payloads are ignored instead of throwing. */
export function parseSummaryEvent(payload: unknown): SummaryEvent | null {
	if (!payload || typeof payload !== 'object') return null;
	const value = payload as Record<string, unknown>;
	const id = typeof value.id === 'string' ? value.id : '';
	if (!id) return null;
	switch (value.kind) {
		case 'delta':
			return { id, kind: 'delta', text: String(value.text ?? '') };
		case 'reasoning':
			return { id, kind: 'reasoning', text: String(value.text ?? '') };
		case 'stage':
			return {
				id,
				kind: 'stage',
				stage: String(value.stage ?? ''),
				index: Number(value.index ?? 0),
				total: Number(value.total ?? 0),
				message: String(value.message ?? '')
			};
		case 'log':
			return { id, kind: 'log', level: String(value.level ?? 'info'), message: String(value.message ?? '') };
		case 'metrics':
			return {
				id,
				kind: 'metrics',
				metrics: {
					provider: String(value.provider ?? ''),
					model: String(value.model ?? ''),
					strategy: String(value.strategy ?? ''),
					chunks: Number(value.chunks ?? 0),
					chunk_index: Number(value.chunk_index ?? 0),
					request_ms: Number(value.request_ms ?? 0),
					ttft_ms: value.ttft_ms == null ? null : Number(value.ttft_ms),
					tokens_per_second: value.tokens_per_second == null ? null : Number(value.tokens_per_second),
					input_tokens: value.input_tokens == null ? null : Number(value.input_tokens),
					output_tokens: value.output_tokens == null ? null : Number(value.output_tokens),
					reasoning_tokens: value.reasoning_tokens == null ? null : Number(value.reasoning_tokens),
					finish_reason: value.finish_reason == null ? null : String(value.finish_reason),
					http_status: value.http_status == null ? null : Number(value.http_status),
					retry: Number(value.retry ?? 0),
					truncated: value.truncated === true
				}
			};
		default:
			return null;
	}
}

export function metricsLines(metrics: SummaryMetrics): string[] {
	const lines = [
		`${metrics.provider} · ${metrics.model}`,
		`${metrics.strategy} · ${metrics.chunk_index + 1}/${Math.max(1, metrics.chunks)} · ${metrics.request_ms} ms`
	];
	if (metrics.ttft_ms != null) lines.push(`TTFT ${metrics.ttft_ms} ms`);
	if (metrics.tokens_per_second != null) lines.push(`${metrics.tokens_per_second.toFixed(1)} tok/s`);
	if (metrics.input_tokens != null || metrics.output_tokens != null) {
		lines.push(`tokens ${metrics.input_tokens ?? '?'} → ${metrics.output_tokens ?? '?'}${metrics.reasoning_tokens ? ` (+${metrics.reasoning_tokens} reasoning)` : ''}`);
	}
	if (metrics.http_status != null) lines.push(`HTTP ${metrics.http_status}`);
	if (metrics.retry) lines.push(`retry ${metrics.retry}`);
	if (metrics.finish_reason) lines.push(`finish ${metrics.finish_reason}`);
	if (metrics.truncated) lines.push('truncated');
	return lines;
}

// ------------------------------------------------------------ diagnostics

/** Strip credentials and query strings from an endpoint before logging it. */
export function redactEndpoint(endpoint: string): string {
	const trimmed = endpoint.trim();
	if (!trimmed) return '';
	try {
		const url = new URL(trimmed);
		url.username = '';
		url.password = '';
		url.search = '';
		url.hash = '';
		return url.toString();
	} catch {
		return trimmed.replace(/[?#].*$/, '').replace(/\/\/[^/@]+@/, '//');
	}
}

/** Remove anything that looks like an API key from free-form log lines. */
export function redactSecrets(text: string): string {
	return text
		.replace(/\b(?:sk|pk|key|token)-[A-Za-z0-9_-]{8,}\b/gi, '[redacted]')
		.replace(/((?:api[_-]?key|authorization|token|key)\s*[=:]\s*)\S+/gi, '$1[redacted]');
}

export type DiagnosticsInput = {
	operation: string;
	profile?: Pick<SummaryProfile, 'name' | 'kind' | 'model' | 'endpoint' | 'thinking' | 'chunk_strategy' | 'temperature' | 'max_tokens' | 'context_tokens' | 'timeout_secs'>;
	metrics: SummaryMetrics | null;
	logs: Array<{ at: number; text: string }>;
	error?: string;
};

/**
 * Copy-diagnostics text. Transcript text, streamed deltas and API keys are
 * deliberately absent: only operation metadata, metrics and stage/log lines.
 */
export function buildDiagnostics(input: DiagnosticsInput): string {
	const lines: string[] = [`VØXSTEN summary diagnostics`, `operation: ${input.operation}`];
	if (input.profile) {
		lines.push(
			`profile: ${input.profile.name} (${input.profile.kind})`,
			`model: ${input.profile.model || '—'}`,
			`endpoint: ${redactEndpoint(input.profile.endpoint) || '—'}`,
			`temperature: ${input.profile.temperature} · max_tokens: ${input.profile.max_tokens} · context: ${input.profile.context_tokens} · timeout: ${input.profile.timeout_secs}s`,
			`thinking: ${input.profile.thinking} · strategy: ${input.profile.chunk_strategy}`
		);
	}
	if (input.metrics) lines.push(...metricsLines(input.metrics));
	if (input.error) lines.push(`error: ${redactSecrets(input.error)}`);
	for (const entry of input.logs) {
		lines.push(`${new Date(entry.at).toISOString()} ${redactSecrets(entry.text)}`);
	}
	return lines.join('\n');
}

export function summaryProfileName(profile: SummaryProfile | undefined, locale: string): string {
	if (!profile) return locale === 'ru' ? 'Профиль не выбран' : 'No profile selected';
	return profile.name;
}
