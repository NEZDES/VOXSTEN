# Changelog

## 0.3.6 · SYNTHESIS · 2026-12-08

Саммаризация становится полноценной рабочей областью: именованные профили, раздельные бюджеты контекста и генерации, библиотека промптов и честный журнал операции.

- **Профили провайдеров.** Несколько сохранённых подключений с собственным именем, адресом, моделью, температурой, лимитом генерации, контекстом, таймаутом, уровнем рассуждения и стратегией фрагментов. API, Ollama и локальный GGUF; готовые пресеты OpenRouter, NVIDIA NIM, Ollama, LM Studio и свой адрес. Активный профиль применяется к новым запускам. Ключи хранятся в системном хранилище, а не в настройках; дубликат профиля ключ не копирует.
- **Контекст и генерация раздельно.** Окно модели задаётся в токенах контекста, ответ — отдельным лимитом генерации (по умолчанию 8192). «Авто» оставляет один запрос, если расшифровка помещается; «Одним запросом» всегда отправляет её целиком; «По фрагментам» делит текст по абзацам и предложениям и иерархически сводит результат в единый документ.
- **Библиотека промптов.** Шесть встроенных промптов только для чтения — краткая выжимка, подробный разбор, протокол встречи, техническая дискуссия, только задачи и корректура. Свои именованные промпты можно создавать, дублировать, переименовывать и удалять; название задаётся на русском и английском.
- **Поток и журнал.** Предпросмотр ответа по мере генерации, отмена запуска, этапы обработки, реальные метрики токенов и времени. Рассуждение модели показывается только если провайдер его вернул, только для текущей операции; оно не сохраняется и не попадает в копируемую диагностику, но может содержать фрагменты исходного текста. Ключи в журнал не попадают.
- **Надёжность.** Неудачный или отменённый запуск не перезаписывает сохранённое саммари. Невозможный бюджет контекста возвращает понятную ошибку, а не молча урезает лимит пользователя. Прежние плоские настройки саммаризации переносятся в первый профиль; сохранённые ключи остаются доступны.
- **Сохранено:** локальный GGUF и Ollama, запись и импорт, локальный ASR, библиотека, редактор, диаризация, сравнение моделей, заметки, телеметрия исполнения и Google Drive Backup.

Ограничения: сборки не подписаны; пресеты подключений — отправная точка, а не сертификация стороннего сервиса, а доступность и каталог моделей зависят от аккаунта; внешний профиль получает текст расшифровки и промпт; локальному GGUF нужны runtime и модель; саммари требует проверки фактов. Публичные бинарники — Windows x64. Проверки: frontend-набор, Rust-тесты и нативный smoke на упакованной сборке.

### English

0.3.6 SYNTHESIS turns summarization into a full workspace: named profiles, separate context and generation budgets, a prompt library and a truthful operation log.

- **Provider profiles.** Multiple saved connections, each with its own name, endpoint, model, temperature, generation limit, context window, timeout, reasoning level and chunk strategy. API, Ollama and local GGUF; built-in presets for OpenRouter, NVIDIA NIM, Ollama, LM Studio and a custom endpoint. The active profile is used for new runs. Keys live in the system credential store, not settings; duplicating a profile does not copy its key.
- **Separate context and generation.** The model window is set in context tokens; the answer has its own generation limit (8192 by default). Auto keeps a single request when the transcript fits; Single always sends it whole; Chunked splits by paragraphs and sentences, then reduces hierarchically into one coherent document.
- **Prompt library.** Six read-only built-ins — brief, detailed, meeting notes, technical discussion, actions only and proofread. Create, duplicate, rename and delete your own named prompts, with separate Russian and English names.
- **Streaming and log.** A live preview while the answer is generated, cancellation, processing stages and real token/time metrics. Model reasoning appears only when the provider returns it, only for the current operation; it is not persisted or included in copied diagnostics, but it may quote source text. Keys never enter the log.
- **Reliability.** A failed or cancelled run does not overwrite the saved summary. An impossible context budget returns a clear error instead of silently lowering the user's limit. Existing flat summarization settings migrate into the first profile; saved keys remain available.
- **Preserved:** local GGUF and Ollama, capture and import, local ASR, library, editor, diarization, model comparison, notes, runtime telemetry and Google Drive Backup.

Limits: builds are unsigned; connection presets are starting points, not third-party certification, and availability and model catalog depend on the account; a remote profile receives the transcript and prompt; local GGUF needs its runtime and model; review summary facts. Public binaries target Windows x64. Verification: frontend suite, Rust tests and a native smoke run on the packaged build.

## 0.3.5 · FIELD · 2026-12-04

Экранная сборка: Industrial Editorial, живые ресурсы и фактическое исполнение ASR.

- **Пять режимов захвата** и единая шкала интерфейса; VU — 24 дискретных сегмента на канал по реальному dBFS/RMS, без свечения в покое, на паузе и при финализации.
- **Живая телеметрия:** CPU, RAM процесса, загрузка GPU и VRAM выбранного устройства, выбранная политика/модель и фактическая модель, провайдер и устройство исполнения. Опрос раз в 2 с, без `nvidia-smi` и без блокировки инференса.
- **Сравнение моделей:** техническая матрица и метрики по моделям свёрнуты по умолчанию; расшифровки и действия остаются на месте.
- **Запись и архив:** консоль захвата встроена в Home, ошибки — короткое объяснение плюс раскрываемые точные детали, смещения дорожек учитываются при микшировании и воспроизведении.
- **Надёжность (REFINED):** отмена длинных задач sidecar, отзывчивый health, восстановление PCM16 из сохранённых raw-сэмплов, удаление без «строки без аудио», откат импорта при несовпадении строк, durable WebSocket replay.
- **HARVEST:** резервная копия библиотеки в Google Drive с проверяемым восстановлением, заметки с изображениями, имена спикеров в экспорте, уникальные имена архивов повторных сессий.

Ограничения: артефакты не подписаны; GPU-телеметрия только NVIDIA (DirectML и другие GPU — пустые поля, не нули); восстановление возвращает только полностью записанные сэмплы; резервная копия в Drive односторонняя. Проверки: frontend 28 файлов / 182 теста, Rust 411 passed / 19 ignored, нативный smoke на упакованном portable с реальным CUDA-инференсом.

### English

0.3.5 FIELD is a screen release: Industrial Editorial, live resources and actual ASR execution.

- **Five capture modes** and one interface scale; the VU is back to 24 discrete segments per channel driven by real dBFS/RMS and stays dark when idle, paused or finalizing.
- **Live telemetry:** CPU, process RAM, GPU utilization and VRAM of the used device, selected policy/model plus the actual model, provider and device. Two-second polling, no `nvidia-smi`, no inference lock.
- **Model comparison:** the shared technical matrix and per-model metrics are collapsed by default; transcripts and actions stay in place.
- **Recording and archive:** the capture console is embedded in Home, failures show a short summary plus expandable exact diagnostics, and track offsets are honoured when mixing and playing.
- **Reliability (REFINED):** cancellable long sidecar jobs, responsive health, PCM16 recovery from preserved raw samples, deletion that cannot leave a row without audio, import rollback on row-count mismatch, durable WebSocket replay.
- **HARVEST:** whole-library Google Drive backup with verified restore, notes with images, speaker names in exports, unique archive names for repeated sessions.

Limits: artifacts are unsigned; GPU telemetry is NVIDIA-only through NVML/CUDA (DirectML and other GPUs report empty fields, not zeros); recovery restores only complete samples; the Drive backup is one-way. Verification: frontend 28 files / 182 tests, Rust 411 passed / 19 ignored, native smoke on the packaged portable with real CUDA inference.

## 0.3.3 · HARVEST · 2026-12-02

Селективный перенос полезных возможностей GigaAM Desktop (v0.2.1 → v0.2.3) без слепого merge.
Собственное ядро, REFORGED-интерфейс, OAuth на этапе сборки, CUDA/DirectML и sidecar сохранены.

### Изменения

- **Резервная копия всей библиотеки в Google Drive:** одна актуальная копия рабочего каталога —
  звук, импорт, изображения заметок, база и структура библиотеки. Ручное и автоматическое
  сохранение, прогресс рядом с копиями записей, неизменённые файлы пропускаются, файлы больше
  8 МиБ дозагружаются после обрыва.
- **Проверяемое восстановление:** копия собирается и проверяется в отдельном каталоге
  (контрольные суммы, `PRAGMA quick_check`, пересчёт путей), заменяет библиотеку только после
  подтверждения и перезапуска; прежние файлы остаются для отката.
- **Заметки к записи:** отдельная вкладка «Заметки» с визуальным редактором, вставкой изображений
  и автосохранением; заметки не пересекаются с расшифровкой и саммари.
- **Изображения как файлы:** вставленные картинки хранятся в `images/` по SHA-256 вместо base64 в
  тексте и попадают в резервную копию. Ранее сохранённый base64 остаётся читаемым.
- **Имена спикеров в экспорте:** переименованные говорящие попадают в TXT, SRT и VTT; для
  безымянных сохраняется прежняя метка дорожки.
- **Повторные сессии в одной папке:** архивы получают имена `microphone-<метка>` /
  `tracks-<метка>.json` / `mixed-<метка>.<ext>`, старые архивы мигрируют при запуске, поэтому
  вторая запись больше не перезаписывает микс первой.
- **Точность смешивания:** исправлено дробное смещение дорожек при потоковом микшировании
  (смещение теряло доли секунды).
- **Надёжность:** `rusqlite` собран с `backup` для согласованного снимка базы; согласованный
  снимок читается отдельным read-only соединением, рабочая база не блокируется.

### Ограничения

- Резервная копия односторонняя; удаление старых объектов на Диске не автоматизировано.
- Дозагрузка проверена на имитации Drive; живой аккаунт Google в этой сборке не проверялся.
- Сборка не подписана; SmartScreen может показать предупреждение.

### English

Selective harvest of GigaAM Desktop capabilities (v0.2.1 → v0.2.3) without a blind merge. Our core,
REFORGED interface, build-time OAuth, CUDA/DirectML and the sidecar are preserved.

- **Whole-library Google Drive backup:** one current copy of the working folder — audio, imports,
  note images, database and library structure. Manual and automatic saves, progress next to the
  recording snapshots, unchanged files skipped, files above 8 MiB resume after an interruption.
- **Verified restore:** the copy is assembled and verified in a separate folder (checksums,
  `PRAGMA quick_check`, path rebasing) and replaces the library only after confirmation and restart;
  previous files are kept for rollback.
- **Recording notes:** a separate Notes tab with a visual editor, image insertion and autosave; notes
  never collide with the transcript or the summary.
- **Images as files:** pasted pictures are stored in `images/` by SHA-256 instead of base64 in the
  text and are included in the backup. Previously stored base64 stays readable.
- **Speaker names in exports:** renamed speakers appear in TXT, SRT and VTT; unnamed speakers keep
  the previous track label.
- **Repeated sessions in one folder:** archives use `microphone-<stamp>` / `tracks-<stamp>.json` /
  `mixed-<stamp>.<ext>`, older archives migrate at startup, so a second recording no longer
  overwrites the first mix.
- **Mixing accuracy:** fractional track offsets are preserved in streaming mixing.
- **Reliability:** `rusqlite` is built with `backup` for a consistent database snapshot; the snapshot
  is read through a separate read-only connection and never blocks the live database.

## 0.3.2 · REFORGED · 2026-12-02

Interface release. Recognition core, Flutter sources and Android targets are unchanged.

### Changes since 0.3.1

- **Design system:** shared graphite/burgundy and light tokens, one vector icon set, and unified
  button, field and focus states replace ad-hoc markup across the workstation.
- **App shell:** editorial rail with all five workspaces reachable on the compact 390px bottom bar.
- **Home / History / Transcript:** denser composition, readable metadata, correct Russian plural
  wording, and human-readable model names with identifiers kept secondary.
- **Player:** legible timecodes and a comfortable seek target; the native audio element remains the
  source of truth.
- **Compare:** localized model titles and clearer run layout; no accuracy claims are implied.
- **Settings:** a full control center instead of a modal, with Models and Runtime promoted to
  top-level workspaces so navigation is not duplicated.
- **Runtime:** explicit GPU memory, policy and per-backend state. Capability, availability and
  verified inference are shown as distinct states.
- **Localization:** complete RU/EN parity for the interface, persisted across restarts.

The Windows x64 [installer](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.2/voxsten-0.3.2-windows-x64-setup.exe), [portable ZIP](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.2/voxsten-0.3.2-windows-x64-portable.zip), and [SHA-256 checksums](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.2/SHA256SUMS.txt) are published. Native verification exercised real ASR via DirectML on an RTX 2060. [Verification details](docs/qa/0.3.2-reforged.md) · [Native showcase](docs/showcase/reforged/README.md).

## [0.3.1](https://github.com/NEZDES/VOXSTEN/releases/tag/v0.3.1) · 2026-12-01

Windows x64 desktop release. Download the [NSIS installer](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.1/voxsten-0.3.1-windows-x64-setup.exe) or [portable ZIP](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.1/voxsten-0.3.1-windows-x64-portable.zip) and check the matching [SHA-256 digest](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.1/SHA256SUMS.txt).

### Changes since 0.3.0

- **Security:** Playback asset authorization now limits access to app-data files and exact media paths already associated with a transcription.
- **Runtime:** Inference runs outside the shared processor lock. Model reloads use generation guards, and SQLite uses WAL with a busy timeout.
- **Build:** The Google Drive OAuth client ID can be set at build time. Drive is disabled when it is unset.
- **Documentation:** The Windows build instructions now cover the Tauri build and the Windows packaging script.

The published release notes record verification of CPU and CUDA CTC recognition, RNNT/Ogg through the sidecar, the Windows installer lifecycle, and portable launch.

## Earlier notes

- [0.2.2](docs/releases/v0.2.2.md)
- [0.1.2](docs/releases/v0.1.2.md)
- [0.1.1](docs/releases/v0.1.1.md)
- [0.1.0](docs/releases/v0.1.0.md)
