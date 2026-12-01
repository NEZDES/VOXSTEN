use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
};

use anyhow::{Context, Result, bail};
use serde::Serialize;
use sha2::{Digest, Sha256};

pub const READY_MARKER: &str = ".verified";

#[derive(Clone, Copy)]
struct Artifact<'a> {
    name: &'a str,
    url: &'a str,
    bytes: u64,
    sha256: &'a str,
}

const INT8_ASR: Artifact<'static> = Artifact {
    name: "v3_e2e_ctc.int8.onnx",
    url: "https://huggingface.co/istupakov/gigaam-v3-onnx/resolve/322c3b29492673eb7d0b434bfa9dfb8653e34d02/v3_e2e_ctc.int8.onnx?download=true",
    bytes: 224_893_347,
    sha256: "2e3fcb7a7b66030336fd10c2fcfb033bd1dc7e1bf238fe5cfd83b1d0cfc9d28e",
};

const FP32_ASR: Artifact<'static> = Artifact {
    name: "v3_e2e_ctc.onnx",
    url: "https://huggingface.co/istupakov/gigaam-v3-onnx/resolve/322c3b29492673eb7d0b434bfa9dfb8653e34d02/v3_e2e_ctc.onnx?download=true",
    bytes: 885_950_079,
    sha256: "377701bd33568f4733feec2db5b2dc12544fd09a5a5dfa69ccf55d161f84027a",
};

const VOCAB: Artifact<'static> = Artifact {
    name: "v3_e2e_ctc_vocab.txt",
    url: "https://huggingface.co/istupakov/gigaam-v3-onnx/resolve/322c3b29492673eb7d0b434bfa9dfb8653e34d02/v3_e2e_ctc_vocab.txt?download=true",
    bytes: 2_007,
    sha256: "142de7570b3de5b3035ce111a89c228e80e6085273731d944093ddf24fa539cd",
};

const V3_CTC_INT8_ASR: Artifact<'static> = Artifact {
    name: "v3_ctc.int8.onnx",
    url: "https://huggingface.co/istupakov/gigaam-v3-onnx/resolve/322c3b29492673eb7d0b434bfa9dfb8653e34d02/v3_ctc.int8.onnx?download=true",
    bytes: 224_721_181,
    sha256: "ceb61454e2e1a2dec5872cbac1de0fe0a4271d1148f6b26b5bda53ff30a12acd",
};

const V3_CTC_FP32_ASR: Artifact<'static> = Artifact {
    name: "v3_ctc.onnx",
    url: "https://huggingface.co/istupakov/gigaam-v3-onnx/resolve/322c3b29492673eb7d0b434bfa9dfb8653e34d02/v3_ctc.onnx?download=true",
    bytes: 885_264_128,
    sha256: "1fb978d4f41e1334003fae9d29f2d9844d4132315a90553a4b986839051ba9d3",
};

const V3_VOCAB: Artifact<'static> = Artifact {
    name: "v3_vocab.txt",
    url: "https://huggingface.co/istupakov/gigaam-v3-onnx/resolve/322c3b29492673eb7d0b434bfa9dfb8653e34d02/v3_vocab.txt?download=true",
    bytes: 198,
    sha256: "a9143c30844d3c0bee3e9e927e4084774eb1b9eeaafc473b2c4521e4911a7c07",
};

const MULTILINGUAL_CTC_INT8_ASR: Artifact<'static> = Artifact {
    name: "multilingual_ctc.int8.onnx",
    url: "https://huggingface.co/istupakov/gigaam-multilingual-ctc-onnx/resolve/458860e1983aef670dd9795fb6af603c82767d5d/multilingual_ctc.int8.onnx?download=true",
    bytes: 224_762_204,
    sha256: "e08e27ae5669b39f0c378fae101bbbb9a80505f74f9b66719c309bf5b894a480",
};

const MULTILINGUAL_LARGE_CTC_INT8_ASR: Artifact<'static> = Artifact {
    name: "multilingual_large_ctc.int8.onnx",
    url: "https://huggingface.co/istupakov/gigaam-multilingual-large-ctc-onnx/resolve/07665ab5e54371dd1ac7b8b10f06478003723573/multilingual_large_ctc.int8.onnx?download=true",
    bytes: 591_644_782,
    sha256: "b2ad9c38fc04197ba758105d33f7404fd13d977958722e0f49e3f3e22521f1c6",
};

const MULTILINGUAL_VOCAB: Artifact<'static> = Artifact {
    name: "multilingual_vocab.txt",
    url: "https://huggingface.co/istupakov/gigaam-multilingual-large-ctc-onnx/resolve/07665ab5e54371dd1ac7b8b10f06478003723573/multilingual_vocab.txt?download=true",
    bytes: 393,
    sha256: "4d130287892e1099fedfb3f93c4b4cf8a263151158801680b28977d1be4133f4",
};

const V3_RNNT_ENC: Artifact<'static> = Artifact {
    name: "v3_rnnt_encoder.onnx",
    url: "https://huggingface.co/istupakov/gigaam-v3-onnx/resolve/322c3b29492673eb7d0b434bfa9dfb8653e34d02/v3_rnnt_encoder.onnx?download=true",
    bytes: 885_084_534,
    sha256: "7ae7509c3f1128369564df0b00e2ee4950adf539de2392ac5c800a5bc04c7132",
};

const V3_RNNT_DEC: Artifact<'static> = Artifact {
    name: "v3_rnnt_decoder.onnx",
    url: "https://huggingface.co/istupakov/gigaam-v3-onnx/resolve/322c3b29492673eb7d0b434bfa9dfb8653e34d02/v3_rnnt_decoder.onnx?download=true",
    bytes: 3_331_429,
    sha256: "443c3b7bd42b453611618135d6b1e7d9467e5dd97c8a68501da4aa355750c0da",
};

const V3_RNNT_JOINT: Artifact<'static> = Artifact {
    name: "v3_rnnt_joint.onnx",
    url: "https://huggingface.co/istupakov/gigaam-v3-onnx/resolve/322c3b29492673eb7d0b434bfa9dfb8653e34d02/v3_rnnt_joint.onnx?download=true",
    bytes: 1_440_448,
    sha256: "fd1d02f45c2ad3d6b67cc149811ad794ab4b020ed49a0a9e2790a8619d1cddd8",
};

const V3_E2E_RNNT_ENC: Artifact<'static> = Artifact {
    name: "v3_e2e_rnnt_encoder.onnx",
    url: "https://huggingface.co/istupakov/gigaam-v3-onnx/resolve/322c3b29492673eb7d0b434bfa9dfb8653e34d02/v3_e2e_rnnt_encoder.onnx?download=true",
    bytes: 885_084_534,
    sha256: "cd60b3764a832e8560ae6d3ad0b10adc1a42ffae412b9476f25620aae4f4a508",
};

const V3_E2E_RNNT_DEC: Artifact<'static> = Artifact {
    name: "v3_e2e_rnnt_decoder.onnx",
    url: "https://huggingface.co/istupakov/gigaam-v3-onnx/resolve/322c3b29492673eb7d0b434bfa9dfb8653e34d02/v3_e2e_rnnt_decoder.onnx?download=true",
    bytes: 4_599_910,
    sha256: "7b0a16d67fd2cb37061decc93c69e364a9ab27afee3c57495d55b1c974cf7231",
};

const V3_E2E_RNNT_JOINT: Artifact<'static> = Artifact {
    name: "v3_e2e_rnnt_joint.onnx",
    url: "https://huggingface.co/istupakov/gigaam-v3-onnx/resolve/322c3b29492673eb7d0b434bfa9dfb8653e34d02/v3_e2e_rnnt_joint.onnx?download=true",
    bytes: 2_712_896,
    sha256: "602ff7017a93311aad34df1437c8d7f49911353c13d6eae7a6ee7b041339465c",
};

const V3_E2E_RNNT_VOCAB: Artifact<'static> = Artifact {
    name: "v3_e2e_rnnt_vocab.txt",
    url: "https://huggingface.co/istupakov/gigaam-v3-onnx/resolve/322c3b29492673eb7d0b434bfa9dfb8653e34d02/v3_e2e_rnnt_vocab.txt?download=true",
    bytes: 13_354,
    sha256: "39abae20e692998290c574e606f11a9edef2902a1995463fcff63d1490cf22b7",
};

const V3_RNNT_CONFIG: Artifact<'static> = Artifact {
    name: "config.json",
    url: "https://huggingface.co/istupakov/gigaam-v3-onnx/resolve/322c3b29492673eb7d0b434bfa9dfb8653e34d02/config.json?download=true",
    bytes: 135,
    sha256: "0641fcf73f4af791c73f05083e38a658ff5dcbee3534a0c61396c10f4b97f0fe",
};

const SILERO: Artifact<'static> = Artifact {
    name: "silero_vad.onnx",
    url: "https://raw.githubusercontent.com/snakers4/silero-vad/1e261b036686cd0017d500ee96acd1c4ba572a9d/src/silero_vad/data/silero_vad.onnx",
    bytes: 2_327_524,
    sha256: "1a153a22f4509e292a94e67d6f9b85e8deb25b4988682b7e174c65279d8788e3",
};

/// The pinned default generation: INT8 CTC weights plus the shared assets.
const ARTIFACTS: &[Artifact<'static>] = &[INT8_ASR, VOCAB, SILERO];

/// Names of the pinned files in the bundled essential seed, in install order.
///
/// A platform host that stages the payload itself (Android copies it out of the
/// APK) uses this list to decide whether a staged directory is complete before
/// opting into [`install_essential_seed_if_missing`]. It is the same catalogue
/// the installer verifies, so there is no second list to drift.
pub fn essential_seed_files() -> [&'static str; 3] {
    [INT8_ASR.name, VOCAB.name, SILERO.name]
}

pub const SELECTION_FILE: &str = "selected_variant";
pub const READY_MARKER_FP32: &str = ".verified-fp32";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModelVariant {
    V3E2eCtcInt8,
    V3E2eCtcFp32,
    V3CtcInt8,
    V3CtcFp32,
    MultilingualCtcInt8,
    MultilingualLargeCtcInt8,
    V3RnntFp32,
    V3E2eRnntFp32,
}

impl Default for ModelVariant {
    fn default() -> Self {
        Self::V3E2eCtcInt8
    }
}

impl ModelVariant {
    pub const COUNT: usize = 8;
    pub const ALL: [Self; Self::COUNT] = [
        Self::V3E2eCtcInt8,
        Self::V3E2eCtcFp32,
        Self::V3CtcInt8,
        Self::V3CtcFp32,
        Self::MultilingualCtcInt8,
        Self::MultilingualLargeCtcInt8,
        Self::V3RnntFp32,
        Self::V3E2eRnntFp32,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::V3E2eCtcInt8 => "v3_e2e_ctc.int8",
            Self::V3E2eCtcFp32 => "v3_e2e_ctc.fp32",
            Self::V3CtcInt8 => "v3_ctc.int8",
            Self::V3CtcFp32 => "v3_ctc.fp32",
            Self::MultilingualCtcInt8 => "multilingual_ctc.int8",
            Self::MultilingualLargeCtcInt8 => "multilingual_large_ctc.int8",
            Self::V3RnntFp32 => "v3_rnnt.fp32",
            Self::V3E2eRnntFp32 => "v3_e2e_rnnt.fp32",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::V3E2eCtcInt8 => "GigaAM v3 E2E CTC (INT8)",
            Self::V3E2eCtcFp32 => "GigaAM v3 E2E CTC (FP32)",
            Self::V3CtcInt8 => "GigaAM v3 CTC (INT8)",
            Self::V3CtcFp32 => "GigaAM v3 CTC (FP32)",
            Self::MultilingualCtcInt8 => "GigaAM Multilingual CTC (INT8)",
            Self::MultilingualLargeCtcInt8 => "GigaAM Multilingual Large CTC (INT8)",
            Self::V3RnntFp32 => "GigaAM v3 RNNT (FP32, sidecar)",
            Self::V3E2eRnntFp32 => "GigaAM v3 E2E RNNT (FP32, sidecar)",
        }
    }

    /// Short human description for the model card: what it is for, its real
    /// advantage and its limitation. Precision, backend, VRAM hint and size are
    /// published as separate fields and are intentionally not repeated here.
    /// Every claim is backed by behaviour or measurements in this repository:
    /// the INT8/FP32 speed comparison comes from `docs/BENCHMARKS-0.3.0-RTX2060.md`,
    /// the lowercase CTC output and `LocalRules` fallback from `profiles.rs` /
    /// `pipeline.rs`, native punctuation from [`Self::has_native_punctuation`],
    /// and the sidecar requirement from [`Self::is_sidecar_rnnt`].
    pub fn recommended_use(self) -> &'static str {
        match self {
            Self::V3E2eCtcInt8 => {
                "Повседневная русская речь и встречи: пунктуация из коробки, малый объём памяти, быстрее полновесной версии в замерах. Ограничение: шум и смешанный язык проверяйте на своих записях."
            }
            Self::V3E2eCtcFp32 => {
                "Тот же E2E CTC с полными весами без квантования: пунктуация из коробки, вариант для сравнения с квантованной сборкой. Ограничение: тяжелее и медленнее в замерах, выигрыш по точности не измерен."
            }
            Self::V3CtcInt8 => {
                "Компактная русская CTC для быстрой черновой расшифровки. Ограничение: строчный текст без встроенной пунктуации — знаки даёт только локальное правило или корректура."
            }
            Self::V3CtcFp32 => {
                "Русская CTC без квантования для сравнения с квантованной сборкой на тех же записях. Ограничение: без встроенной пунктуации (только локальные правила), тяжелее и без измеренного выигрыша по точности."
            }
            Self::MultilingualCtcInt8 => {
                "Записи не только на русском в компактном варианте с малым объёмом памяти. Ограничение: без встроенной пунктуации, знаки — локальные правила или корректура; языковой охват не проверен."
            }
            Self::MultilingualLargeCtcInt8 => {
                "Смешанная многоязычная речь, когда компактной Multilingual мало ёмкости. Ограничение: без встроенной пунктуации (знаки — локальные правила или корректура), тяжелее; языковой охват и качество не проверены."
            }
            Self::V3RnntFp32 => {
                "Русская речь через RNNT-декодер как альтернатива CTC. Ограничение: только sidecar onnx-asr (Python 3.10–3.13 или Docker) и без встроенной пунктуации — знаки даёт локальное правило или корректура."
            }
            Self::V3E2eRnntFp32 => {
                "Русская речь с пунктуацией через E2E RNNT-декодер. Ограничение: только sidecar onnx-asr (Python 3.10–3.13 или Docker), поэтому сначала нужно поставить окружение sidecar."
            }
        }
    }

    pub fn precision(self) -> &'static str {
        match self {
            Self::V3E2eCtcInt8
            | Self::V3CtcInt8
            | Self::MultilingualCtcInt8
            | Self::MultilingualLargeCtcInt8 => "int8",
            Self::V3E2eCtcFp32
            | Self::V3CtcFp32
            | Self::V3RnntFp32
            | Self::V3E2eRnntFp32 => "fp32",
        }
    }

    pub fn vram_hint_mb(self) -> u64 {
        match self {
            Self::V3E2eCtcInt8 | Self::V3CtcInt8 | Self::MultilingualCtcInt8 => 450,
            Self::MultilingualLargeCtcInt8 => 950,
            Self::V3E2eCtcFp32 | Self::V3CtcFp32 | Self::V3RnntFp32 | Self::V3E2eRnntFp32 => 1400,
        }
    }

    pub fn is_sidecar_rnnt(self) -> bool {
        matches!(self, Self::V3RnntFp32 | Self::V3E2eRnntFp32)
    }

    pub fn sidecar_model_name(self) -> Option<&'static str> {
        match self {
            Self::V3RnntFp32 => Some("gigaam-v3-rnnt"),
            Self::V3E2eRnntFp32 => Some("gigaam-v3-e2e-rnnt"),
            _ => None,
        }
    }

    pub fn has_native_punctuation(self) -> bool {
        matches!(
            self,
            Self::V3E2eCtcInt8 | Self::V3E2eCtcFp32 | Self::V3E2eRnntFp32
        )
    }

    pub fn asr_file(self) -> &'static str {
        match self {
            Self::V3E2eCtcInt8 => INT8_ASR.name,
            Self::V3E2eCtcFp32 => FP32_ASR.name,
            Self::V3CtcInt8 => V3_CTC_INT8_ASR.name,
            Self::V3CtcFp32 => V3_CTC_FP32_ASR.name,
            Self::MultilingualCtcInt8 => MULTILINGUAL_CTC_INT8_ASR.name,
            Self::MultilingualLargeCtcInt8 => MULTILINGUAL_LARGE_CTC_INT8_ASR.name,
            Self::V3RnntFp32 => V3_RNNT_ENC.name,
            Self::V3E2eRnntFp32 => V3_E2E_RNNT_ENC.name,
        }
    }

    pub fn vocab_file(self) -> &'static str {
        match self {
            Self::V3E2eCtcInt8 | Self::V3E2eCtcFp32 => VOCAB.name,
            Self::V3CtcInt8 | Self::V3CtcFp32 | Self::V3RnntFp32 => V3_VOCAB.name,
            Self::MultilingualCtcInt8 | Self::MultilingualLargeCtcInt8 => MULTILINGUAL_VOCAB.name,
            Self::V3E2eRnntFp32 => V3_E2E_RNNT_VOCAB.name,
        }
    }

    pub fn marker(self) -> &'static str {
        match self {
            Self::V3E2eCtcInt8 => READY_MARKER,
            Self::V3E2eCtcFp32 => READY_MARKER_FP32,
            Self::V3CtcInt8 => ".verified-v3-ctc-int8",
            Self::V3CtcFp32 => ".verified-v3-ctc-fp32",
            Self::MultilingualCtcInt8 => ".verified-multilingual-ctc-int8",
            Self::MultilingualLargeCtcInt8 => ".verified-multilingual-large-ctc-int8",
            Self::V3RnntFp32 => ".verified-v3-rnnt-fp32",
            Self::V3E2eRnntFp32 => ".verified-v3-e2e-rnnt-fp32",
        }
    }

    pub fn parse(value: &str) -> Result<Self> {
        match value.trim() {
            "v3_e2e_ctc" | "v3_e2e_ctc.int8" => Ok(Self::V3E2eCtcInt8),
            "v3_e2e_ctc.fp32" => Ok(Self::V3E2eCtcFp32),
            "v3_ctc" | "v3_ctc.int8" => Ok(Self::V3CtcInt8),
            "v3_ctc.fp32" => Ok(Self::V3CtcFp32),
            "multilingual_ctc" | "multilingual_ctc.int8" => Ok(Self::MultilingualCtcInt8),
            "multilingual_large_ctc" | "multilingual_large_ctc.int8" => {
                Ok(Self::MultilingualLargeCtcInt8)
            }
            "v3_rnnt" | "v3_rnnt.fp32" => Ok(Self::V3RnntFp32),
            "v3_e2e_rnnt" | "v3_e2e_rnnt.fp32" => Ok(Self::V3E2eRnntFp32),
            other => bail!("unsupported model variant {other:?}"),
        }
    }
}

#[derive(Clone, Serialize)]
pub struct VariantInfo {
    pub id: String,
    pub display_name: String,
    pub precision: String,
    pub backend: String,
    pub recommended_use: String,
    pub vram_hint_mb: u64,
    pub total_bytes: u64,
    pub installed: bool,
}

pub(crate) fn artifacts_for(variant: ModelVariant) -> Vec<Artifact<'static>> {
    match variant {
        ModelVariant::V3E2eCtcInt8 => vec![INT8_ASR, VOCAB, SILERO],
        ModelVariant::V3E2eCtcFp32 => vec![FP32_ASR, VOCAB, SILERO],
        ModelVariant::V3CtcInt8 => vec![V3_CTC_INT8_ASR, V3_VOCAB, SILERO],
        ModelVariant::V3CtcFp32 => vec![V3_CTC_FP32_ASR, V3_VOCAB, SILERO],
        ModelVariant::MultilingualCtcInt8 => {
            vec![MULTILINGUAL_CTC_INT8_ASR, MULTILINGUAL_VOCAB, SILERO]
        }
        ModelVariant::MultilingualLargeCtcInt8 => {
            vec![MULTILINGUAL_LARGE_CTC_INT8_ASR, MULTILINGUAL_VOCAB, SILERO]
        }
        ModelVariant::V3RnntFp32 => vec![
            V3_RNNT_ENC,
            V3_RNNT_DEC,
            V3_RNNT_JOINT,
            V3_VOCAB,
            V3_RNNT_CONFIG,
            SILERO,
        ],
        ModelVariant::V3E2eRnntFp32 => vec![
            V3_E2E_RNNT_ENC,
            V3_E2E_RNNT_DEC,
            V3_E2E_RNNT_JOINT,
            V3_E2E_RNNT_VOCAB,
            V3_RNNT_CONFIG,
            SILERO,
        ],
    }
}

/// Verifies a user-provided local ONNX CTC model + vocabulary pair before loading.
pub fn verify_custom_onnx_ctc(model_path: &Path, vocab_path: &Path) -> Result<()> {
    if !model_path.is_file() {
        bail!("файл ONNX-модели не найден: {}", model_path.display());
    }
    if fs::metadata(model_path)?.len() < 1024 * 1024 {
        bail!("файл ONNX-модели подозрительно мал: {}", model_path.display());
    }
    if !vocab_path.is_file() {
        bail!("файл словаря не найден: {}", vocab_path.display());
    }
    let vocab_raw = fs::read_to_string(vocab_path)
        .with_context(|| format!("не удалось прочитать словарь {}", vocab_path.display()))?;
    if !vocab_raw.lines().any(|l| l.trim() == "<blk>") {
        bail!("в пользовательском словаре отсутствует токен <blk>");
    }
    Ok(())
}

/// A generation is ready only when every artifact verifies and its marker exists.
pub fn variant_ready(directory: &Path, variant: ModelVariant) -> bool {
    let artifacts = artifacts_for(variant);
    let refs: Vec<&Artifact<'_>> = artifacts.iter().collect();
    addon_ready(directory, &refs, variant.marker())
}

pub fn selected_variant(directory: &Path) -> Result<ModelVariant> {
    let path = directory.join(SELECTION_FILE);
    if !path.is_file() {
        return Ok(ModelVariant::default());
    }
    let value = fs::read_to_string(&path)
        .with_context(|| format!("failed to read {}", path.display()))?;
    ModelVariant::parse(&value)
}

pub fn write_selection(directory: &Path, variant: ModelVariant) -> Result<()> {
    fs::create_dir_all(directory)?;
    let path = directory.join(SELECTION_FILE);
    let staged = directory.join(format!("{SELECTION_FILE}.partial"));
    fs::write(&staged, format!("{}
", variant.id()))?;
    fs::rename(&staged, &path)
        .with_context(|| format!("failed to write {}", path.display()))
}

fn addon_ready(directory: &Path, artifacts: &[&Artifact<'_>], marker: &str) -> bool {
    directory.join(marker).is_file()
        && artifacts
            .iter()
            .all(|artifact| verify(&directory.join(artifact.name), artifact).is_ok())
}

#[derive(Clone, Serialize)]
pub struct ModelStatus {
    pub installed: bool,
    pub downloading: bool,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct ModelManager {
    directory: PathBuf,
    selected: Arc<Mutex<ModelVariant>>,
    status: Arc<Mutex<ModelStatus>>,
    cancel: Arc<AtomicBool>,
    /// Cached per-variant readiness so polling never re-hashes downloaded weights.
    variants_installed: Arc<Mutex<[bool; ModelVariant::COUNT]>>,
}

impl ModelManager {
    pub fn new(directory: PathBuf) -> Self {
        let (selected, selection_error) = match selected_variant(&directory) {
            Ok(variant) => (variant, None),
            Err(error) => (ModelVariant::default(), Some(error.to_string())),
        };
        let mut installed_variants = [false; ModelVariant::COUNT];
        for variant in ModelVariant::ALL {
            installed_variants[variant_index(variant)] = variant_ready(&directory, variant);
        }
        let installed = selection_error.is_none() && installed_variants[variant_index(selected)];
        Self {
            directory,
            selected: Arc::new(Mutex::new(selected)),
            status: Arc::new(Mutex::new(ModelStatus {
                installed,
                downloading: false,
                downloaded_bytes: 0,
                total_bytes: total_bytes(selected),
                error: selection_error,
            })),
            cancel: Arc::new(AtomicBool::new(false)),
            variants_installed: Arc::new(Mutex::new(installed_variants)),
        }
    }

    pub fn status(&self) -> ModelStatus {
        self.status.lock().unwrap().clone()
    }

    pub fn directory(&self) -> PathBuf {
        self.directory.clone()
    }

    pub fn start(&self, completion: Option<Sender<bool>>) -> Result<()> {
        let variant = ModelVariant::V3E2eCtcInt8;
        self.begin(variant)?;
        self.cancel.store(false, Ordering::Relaxed);
        let directory = self.directory.clone();
        let status = self.status.clone();
        let selected = self.selected.clone();
        let installed = self.variants_installed.clone();
        let cancel = self.cancel.clone();
        std::thread::spawn(move || {
            let result =
                install_generation(&directory, &status, &cancel, ARTIFACTS, variant.marker());
            if result.is_err() {
                let _ = fs::remove_dir_all(directory.with_extension("staging"));
            }
            finish_install(
                &status, &installed, &selected, &directory, variant, result, completion,
            );
        });
        Ok(())
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Mark a download active and publish the size of the whole target generation.
    fn begin(&self, variant: ModelVariant) -> Result<()> {
        let mut status = self.status.lock().unwrap();
        if status.downloading {
            bail!("model download already active");
        }
        status.downloading = true;
        status.downloaded_bytes = 0;
        status.total_bytes = total_bytes(variant);
        status.error = None;
        Ok(())
    }

    pub fn selected(&self) -> ModelVariant {
        *self.selected.lock().unwrap()
    }

    pub fn variants(&self) -> Vec<VariantInfo> {
        ModelVariant::ALL
            .iter()
            .map(|variant| VariantInfo {
                id: variant.id().to_owned(),
                display_name: variant.display_name().to_owned(),
                precision: variant.precision().to_owned(),
                backend: if variant.is_sidecar_rnnt() {
                    "onnx-asr-sidecar".to_owned()
                } else {
                    "native-ort".to_owned()
                },
                recommended_use: variant.recommended_use().to_owned(),
                vram_hint_mb: variant.vram_hint_mb(),
                total_bytes: artifacts_for(*variant)
                    .iter()
                    .map(|artifact| artifact.bytes)
                    .sum(),
                installed: self.variants_installed.lock().unwrap()[variant_index(*variant)],
            })
            .collect()
    }

    pub fn select(&self, variant: ModelVariant) -> Result<()> {
        let mut status = self.status.lock().unwrap();
        if status.downloading {
            bail!("model download already active");
        }
        if !variant_ready(&self.directory, variant) {
            bail!("model variant {} is not installed", variant.id());
        }
        write_selection(&self.directory, variant)?;
        status.installed = true;
        status.total_bytes = total_bytes(variant);
        status.error = None;
        drop(status);
        *self.selected.lock().unwrap() = variant;
        self.variants_installed.lock().unwrap()[variant_index(variant)] = true;
        Ok(())
    }

    /// Download a non-default variant without touching the verified INT8 generation.
    pub fn start_variant(
        &self,
        variant: ModelVariant,
        completion: Option<Sender<bool>>,
    ) -> Result<()> {
        if variant == ModelVariant::V3E2eCtcInt8 {
            return self.start(completion);
        }
        self.begin(variant)?;
        self.cancel.store(false, Ordering::Relaxed);
        let directory = self.directory.clone();
        let status = self.status.clone();
        let selected = self.selected.clone();
        let installed = self.variants_installed.clone();
        let cancel = self.cancel.clone();
        std::thread::spawn(move || {
            let artifacts = artifacts_for(variant);
            let refs: Vec<&Artifact<'_>> = artifacts.iter().collect();
            let result = addon_install(&directory, &status, &cancel, &refs, variant.marker());
            if result.is_err() {
                let _ = fs::remove_dir_all(directory.with_extension("staging"));
            }
            finish_install(
                &status, &installed, &selected, &directory, variant, result, completion,
            );
        });
        Ok(())
    }
}

fn variant_index(variant: ModelVariant) -> usize {
    match variant {
        ModelVariant::V3E2eCtcInt8 => 0,
        ModelVariant::V3E2eCtcFp32 => 1,
        ModelVariant::V3CtcInt8 => 2,
        ModelVariant::V3CtcFp32 => 3,
        ModelVariant::MultilingualCtcInt8 => 4,
        ModelVariant::MultilingualLargeCtcInt8 => 5,
        ModelVariant::V3RnntFp32 => 6,
        ModelVariant::V3E2eRnntFp32 => 7,
    }
}

fn total_bytes(variant: ModelVariant) -> u64 {
    artifacts_for(variant)
        .iter()
        .map(|artifact| artifact.bytes)
        .sum()
}

/// Record a finished download. `requested_ready` is returned for the caller's
/// completion signal; `installed` always describes the selected variant, so a
/// failed download of one variant never reports a ready variant as missing.
fn apply_outcome(
    state: &mut ModelStatus,
    requested_ready: bool,
    selected_ready: bool,
    error: Option<String>,
) -> bool {
    state.downloading = false;
    state.installed = selected_ready;
    state.error = error;
    requested_ready
}

fn finish_install(
    status: &Arc<Mutex<ModelStatus>>,
    installed: &Arc<Mutex<[bool; ModelVariant::COUNT]>>,
    selected: &Arc<Mutex<ModelVariant>>,
    directory: &Path,
    requested: ModelVariant,
    result: Result<()>,
    completion: Option<Sender<bool>>,
) {
    // Readiness is what is on disk: a cancelled re-download must not report a
    // still-verified variant as missing, and a failed first install stays absent.
    let requested_ready = variant_ready(directory, requested);
    installed.lock().unwrap()[variant_index(requested)] = requested_ready;
    let selected_variant = *selected.lock().unwrap();
    let selected_ready = installed.lock().unwrap()[variant_index(selected_variant)];
    let error = result.err().map(|error| error.to_string());
    let requested_ready =
        apply_outcome(&mut status.lock().unwrap(), requested_ready, selected_ready, error);
    if let Some(completion) = completion {
        let _ = completion.send(requested_ready);
    }
}

/// Install a generation. A cold start keeps the stock whole-generation
/// replacement; an existing model directory is updated in place so cached
/// variants and the selection survive. Only a corrupt copy of an artifact is
/// removed and fetched again.
fn install_generation(
    directory: &Path,
    status: &Arc<Mutex<ModelStatus>>,
    cancel: &AtomicBool,
    artifacts: &[Artifact<'_>],
    marker: &str,
) -> Result<()> {
    if !directory.is_dir() {
        return download_artifacts(directory, status, cancel, artifacts);
    }
    for artifact in artifacts {
        let path = directory.join(artifact.name);
        if path.is_file() && verify(&path, artifact).is_err() {
            fs::remove_file(&path)
                .with_context(|| format!("failed to repair {}", artifact.name))?;
        }
    }
    let refs: Vec<&Artifact<'_>> = artifacts.iter().collect();
    addon_install(directory, status, cancel, &refs, marker)
}

fn download_artifacts(
    directory: &Path,
    status: &Arc<Mutex<ModelStatus>>,
    cancel: &AtomicBool,
    artifacts: &[Artifact<'_>],
) -> Result<()> {
    let staging = directory.with_extension("staging");
    let previous = directory.with_extension("previous");
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging)?;
    let client = reqwest::blocking::Client::builder()
        .user_agent("GigaAM-Desktop/0.1")
        .connect_timeout(std::time::Duration::from_secs(15))
        .timeout(std::time::Duration::from_secs(60 * 30))
        .build()?;
    for artifact in artifacts {
        if cancel.load(Ordering::Relaxed) {
            bail!("model download cancelled");
        }
        let final_path = staging.join(artifact.name);
        if verify(&final_path, artifact).is_ok() {
            status.lock().unwrap().downloaded_bytes += artifact.bytes;
            continue;
        }
        let partial = staging.join(format!("{}.partial", artifact.name));
        let result = (|| -> Result<()> {
            let mut response = client.get(artifact.url).send()?.error_for_status()?;
            let mut file = fs::File::create(&partial)?;
            let mut hasher = Sha256::new();
            let mut size = 0_u64;
            let mut buffer = [0_u8; 64 * 1024];
            loop {
                if cancel.load(Ordering::Relaxed) {
                    drop(file);
                    let _ = fs::remove_file(&partial);
                    bail!("model download cancelled");
                }
                let read = response.read(&mut buffer)?;
                if read == 0 {
                    break;
                }
                file.write_all(&buffer[..read])?;
                hasher.update(&buffer[..read]);
                size += read as u64;
                status.lock().unwrap().downloaded_bytes += read as u64;
            }
            file.sync_all()?;
            let hash = format!("{:x}", hasher.finalize());
            if size != artifact.bytes || hash != artifact.sha256 {
                let _ = fs::remove_file(&partial);
                bail!("downloaded model failed integrity verification");
            }
            fs::rename(&partial, &final_path)
                .with_context(|| format!("failed to install {}", artifact.name))?;
            Ok(())
        })();
        if result.is_err() {
            let _ = fs::remove_file(&partial);
        }
        result?;
    }
    if !artifacts_valid_for(&staging, artifacts) {
        bail!("staged model generation is incomplete");
    }
    if cancel.load(Ordering::Relaxed) {
        let _ = fs::remove_dir_all(&staging);
        bail!("model download cancelled");
    }
    fs::write(staging.join(READY_MARKER), b"verified\n")?;
    let _ = fs::remove_dir_all(&previous);
    if directory.exists() {
        fs::rename(directory, &previous)?;
    }
    if let Err(error) = fs::rename(&staging, directory) {
        if previous.exists() {
            let _ = fs::rename(&previous, directory);
        }
        return Err(error.into());
    }
    let _ = fs::remove_dir_all(previous);
    Ok(())
}

/// Install extra artifacts into an existing generation. Verified files are
/// reused; a different file at the destination is never overwritten.
fn addon_install(
    directory: &Path,
    status: &Arc<Mutex<ModelStatus>>,
    cancel: &AtomicBool,
    artifacts: &[&Artifact<'_>],
    marker: &str,
) -> Result<()> {
    let staging = directory.with_extension("staging");
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging)?;
    let client = reqwest::blocking::Client::builder()
        .user_agent("GigaAM-Desktop/0.1")
        .connect_timeout(std::time::Duration::from_secs(15))
        .timeout(std::time::Duration::from_secs(60 * 30))
        .build()?;
    let result = (|| -> Result<()> {
        for artifact in artifacts {
            if cancel.load(Ordering::Relaxed) {
                bail!("model download cancelled");
            }
            let installed = directory.join(artifact.name);
            if verify(&installed, artifact).is_ok() {
                status.lock().unwrap().downloaded_bytes += artifact.bytes;
                continue;
            }
            if installed.exists() {
                bail!(
                    "refusing to overwrite a different existing file: {}",
                    artifact.name
                );
            }
            let staged = staging.join(artifact.name);
            let partial = staging.join(format!("{}.partial", artifact.name));
            let mut response = client.get(artifact.url).send()?.error_for_status()?;
            let mut file = fs::File::create(&partial)?;
            let mut hasher = Sha256::new();
            let mut size = 0_u64;
            let mut buffer = [0_u8; 64 * 1024];
            loop {
                if cancel.load(Ordering::Relaxed) {
                    drop(file);
                    let _ = fs::remove_file(&partial);
                    bail!("model download cancelled");
                }
                let read = response.read(&mut buffer)?;
                if read == 0 {
                    break;
                }
                file.write_all(&buffer[..read])?;
                hasher.update(&buffer[..read]);
                size += read as u64;
                status.lock().unwrap().downloaded_bytes += read as u64;
            }
            file.sync_all()?;
            let hash = format!("{:x}", hasher.finalize());
            if size != artifact.bytes || hash != artifact.sha256 {
                let _ = fs::remove_file(&partial);
                bail!("downloaded model failed integrity verification");
            }
            fs::rename(&partial, &staged)?;
            fs::rename(&staged, &installed)
                .with_context(|| format!("failed to install {}", artifact.name))?;
        }
        if cancel.load(Ordering::Relaxed) {
            bail!("model download cancelled");
        }
        fs::write(directory.join(marker), b"verified\n")?;
        Ok(())
    })();
    let _ = fs::remove_dir_all(&staging);
    result
}

pub fn generation_valid(directory: &Path) -> bool {
    directory.join(READY_MARKER).is_file() && artifacts_valid(directory)
}

fn artifacts_valid(directory: &Path) -> bool {
    artifacts_valid_for(directory, ARTIFACTS)
}

fn artifacts_valid_for(directory: &Path, artifacts: &[Artifact<'_>]) -> bool {
    artifacts
        .iter()
        .all(|artifact| verify(&directory.join(artifact.name), artifact).is_ok())
}

fn verify(path: &Path, artifact: &Artifact<'_>) -> Result<()> {
    if fs::metadata(path)?.len() != artifact.bytes {
        bail!("size mismatch");
    }
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    if format!("{:x}", hasher.finalize()) != artifact.sha256 {
        bail!("hash mismatch");
    }
    Ok(())
}

/// Bundled offline model seed staged by the Windows packager under
/// `models/essential`: exactly the three pinned files of the default INT8 CTC
/// generation (`ARTIFACTS` = INT8 ASR weights + vocabulary + Silero VAD). Copying
/// this seed in lets a fresh profile start with a working default model without
/// any network download.
///
/// Caller requirement: this function is intentionally NOT internally synchronized
/// and takes no lock. It MUST be called by the single exclusive writer of the
/// profile, before `ModelManager::new` is constructed on the same `models_dir`,
/// so no download thread, variant selection or other writer can race the seed
/// install. It never touches the network: bytes are copied only from
/// `source_root`.
///
/// Behaviour:
/// * Returns `Ok(false)` without writing anything when the default generation is
///   already fully verified (idempotent repeat; `source_root` is never modified).
/// * Accepts only the exact pinned artifacts. Every source file must be present
///   and match the pinned byte count and SHA-256, otherwise it fails closed and
///   leaves `models_dir` untouched.
/// * Never overwrites a differing pre-existing file, the selection file, or any
///   advanced-variant/other model file. Only the three pinned names are written.
/// * Copies each missing file into a staging area, re-verifies the copied bytes,
///   then renames it into place. A leftover staging tree from an interrupted run
///   is discarded and the run recovers by reusing already-valid files.
/// * Publishes the `.verified` marker last, only after an in-place re-verification
///   of the whole generation, so an interruption can never leave an invalid marker.
///
/// Returns `Ok(true)` when this call installed (or completed) the seed.
pub fn install_essential_seed_if_missing(source_root: &Path, models_dir: &Path) -> Result<bool> {
    install_seed_from_sources(source_root, models_dir, ARTIFACTS, READY_MARKER)
}

/// Staging directory used while copying seed files into `models_dir`. Kept as a
/// sibling of the models directory (same filesystem, so `rename` stays atomic)
/// and named so it can never be mistaken for a model file.
fn seed_staging_dir(models_dir: &Path) -> PathBuf {
    models_dir.with_extension("seed-staging")
}

/// Shared implementation, also exercised by tests with small synthetic pins.
/// Installs `artifacts` from `source_root` into `models_dir` and publishes
/// `marker` last. See [`install_essential_seed_if_missing`] for the contract.
fn install_seed_from_sources(
    source_root: &Path,
    models_dir: &Path,
    artifacts: &[Artifact<'_>],
    marker: &str,
) -> Result<bool> {
    let refs: Vec<&Artifact<'_>> = artifacts.iter().collect();
    if addon_ready(models_dir, &refs, marker) {
        return Ok(false);
    }

    // Validate the whole plan up front so a bad source, or a conflicting target,
    // fails closed before anything in `models_dir` is modified.
    let mut to_copy: Vec<&Artifact<'_>> = Vec::new();
    for artifact in artifacts {
        let source = source_root.join(artifact.name);
        if !source.is_file() {
            bail!("essential seed source file missing: {}", source.display());
        }
        verify(&source, artifact).with_context(|| {
            format!(
                "essential seed source failed pinned verification: {}",
                artifact.name
            )
        })?;
        let target = models_dir.join(artifact.name);
        if verify(&target, artifact).is_ok() {
            continue; // identical, already-verified copy present (resume).
        }
        if target.exists() {
            bail!(
                "refusing to overwrite a different existing file: {}",
                artifact.name
            );
        }
        to_copy.push(artifact);
    }

    fs::create_dir_all(models_dir)
        .with_context(|| format!("failed to create {}", models_dir.display()))?;

    // Recover a seed interrupted mid-copy: drop any stale staging tree first.
    let staging = seed_staging_dir(models_dir);
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging)?;

    let result = (|| -> Result<()> {
        for artifact in &to_copy {
            let source = source_root.join(artifact.name);
            let staged = staging.join(artifact.name);
            fs::copy(&source, &staged).with_context(|| {
                format!("failed to stage essential seed file: {}", artifact.name)
            })?;
            // Re-verify the copied bytes on disk, not the source we already hashed.
            verify(&staged, artifact).with_context(|| {
                format!(
                    "copied essential seed bytes failed verification: {}",
                    artifact.name
                )
            })?;
            let target = models_dir.join(artifact.name);
            if target.exists() {
                bail!(
                    "refusing to overwrite a different existing file: {}",
                    artifact.name
                );
            }
            fs::rename(&staged, &target).with_context(|| {
                format!("failed to publish essential seed file: {}", artifact.name)
            })?;
        }
        Ok(())
    })();
    let _ = fs::remove_dir_all(&staging);
    result?;

    // Publish `.verified` only after the whole generation re-verifies in place.
    if !artifacts
        .iter()
        .all(|artifact| verify(&models_dir.join(artifact.name), artifact).is_ok())
    {
        bail!("staged essential seed generation is incomplete");
    }
    let marker_path = models_dir.join(marker);
    let marker_partial = models_dir.join(format!("{marker}.partial"));
    fs::write(&marker_partial, b"verified\n")?;
    fs::rename(&marker_partial, &marker_path)
        .with_context(|| format!("failed to publish {}", marker_path.display()))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        net::TcpListener,
        sync::mpsc,
        thread,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn temp_directory(name: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("gigaam-{name}-{}-{unique}", std::process::id()))
    }

    fn sha256(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }

    fn serve_once(body: &'static [u8]) -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0_u8; 1024];
            let _ = stream.read(&mut request);
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .unwrap();
            stream.write_all(body).unwrap();
        });
        (format!("http://{address}/artifact"), handle)
    }

    #[test]
    fn partial_file_is_never_installed() {
        let directory = temp_directory("model-partial-test");
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("v3_e2e_ctc.int8.onnx.partial"), b"partial").unwrap();
        assert!(!artifacts_valid(&directory));
        assert!(!directory.join("v3_e2e_ctc.int8.onnx").exists());
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn complete_generation_requires_marker_size_and_hash() {
        let directory = temp_directory("model-generation-test");
        fs::create_dir_all(&directory).unwrap();
        let bytes = b"verified artifact";
        let hash = sha256(bytes);
        let artifact = Artifact {
            name: "model.bin",
            url: "unused",
            bytes: bytes.len() as u64,
            sha256: &hash,
        };

        fs::write(directory.join(artifact.name), bytes).unwrap();
        assert!(artifacts_valid_for(
            &directory,
            std::slice::from_ref(&artifact)
        ));
        assert!(!directory.join(READY_MARKER).exists());

        fs::write(directory.join(READY_MARKER), b"verified\n").unwrap();
        assert!(directory.join(READY_MARKER).is_file());
        fs::write(directory.join(artifact.name), b"wrong artifact").unwrap();
        assert!(!artifacts_valid_for(&directory, &[artifact]));
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn cancellation_keeps_previous_generation() {
        let directory = temp_directory("model-cancel-test");
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("existing.bin"), b"keep me").unwrap();
        let status = Arc::new(Mutex::new(ModelStatus {
            installed: true,
            downloading: true,
            downloaded_bytes: 0,
            total_bytes: 1,
            error: None,
        }));
        let cancel = AtomicBool::new(true);
        let hash = sha256(b"x");
        let artifact = Artifact {
            name: "model.bin",
            url: "http://127.0.0.1:1/not-used",
            bytes: 1,
            sha256: &hash,
        };

        let error = download_artifacts(&directory, &status, &cancel, &[artifact]).unwrap_err();
        assert!(error.to_string().contains("cancelled"));
        assert_eq!(
            fs::read(directory.join("existing.bin")).unwrap(),
            b"keep me"
        );
        assert!(
            !directory
                .with_extension("staging")
                .join(READY_MARKER)
                .exists()
        );
        let _ = fs::remove_dir_all(&directory);
        let _ = fs::remove_dir_all(directory.with_extension("staging"));
    }

    #[test]
    fn downloads_verifies_and_atomically_replaces_generation() {
        let directory = temp_directory("model-download-test");
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("old.bin"), b"old generation").unwrap();
        let body = b"new model generation";
        let hash = sha256(body);
        let (url, server) = serve_once(body);
        let artifact = Artifact {
            name: "model.bin",
            url: &url,
            bytes: body.len() as u64,
            sha256: &hash,
        };
        let status = Arc::new(Mutex::new(ModelStatus {
            installed: false,
            downloading: true,
            downloaded_bytes: 0,
            total_bytes: body.len() as u64,
            error: None,
        }));

        download_artifacts(
            &directory,
            &status,
            &AtomicBool::new(false),
            std::slice::from_ref(&artifact),
        )
        .unwrap();
        server.join().unwrap();
        assert_eq!(fs::read(directory.join("model.bin")).unwrap(), body);
        assert!(directory.join(READY_MARKER).is_file());
        assert!(!directory.join("old.bin").exists());
        assert!(!directory.with_extension("previous").exists());
        assert!(artifacts_valid_for(&directory, &[artifact]));
        assert_eq!(status.lock().unwrap().downloaded_bytes, body.len() as u64);
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn rejects_download_with_wrong_hash_without_replacing_generation() {
        let directory = temp_directory("model-hash-test");
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("old.bin"), b"old generation").unwrap();
        let body = b"downloaded bytes";
        let (url, server) = serve_once(body);
        let artifact = Artifact {
            name: "model.bin",
            url: &url,
            bytes: body.len() as u64,
            sha256: &sha256(b"different bytes"),
        };
        let status = Arc::new(Mutex::new(ModelStatus {
            installed: true,
            downloading: true,
            downloaded_bytes: 0,
            total_bytes: body.len() as u64,
            error: None,
        }));

        let error = download_artifacts(&directory, &status, &AtomicBool::new(false), &[artifact])
            .unwrap_err();
        server.join().unwrap();
        assert!(error.to_string().contains("integrity verification"));
        assert_eq!(
            fs::read(directory.join("old.bin")).unwrap(),
            b"old generation"
        );
        assert!(!directory.join("model.bin").exists());
        let _ = fs::remove_dir_all(&directory);
        let _ = fs::remove_dir_all(directory.with_extension("staging"));
    }

    #[test]
    fn manager_rejects_parallel_downloads() {
        let directory = temp_directory("model-parallel-test");
        let manager = ModelManager::new(directory.clone());
        manager.status.lock().unwrap().downloading = true;
        let (sender, _receiver) = mpsc::channel();
        let error = manager.start(Some(sender)).unwrap_err();
        assert!(error.to_string().contains("already active"));
        let _ = fs::remove_dir_all(directory);
    }
}

// TDD acceptance tests for typed model-variant selection (appended by the variant work).

#[cfg(test)]
mod variant_tests {
    use super::*;
    use std::{
        net::TcpListener,
        thread,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn temp_dir(name: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "gigaam-{name}-{}-{unique}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        directory
    }

    fn sha256(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }

    fn serve_once(body: &'static [u8]) -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0_u8; 1024];
            let _ = stream.read(&mut request);
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .unwrap();
            stream.write_all(body).unwrap();
        });
        (format!("http://{address}/artifact"), handle)
    }

    fn status(downloaded: u64) -> Arc<Mutex<ModelStatus>> {
        Arc::new(Mutex::new(ModelStatus {
            installed: false,
            downloading: true,
            downloaded_bytes: downloaded,
            total_bytes: 1,
            error: None,
        }))
    }

    #[test]
    fn supported_variants_parse_strictly_and_share_one_default() {
        assert_eq!(ModelVariant::default(), ModelVariant::V3E2eCtcInt8);
        assert_eq!(
            ModelVariant::parse("v3_e2e_ctc.int8").unwrap(),
            ModelVariant::V3E2eCtcInt8
        );
        assert_eq!(
            ModelVariant::parse("v3_e2e_ctc.fp32").unwrap(),
            ModelVariant::V3E2eCtcFp32
        );
        assert_eq!(
            ModelVariant::parse("v3_e2e_ctc").unwrap(),
            ModelVariant::V3E2eCtcInt8
        );
        assert_eq!(ModelVariant::V3E2eCtcFp32.precision(), "fp32");
        assert_eq!(ModelVariant::V3E2eCtcInt8.asr_file(), "v3_e2e_ctc.int8.onnx");
        assert_eq!(ModelVariant::V3E2eCtcFp32.asr_file(), "v3_e2e_ctc.onnx");
    }

    #[test]
    fn unsupported_model_families_are_rejected_with_one_message() {
        for id in [
            "v3_e2e_ctc.rnnt",
            "v3_e2e_ctc.fp16",
            "v3_e2e_ctc.bf16",
            "whisper_large_v3",
            "v3_unknown",
            "",
        ] {
            let error = ModelVariant::parse(id).unwrap_err();
            assert!(
                error.to_string().contains("unsupported model variant"),
                "{id}: {error}"
            );
        }
    }

    #[test]
    fn selection_defaults_to_int8_and_round_trips_on_disk() {
        let directory = temp_dir("variant-selection");
        assert_eq!(selected_variant(&directory).unwrap(), ModelVariant::default());
        assert!(!variant_ready(&directory, ModelVariant::V3E2eCtcFp32));
        write_selection(&directory, ModelVariant::V3E2eCtcFp32).unwrap();
        assert_eq!(
            selected_variant(&directory).unwrap(),
            ModelVariant::V3E2eCtcFp32
        );
        // Repeated writes must replace the selection file (Windows round trip).
        write_selection(&directory, ModelVariant::V3E2eCtcInt8).unwrap();
        assert_eq!(
            selected_variant(&directory).unwrap(),
            ModelVariant::V3E2eCtcInt8
        );
        write_selection(&directory, ModelVariant::V3E2eCtcFp32).unwrap();
        assert_eq!(
            selected_variant(&directory).unwrap(),
            ModelVariant::V3E2eCtcFp32
        );
        assert!(!directory
            .join(format!("{SELECTION_FILE}.partial"))
            .exists());
        assert!(!variant_ready(&directory, ModelVariant::V3E2eCtcFp32));
        fs::remove_file(directory.join(SELECTION_FILE)).unwrap();
        assert_eq!(selected_variant(&directory).unwrap(), ModelVariant::default());
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn invalid_selection_file_is_reported_not_silently_downgraded() {
        let directory = temp_dir("variant-invalid-selection");
        fs::write(directory.join(SELECTION_FILE), b"v3_e2e_ctc.rnnt\n").unwrap();
        let error = selected_variant(&directory).unwrap_err();
        assert!(error.to_string().contains("unsupported model variant"), "{error}");
        let manager = ModelManager::new(directory.clone());
        assert_eq!(manager.selected(), ModelVariant::default());
        let status = manager.status();
        assert!(!status.installed);
        assert!(
            status
                .error
                .as_deref()
                .unwrap_or("")
                .contains("unsupported model variant")
        );
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn selecting_an_uninstalled_variant_is_rejected() {
        let directory = temp_dir("variant-select-uninstalled");
        let manager = ModelManager::new(directory.clone());
        let error = manager.select(ModelVariant::V3E2eCtcFp32).unwrap_err();
        assert!(error.to_string().contains("not installed"), "{error}");
        assert_eq!(manager.selected(), ModelVariant::default());
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn select_is_rejected_while_a_download_is_active() {
        let directory = temp_dir("variant-select-busy");
        let manager = ModelManager::new(directory.clone());
        manager.status.lock().unwrap().downloading = true;
        let error = manager.select(ModelVariant::default()).unwrap_err();
        assert!(error.to_string().contains("already active"), "{error}");
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn variants_publish_precision_size_and_shared_assets() {
        let directory = temp_dir("variant-status");
        let manager = ModelManager::new(directory.clone());
        let variants = manager.variants();
        assert_eq!(variants.len(), ModelVariant::COUNT);
        assert_eq!(variants[0].id, "v3_e2e_ctc.int8");
        assert_eq!(variants[0].precision, "int8");
        assert_eq!(variants[0].total_bytes, 227_222_878);
        assert!(!variants[0].installed);
        assert_eq!(variants[1].id, "v3_e2e_ctc.fp32");
        assert_eq!(variants[1].precision, "fp32");
        assert_eq!(variants[1].total_bytes, 888_279_610);
        let shared = artifacts_for(ModelVariant::V3E2eCtcFp32);
        assert_eq!(shared.len(), 3);
        assert!(shared
            .iter()
            .any(|artifact| artifact.name == "v3_e2e_ctc_vocab.txt"));
        assert!(shared
            .iter()
            .any(|artifact| artifact.name == "silero_vad.onnx"));
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn fp32_pin_matches_the_pinned_upstream_release() {
        let artifacts = artifacts_for(ModelVariant::V3E2eCtcFp32);
        let asr = artifacts
            .iter()
            .find(|artifact| artifact.name == "v3_e2e_ctc.onnx")
            .unwrap();
        assert_eq!(asr.bytes, 885_950_079);
        assert_eq!(
            asr.sha256,
            "377701bd33568f4733feec2db5b2dc12544fd09a5a5dfa69ccf55d161f84027a"
        );
        assert!(asr
            .url
            .contains("322c3b29492673eb7d0b434bfa9dfb8653e34d02"));
        assert!(asr.url.ends_with("/v3_e2e_ctc.onnx?download=true"));
        assert_eq!(artifacts_for(ModelVariant::V3E2eCtcInt8).len(), 3);
    }

    #[test]
    fn rnnt_generations_require_the_pinned_config_and_ctc_does_not() {
        for variant in [ModelVariant::V3RnntFp32, ModelVariant::V3E2eRnntFp32] {
            let artifacts = artifacts_for(variant);
            let config = artifacts
                .iter()
                .find(|artifact| artifact.name == "config.json")
                .unwrap_or_else(|| panic!("{} must pin config.json", variant.id()));
            assert_eq!(config.bytes, 135, "{}", variant.id());
            assert_eq!(
                config.sha256,
                "0641fcf73f4af791c73f05083e38a658ff5dcbee3534a0c61396c10f4b97f0fe",
                "{}",
                variant.id()
            );
            assert!(config
                .url
                .contains("322c3b29492673eb7d0b434bfa9dfb8653e34d02"));
            assert!(config.url.ends_with("/config.json?download=true"));
        }
        for variant in [
            ModelVariant::V3E2eCtcInt8,
            ModelVariant::V3E2eCtcFp32,
            ModelVariant::V3CtcInt8,
            ModelVariant::V3CtcFp32,
            ModelVariant::MultilingualCtcInt8,
            ModelVariant::MultilingualLargeCtcInt8,
        ] {
            assert!(
                artifacts_for(variant)
                    .iter()
                    .all(|artifact| artifact.name != "config.json"),
                "{} must not include config.json",
                variant.id()
            );
        }
    }

    #[test]
    fn addon_install_keeps_the_int8_generation_and_is_idempotent() {
        let directory = temp_dir("variant-addon");
        fs::write(directory.join("v3_e2e_ctc.int8.onnx"), b"existing int8 weights").unwrap();
        fs::write(directory.join(READY_MARKER), b"verified\n").unwrap();
        let body = b"fp32 weights";
        let hash = sha256(body);
        let (url, server) = serve_once(body);
        let artifact = Artifact {
            name: "v3_e2e_ctc.onnx",
            url: &url,
            bytes: body.len() as u64,
            sha256: &hash,
        };
        let status = status(0);

        addon_install(
            &directory,
            &status,
            &AtomicBool::new(false),
            &[&artifact],
            READY_MARKER_FP32,
        )
        .unwrap();
        server.join().unwrap();

        assert!(addon_ready(&directory, &[&artifact], READY_MARKER_FP32));
        assert!(directory.join(READY_MARKER_FP32).is_file());
        assert!(directory.join(READY_MARKER).is_file());
        assert_eq!(
            fs::read(directory.join("v3_e2e_ctc.int8.onnx")).unwrap(),
            b"existing int8 weights"
        );
        assert!(!directory.with_extension("staging").exists());

        // Second run must reuse the verified file without any network access.
        addon_install(
            &directory,
            &status,
            &AtomicBool::new(false),
            &[&artifact],
            READY_MARKER_FP32,
        )
        .unwrap();
        assert!(addon_ready(&directory, &[&artifact], READY_MARKER_FP32));
        assert_eq!(status.lock().unwrap().downloaded_bytes, 2 * body.len() as u64);
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn addon_install_refuses_to_overwrite_a_different_existing_file() {
        let directory = temp_dir("variant-addon-conflict");
        fs::write(directory.join("v3_e2e_ctc.onnx"), b"different bytes").unwrap();
        let hash = sha256(b"expected bytes");
        let artifact = Artifact {
            name: "v3_e2e_ctc.onnx",
            url: "http://127.0.0.1:1/not-used",
            bytes: b"expected bytes".len() as u64,
            sha256: &hash,
        };
        let error = addon_install(
            &directory,
            &status(0),
            &AtomicBool::new(false),
            &[&artifact],
            READY_MARKER_FP32,
        )
        .unwrap_err();
        assert!(error.to_string().contains("refusing to overwrite"), "{error}");
        assert_eq!(
            fs::read(directory.join("v3_e2e_ctc.onnx")).unwrap(),
            b"different bytes"
        );
        assert!(!directory.join(READY_MARKER_FP32).exists());
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn addon_hash_mismatch_leaves_no_marker_and_no_installed_file() {
        let directory = temp_dir("variant-addon-hash");
        let body = b"corrupt bytes";
        let hash = sha256(b"expected bytes");
        let (url, server) = serve_once(body);
        let artifact = Artifact {
            name: "v3_e2e_ctc.onnx",
            url: &url,
            bytes: body.len() as u64,
            sha256: &hash,
        };
        let error = addon_install(
            &directory,
            &status(0),
            &AtomicBool::new(false),
            &[&artifact],
            READY_MARKER_FP32,
        )
        .unwrap_err();
        server.join().unwrap();
        assert!(error.to_string().contains("integrity verification"), "{error}");
        assert!(!directory.join("v3_e2e_ctc.onnx").exists());
        assert!(!directory.join(READY_MARKER_FP32).exists());
        assert!(!directory.with_extension("staging").exists());
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn default_install_preserves_cached_fp32_and_repairs_a_corrupt_int8_copy() {
        let directory = temp_dir("variant-preserve-fp32");
        let fp32 = b"fp32 weights";
        let shared = b"shared vocab";
        let int8 = b"int8 weights";
        fs::write(directory.join("v3_e2e_ctc.onnx"), fp32).unwrap();
        fs::write(directory.join("v3_e2e_ctc.int8.onnx"), b"corrupt").unwrap();
        fs::write(directory.join("v3_e2e_ctc_vocab.txt"), shared).unwrap();
        write_selection(&directory, ModelVariant::V3E2eCtcFp32).unwrap();

        let (url, server) = serve_once(int8);
        let int8_hash = sha256(int8);
        let int8_artifact = Artifact {
            name: "v3_e2e_ctc.int8.onnx",
            url: &url,
            bytes: int8.len() as u64,
            sha256: &int8_hash,
        };
        let shared_hash = sha256(shared);
        let shared_artifact = Artifact {
            name: "v3_e2e_ctc_vocab.txt",
            url: "http://127.0.0.1:1/not-used",
            bytes: shared.len() as u64,
            sha256: &shared_hash,
        };
        let status = status(0);

        install_generation(
            &directory,
            &status,
            &AtomicBool::new(false),
            &[int8_artifact, shared_artifact],
            READY_MARKER,
        )
        .unwrap();
        server.join().unwrap();

        assert_eq!(
            fs::read(directory.join("v3_e2e_ctc.int8.onnx")).unwrap(),
            int8
        );
        assert_eq!(fs::read(directory.join("v3_e2e_ctc.onnx")).unwrap(), fp32);
        assert_eq!(
            selected_variant(&directory).unwrap(),
            ModelVariant::V3E2eCtcFp32
        );
        assert!(addon_ready(
            &directory,
            &[&int8_artifact, &shared_artifact],
            READY_MARKER
        ));
        let _ = fs::remove_dir_all(directory);
    }

    #[test]
    fn failed_variant_download_keeps_a_ready_selected_variant_installed() {
        let mut state = ModelStatus {
            installed: true,
            downloading: true,
            downloaded_bytes: 12,
            total_bytes: 888_279_610,
            error: None,
        };

        let requested_ready = apply_outcome(
            &mut state,
            false,
            true,
            Some("model download cancelled".to_owned()),
        );

        assert!(!requested_ready);
        assert!(!state.downloading);
        assert!(state.installed);
        assert_eq!(state.error.as_deref(), Some("model download cancelled"));
    }

    #[test]
    fn starting_int8_after_fp32_reports_the_int8_total_and_clears_errors() {
        let directory = temp_dir("variant-int8-total");
        let manager = ModelManager::new(directory.clone());
        {
            let mut status = manager.status.lock().unwrap();
            status.downloading = true;
            status.total_bytes = 888_279_610;
            status.error = Some("fp32 failed".to_owned());
        }
        let error = manager.begin(ModelVariant::V3E2eCtcInt8).unwrap_err();
        assert!(error.to_string().contains("already active"), "{error}");
        manager.status.lock().unwrap().downloading = false;

        manager.begin(ModelVariant::V3E2eCtcInt8).unwrap();

        let status = manager.status();
        assert!(status.downloading);
        assert_eq!(status.total_bytes, 227_222_878);
        assert_eq!(status.downloaded_bytes, 0);
        assert_eq!(status.error, None);
        let _ = fs::remove_dir_all(directory);
    }

    /// Model-card copy must stay complete and honest: every variant described,
    /// a stated limitation, no duplicated precision/VRAM/byte wall, and each
    /// capability claim tied to the variant's own flags rather than a snapshot
    /// of the exact wording.
    #[test]
    fn recommended_use_is_complete_and_matches_variant_capabilities() {
        let mut seen = std::collections::BTreeSet::new();
        for variant in ModelVariant::ALL {
            let text = variant.recommended_use();
            let lower = text.to_lowercase();
            let id = variant.id();

            let chars = text.chars().count();
            assert!((60..=210).contains(&chars), "{id}: {chars} chars: {text}");
            assert!(seen.insert(text), "{id}: duplicated description: {text}");
            assert!(lower.contains("ограничение"), "{id}: no limitation: {text}");
            assert!(!text.ends_with(' '), "{id}: trailing space: {text}");

            // Precision, VRAM hint and byte totals are separate `VariantInfo`
            // fields; the prose must not repeat them as a technical wall.
            for banned in ["int8", "fp32", "vram", "sha256", " гб", " мб"] {
                assert!(!lower.contains(banned), "{id}: repeats {banned:?}: {text}");
            }
            // No unproven accuracy claim: the repository has timings, not a
            // quality comparison between precisions.
            for banned in ["макс", "высшая точность", "наивысш", "точнее", "превосход"] {
                assert!(!lower.contains(banned), "{id}: unproven {banned:?}: {text}");
            }

            if variant.is_sidecar_rnnt() {
                assert!(lower.contains("sidecar"), "{id}: sidecar dependency missing");
                assert!(
                    lower.contains("python") || lower.contains("docker"),
                    "{id}: sidecar prerequisite missing"
                );
            } else {
                assert!(!lower.contains("sidecar"), "{id}: sidecar named for a native model");
            }

            if variant.has_native_punctuation() {
                assert!(lower.contains("пунктуац"), "{id}: punctuation not stated");
                assert!(
                    !lower.contains("без встроенной пунктуации"),
                    "{id}: native punctuation denied: {text}"
                );
            } else {
                assert!(
                    lower.contains("без встроенной пунктуации"),
                    "{id}: missing punctuation caveat: {text}"
                );
                assert!(
                    lower.contains("правил") || lower.contains("корректур"),
                    "{id}: missing local punctuation fallback: {text}"
                );
            }
        }
    }
}

// TDD acceptance tests for the offline essential model seed (synthetic pins only).
#[cfg(test)]
mod seed_tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "gigaam-seed-{name}-{}-{unique}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        directory
    }

    fn sha256(bytes: &[u8]) -> String {
        format!("{:x}", Sha256::digest(bytes))
    }

    /// One synthetic pinned file: name, exact bytes and their SHA-256.
    struct Fixture {
        name: &'static str,
        bytes: Vec<u8>,
        sha: String,
    }

    impl Fixture {
        fn new(name: &'static str, bytes: &[u8]) -> Self {
            Self {
                name,
                bytes: bytes.to_vec(),
                sha: sha256(bytes),
            }
        }

        fn artifact(&self) -> Artifact<'_> {
            Artifact {
                name: self.name,
                url: "unused-offline",
                bytes: self.bytes.len() as u64,
                sha256: &self.sha,
            }
        }

        fn write(&self, directory: &Path) {
            fs::write(directory.join(self.name), &self.bytes).unwrap();
        }
    }

    fn artifacts_of(fixtures: &[Fixture]) -> Vec<Artifact<'_>> {
        fixtures.iter().map(Fixture::artifact).collect()
    }

    fn seed_fixtures() -> [Fixture; 3] {
        [
            Fixture::new("weights.bin", b"int8 weights payload"),
            Fixture::new("vocab.txt", b"<blk>\na\nb\n"),
            Fixture::new("vad.onnx", b"silero vad bytes"),
        ]
    }

    #[test]
    fn installs_seed_then_is_a_noop_and_never_touches_source() {
        let root = temp_dir("install");
        let source = root.join("models-essential");
        let models = root.join("models");
        fs::create_dir_all(&source).unwrap();
        let fixtures = seed_fixtures();
        for fixture in &fixtures {
            fixture.write(&source);
        }
        let source_before: Vec<Vec<u8>> = fixtures
            .iter()
            .map(|fixture| fs::read(source.join(fixture.name)).unwrap())
            .collect();
        let artifacts = artifacts_of(&fixtures);

        let installed =
            install_seed_from_sources(&source, &models, &artifacts, READY_MARKER).unwrap();
        assert!(installed);
        assert!(addon_ready(
            &models,
            &artifacts.iter().collect::<Vec<_>>(),
            READY_MARKER
        ));
        for fixture in &fixtures {
            assert_eq!(fs::read(models.join(fixture.name)).unwrap(), fixture.bytes);
        }
        assert!(models.join(READY_MARKER).is_file());
        assert!(!seed_staging_dir(&models).exists());

        // Idempotent repeat: no writes, returns false, source unchanged.
        let again = install_seed_from_sources(&source, &models, &artifacts, READY_MARKER).unwrap();
        assert!(!again);
        let source_after: Vec<Vec<u8>> = fixtures
            .iter()
            .map(|fixture| fs::read(source.join(fixture.name)).unwrap())
            .collect();
        assert_eq!(source_before, source_after);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn protects_existing_unrelated_models_selection_and_advanced_files() {
        let root = temp_dir("protect");
        let source = root.join("models-essential");
        let models = root.join("models");
        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(&models).unwrap();
        let fixtures = seed_fixtures();
        for fixture in &fixtures {
            fixture.write(&source);
        }
        let artifacts = artifacts_of(&fixtures);

        // Pre-existing unrelated + advanced + selection files must survive.
        fs::write(models.join("v3_e2e_ctc.onnx"), b"fp32 advanced weights").unwrap();
        fs::write(models.join("unrelated.onnx"), b"some other model").unwrap();
        fs::write(models.join(SELECTION_FILE), b"v3_e2e_ctc.fp32\n").unwrap();

        let installed =
            install_seed_from_sources(&source, &models, &artifacts, READY_MARKER).unwrap();
        assert!(installed);
        assert_eq!(
            fs::read(models.join("v3_e2e_ctc.onnx")).unwrap(),
            b"fp32 advanced weights"
        );
        assert_eq!(
            fs::read(models.join("unrelated.onnx")).unwrap(),
            b"some other model"
        );
        assert_eq!(
            fs::read(models.join(SELECTION_FILE)).unwrap(),
            b"v3_e2e_ctc.fp32\n"
        );
        for fixture in &fixtures {
            assert_eq!(fs::read(models.join(fixture.name)).unwrap(), fixture.bytes);
        }
        assert!(models.join(READY_MARKER).is_file());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn refuses_to_overwrite_a_differing_target_without_marker() {
        let root = temp_dir("conflict");
        let source = root.join("models-essential");
        let models = root.join("models");
        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(&models).unwrap();
        let fixtures = seed_fixtures();
        for fixture in &fixtures {
            fixture.write(&source);
        }
        let artifacts = artifacts_of(&fixtures);
        // A differing file already sits at one pinned destination.
        fs::write(models.join(fixtures[0].name), b"different bytes altogether").unwrap();

        let error =
            install_seed_from_sources(&source, &models, &artifacts, READY_MARKER).unwrap_err();
        assert!(
            error.to_string().contains("refusing to overwrite"),
            "{error}"
        );
        assert_eq!(
            fs::read(models.join(fixtures[0].name)).unwrap(),
            b"different bytes altogether"
        );
        // Nothing else may have been published and no marker written.
        assert!(!models.join(fixtures[1].name).exists());
        assert!(!models.join(fixtures[2].name).exists());
        assert!(!models.join(READY_MARKER).exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn bad_source_fails_closed_before_touching_models_dir() {
        let root = temp_dir("bad-source");
        let source = root.join("models-essential");
        let models = root.join("models");
        fs::create_dir_all(&source).unwrap();
        let fixtures = seed_fixtures();
        let artifacts = artifacts_of(&fixtures);

        // Missing source file: nothing copied, no models_dir created.
        let error =
            install_seed_from_sources(&source, &models, &artifacts, READY_MARKER).unwrap_err();
        assert!(error.to_string().contains("source file missing"), "{error}");
        assert!(!models.join(READY_MARKER).exists());
        assert!(!models.join(fixtures[0].name).exists());

        // Corrupt source (wrong bytes, right name): pinned verification fails closed.
        fs::write(source.join(fixtures[0].name), b"tampered bytes").unwrap();
        fixtures[1].write(&source);
        fixtures[2].write(&source);
        let error =
            install_seed_from_sources(&source, &models, &artifacts, READY_MARKER).unwrap_err();
        assert!(error.to_string().contains("pinned verification"), "{error}");
        assert!(!models.join(READY_MARKER).exists());
        assert!(!models.join(fixtures[0].name).exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn recovers_a_partially_interrupted_seed() {
        let root = temp_dir("recover");
        let source = root.join("models-essential");
        let models = root.join("models");
        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(&models).unwrap();
        let fixtures = seed_fixtures();
        for fixture in &fixtures {
            fixture.write(&source);
        }
        let artifacts = artifacts_of(&fixtures);

        // Simulate a crash after one file was copied but before the marker:
        // one valid target present, one corrupt stale staging tree left behind.
        fs::write(models.join(fixtures[0].name), &fixtures[0].bytes).unwrap();
        let staging = seed_staging_dir(&models);
        fs::create_dir_all(&staging).unwrap();
        fs::write(staging.join(fixtures[1].name), b"half written junk").unwrap();

        let installed =
            install_seed_from_sources(&source, &models, &artifacts, READY_MARKER).unwrap();
        assert!(installed);
        for fixture in &fixtures {
            assert_eq!(fs::read(models.join(fixture.name)).unwrap(), fixture.bytes);
        }
        assert!(models.join(READY_MARKER).is_file());
        assert!(!staging.exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn marker_absent_when_only_valid_files_exist_is_completed() {
        let root = temp_dir("complete-marker");
        let source = root.join("models-essential");
        let models = root.join("models");
        fs::create_dir_all(&source).unwrap();
        fs::create_dir_all(&models).unwrap();
        let fixtures = seed_fixtures();
        for fixture in &fixtures {
            fixture.write(&source);
        }
        let artifacts = artifacts_of(&fixtures);
        // All three valid targets present but marker never published (crash just
        // before the final step). The run must just publish the marker.
        for fixture in &fixtures {
            fs::write(models.join(fixture.name), &fixture.bytes).unwrap();
        }

        let installed =
            install_seed_from_sources(&source, &models, &artifacts, READY_MARKER).unwrap();
        assert!(installed);
        assert!(models.join(READY_MARKER).is_file());
        assert!(addon_ready(
            &models,
            &artifacts.iter().collect::<Vec<_>>(),
            READY_MARKER
        ));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn public_install_requires_the_real_pinned_sources() {
        let root = temp_dir("public");
        let source = root.join("models-essential");
        let models = root.join("models");
        fs::create_dir_all(&source).unwrap();

        // Empty source: the public wrapper targets the real pinned INT8
        // generation, so it fails closed naming a pinned file and writes nothing.
        let error = install_essential_seed_if_missing(&source, &models).unwrap_err();
        assert!(error.to_string().contains("source file missing"), "{error}");
        assert!(
            error.to_string().contains("v3_e2e_ctc.int8.onnx"),
            "{error}"
        );
        assert!(!models.join(READY_MARKER).exists());
        let _ = fs::remove_dir_all(root);
    }
}
