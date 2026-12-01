use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PunctuationMode {
    #[default]
    Native,
    Off,
    LocalRules,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AutoCopyMode {
    #[default]
    Off,
    Transcript,
    Summary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ProfileId {
    #[default]
    RussianFast,
    RussianUltra,
    RussianReadable,
    Multilingual,
    ItMixed,
    Meeting,
    VoiceMessage,
    PrivateOffline,
    Custom,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkstationProfile {
    pub id: ProfileId,
    pub name: String,
    pub description: String,
    pub model_variant: String,
    pub punctuation: PunctuationMode,
    pub phrase_recognition: bool,
    pub diarize: bool,
    pub auto_summarize: bool,
    pub proofread_default: bool,
    pub auto_copy: AutoCopyMode,
    pub allow_external_network: bool,
    pub summary_preset: String,
}

pub fn builtin_profiles() -> Vec<WorkstationProfile> {
    vec![
        WorkstationProfile {
            id: ProfileId::RussianFast,
            name: "Быстрый русский".into(),
            description: "GigaAM v3 E2E CTC INT8 на GPU: мгновенный старт, минимум VRAM, знаки препинания из коробки.".into(),
            model_variant: "v3_e2e_ctc.int8".into(),
            punctuation: PunctuationMode::Native,
            phrase_recognition: true,
            diarize: false,
            auto_summarize: false,
            proofread_default: false,
            auto_copy: AutoCopyMode::Off,
            allow_external_network: true,
            summary_preset: "short".into(),
        },
        WorkstationProfile {
            id: ProfileId::RussianUltra,
            name: "Максимальное качество RU".into(),
            description: "GigaAM v3 E2E RNNT FP32 (через sidecar, иначе CTC FP32): наивысшая точность русской речи.".into(),
            model_variant: "v3_e2e_rnnt.fp32".into(),
            punctuation: PunctuationMode::Native,
            phrase_recognition: true,
            diarize: false,
            auto_summarize: false,
            proofread_default: false,
            auto_copy: AutoCopyMode::Off,
            allow_external_network: true,
            summary_preset: "detailed".into(),
        },
        WorkstationProfile {
            id: ProfileId::RussianReadable,
            name: "Читаемый русский".into(),
            description: "Чистая расшифровка, нативная пунктуация и отдельная вкладка корректуры без перезаписи оригинала.".into(),
            model_variant: "v3_e2e_ctc.int8".into(),
            punctuation: PunctuationMode::Native,
            phrase_recognition: true,
            diarize: false,
            auto_summarize: false,
            proofread_default: true,
            auto_copy: AutoCopyMode::Off,
            allow_external_network: true,
            summary_preset: "proofread".into(),
        },
        WorkstationProfile {
            id: ProfileId::Multilingual,
            name: "Мультиязычный".into(),
            description: "GigaAM Multilingual Large CTC INT8: русский, английский и смешанная речь в одном сеансе.".into(),
            model_variant: "multilingual_large_ctc.int8".into(),
            punctuation: PunctuationMode::LocalRules,
            phrase_recognition: true,
            diarize: false,
            auto_summarize: false,
            proofread_default: false,
            auto_copy: AutoCopyMode::Off,
            allow_external_network: true,
            summary_preset: "detailed".into(),
        },
        WorkstationProfile {
            id: ProfileId::ItMixed,
            name: "ИТ / смешанная речь".into(),
            description: "Для технических созвонов с англицизмами и терминами (Firebird, SQL, Delphi, TypeScript, Rust, API, HTTP).".into(),
            model_variant: "multilingual_large_ctc.int8".into(),
            punctuation: PunctuationMode::LocalRules,
            phrase_recognition: true,
            diarize: false,
            auto_summarize: false,
            proofread_default: false,
            auto_copy: AutoCopyMode::Off,
            allow_external_network: true,
            summary_preset: "it_tech".into(),
        },
        WorkstationProfile {
            id: ProfileId::Meeting,
            name: "Созвон".into(),
            description: "Деление на спикеров, карта решений, авто-саммари после завершения (при настроенном LLM).".into(),
            model_variant: "v3_e2e_ctc.int8".into(),
            punctuation: PunctuationMode::Native,
            phrase_recognition: true,
            diarize: true,
            auto_summarize: true,
            proofread_default: false,
            auto_copy: AutoCopyMode::Off,
            allow_external_network: true,
            summary_preset: "meeting".into(),
        },
        WorkstationProfile {
            id: ProfileId::VoiceMessage,
            name: "Голосовое сообщение".into(),
            description: "Короткие голосовые (AyuGram/Telegram): быстрая запись, готовый текст сразу в буфер обмена.".into(),
            model_variant: "v3_e2e_ctc.int8".into(),
            punctuation: PunctuationMode::Native,
            phrase_recognition: true,
            diarize: false,
            auto_summarize: false,
            proofread_default: false,
            auto_copy: AutoCopyMode::Transcript,
            allow_external_network: true,
            summary_preset: "short".into(),
        },
        WorkstationProfile {
            id: ProfileId::PrivateOffline,
            name: "Приватный (только локально)".into(),
            description: "Строгий offline-режим: любые внешние API и удалённые STT/LLM полностью заблокированы.".into(),
            model_variant: "v3_e2e_ctc.int8".into(),
            punctuation: PunctuationMode::Native,
            phrase_recognition: true,
            diarize: false,
            auto_summarize: false,
            proofread_default: false,
            auto_copy: AutoCopyMode::Off,
            allow_external_network: false,
            summary_preset: "short".into(),
        },
        WorkstationProfile {
            id: ProfileId::Custom,
            name: "Свой".into(),
            description: "Пользовательские параметры без автоматической перезаписи выбранной модели и настроек.".into(),
            model_variant: "v3_e2e_ctc.int8".into(),
            punctuation: PunctuationMode::Native,
            phrase_recognition: true,
            diarize: false,
            auto_summarize: false,
            proofread_default: false,
            auto_copy: AutoCopyMode::Off,
            allow_external_network: true,
            summary_preset: "short".into(),
        },
    ]
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct WorkstationSettings {
    pub active_profile: ProfileId,
    pub punctuation: PunctuationMode,
    pub auto_copy: AutoCopyMode,
    pub keep_audio: bool,
    pub auto_summarize: bool,
    pub default_diarize: bool,
    pub allow_external_network: bool,
    pub theme: String,
    pub selected_microphone: String,
    /// Chosen microphone input gain multiplier (0.5x..=10.0x). Persisted here so
    /// the value survives restart and applies to the next capture session even
    /// when no live capture is running.
    pub mic_gain: f32,
}

impl Default for WorkstationSettings {
    fn default() -> Self {
        Self {
            active_profile: ProfileId::RussianFast,
            punctuation: PunctuationMode::Native,
            auto_copy: AutoCopyMode::Off,
            keep_audio: true,
            auto_summarize: false,
            default_diarize: false,
            allow_external_network: true,
            theme: "dark".into(),
            selected_microphone: String::new(),
            mic_gain: 1.0,
        }
    }
}

/// Applies lightweight deterministic formatting when non-e2e CTC models emit raw lowercase text
/// and the user enabled `LocalRules`, or leaves raw text intact otherwise.
pub fn format_segment_text(raw: &str, mode: PunctuationMode, model_has_native_punct: bool) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    match mode {
        PunctuationMode::Off => {
            if model_has_native_punct {
                // Keep exact decoded string or strip trailing/punctuation only? Do not corrupt words:
                // strip standalone punctuation characters when user explicitly asks for raw text.
                trimmed
                    .chars()
                    .filter(|c| !matches!(c, '.' | ',' | '!' | '?' | ';' | ':' | '—'))
                    .collect::<String>()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            } else {
                trimmed.to_string()
            }
        }
        PunctuationMode::Native => trimmed.to_string(),
        PunctuationMode::LocalRules => {
            let mut chars = trimmed.chars();
            let Some(first) = chars.next() else {
                return String::new();
            };
            let mut out: String = first.to_uppercase().collect();
            out.push_str(chars.as_str());
            let last = out.chars().last().unwrap_or(' ');
            if !matches!(last, '.' | '!' | '?' | '…') {
                let lower = out.to_lowercase();
                let is_question = [
                    "почему ", "зачем ", "как ", "когда ", "где ", "кто ", "что ", "сколько ",
                    "можно ли ", "будет ли ", "какой ", "какая ", "какие ",
                ]
                .iter()
                .any(|prefix| lower.starts_with(prefix));
                out.push(if is_question { '?' } else { '.' });
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nine_profiles_present_and_private_blocks_network() {
        let profiles = builtin_profiles();
        assert_eq!(profiles.len(), 9);
        let priv_prof = profiles.iter().find(|p| p.id == ProfileId::PrivateOffline).unwrap();
        assert!(!priv_prof.allow_external_network);
    }

    #[test]
    fn local_rules_capitalizes_and_punctuates_raw_ctc_output() {
        assert_eq!(
            format_segment_text("проверка связи api работает", PunctuationMode::LocalRules, false),
            "Проверка связи api работает."
        );
        assert_eq!(
            format_segment_text("как проверить запрос", PunctuationMode::LocalRules, false),
            "Как проверить запрос?"
        );
        assert_eq!(
            format_segment_text("Привет, мир!", PunctuationMode::Off, true),
            "Привет мир"
        );
    }
}
