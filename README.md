<a id="top"></a>

# VØXSTEN · 0.3.6 SYNTHESIS

[![VØXSTEN 0.3.6 SYNTHESIS — запись, локальная расшифровка и саммари](docs/showcase/synthesis/hero.png)](docs/showcase/README.md)

**[Русский](#русский) · [English](#english)**

<a id="download"></a>

**[↓ Установщик для Windows x64](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.6/voxsten-0.3.6-windows-x64-setup.exe)** · **[Релиз 0.3.6](https://github.com/NEZDES/VOXSTEN/releases/tag/v0.3.6)** · **[SHA-256](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.6/SHA256SUMS.txt)**

| Файл релиза | Что это |
| --- | --- |
| `voxsten-0.3.6-windows-x64-setup.exe` | Установщик для Windows x64 |
| [`voxsten-0.3.6-windows-x64-portable.zip`](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.6/voxsten-0.3.6-windows-x64-portable.zip) | Портативная сборка |
| `SHA256SUMS.txt` | Контрольные суммы файлов |

Windows x64 · RU / EN · Dark / Light · MIT. Сборки не подписаны и могут вызвать предупреждение SmartScreen.

**[Быстрый старт](#быстрый-старт)** · **[Quick Start](#quick-start)** · [Документация / Docs](#документация-и-лицензия)

---

## Русский

[Быстрый старт](#быстрый-старт) · [Саммаризация](#саммаризация-профили-контекст-и-промпты) · [Интерфейс](#интерфейс) · [Захват](#пять-режимов-захвата) · [ASR и модели](#локальное-распознавание-и-модели) · [Приватность](#приватность-и-google-drive-backup) · [Требования](#системные-требования)

**VØXSTEN (VOXSTEN) от NZDS/SOFTWARE** — бесплатная рабочая станция с открытым исходным кодом для записи и транскрибации на Windows x64. В одном окне доступны запись созвона, импорт аудио и видео, локальное распознавание речи (ASR), библиотека, редактор и саммаризация. Базовая модель GigaAM распознаёт русскую речь с пунктуацией. После загрузки модели запись, распознавание и редактирование работают офлайн; саммари — локально через Ollama или GGUF либо через выбранный внешний профиль.

**В SYNTHESIS** появились профили саммаризации, библиотека промптов и потоковый предпросмотр. [Примечания к релизу](docs/releases/v0.3.6.md).

### Быстрый старт

1. Запустите установщик или распакуйте **весь** Portable ZIP и откройте `voxsten.exe`. Оставьте DLL рядом с исполняемым файлом. Сборки не подписаны и могут вызвать предупреждение SmartScreen.
2. Загрузите базовую модель с главного экрана по запросу приложения. Потребуется подключение к интернету и около 227 МБ трафика.
3. Откройте аудио или видео либо выберите источник и начните запись. Для созвона выберите «Приложение + микрофон», чтобы захватить собеседников и свой голос.
4. Откройте результат в **Истории**. Щёлкните по таймкоду, прослушайте фрагмент, поправьте текст и экспортируйте расшифровку.
5. Для выжимки откройте вкладку саммари, выберите профиль и промпт, затем запустите обработку. Готовый текст можно проверить и отредактировать.

### Саммаризация: профили, контекст и промпты

Выберите профиль Ollama, локального GGUF или OpenAI-совместимого API. Внешний профиль получает расшифровку и промпт. Проверьте факты в готовом саммари. [Настройки и стратегии обработки](docs/releases/v0.3.6.md#что-нового).

<a id="интерфейс-field"></a>

### Интерфейс

![Редактор расшифровки на русском](docs/showcase/synthesis/screenshots/02-transcript-ru-dark.png)

Редактор в 0.3.6 SYNTHESIS. [Галерея и происхождение снимков](docs/showcase/README.md).

### Пять режимов захвата

| Режим | Что записывает |
| --- | --- |
| Микрофон | Голос с выбранного входа, например интервью или диктовку |
| Системный звук | Звук, который воспроизводится на компьютере |
| Приложение | Звук дерева процессов выбранного приложения Windows |
| Системный звук + микрофон | Воспроизведение и ваш голос на отдельных дорожках |
| Приложение + микрофон | Звук выбранного приложения и ваш голос на отдельных дорожках |

При захвате браузера в запись могут попасть другие вкладки того же дерева процессов. Для импорта подходят WAV, MP3, FLAC, M4A, OGG и MP4 с поддерживаемой аудиодорожкой. Доступность декодирования зависит от кодека внутри контейнера. Для сохранения звука доступны **OGG/Opus** (по умолчанию) и **MP3** для компактных файлов, **FLAC** и **WAV** без потерь.

### Локальное распознавание и модели

- **Русский ASR.** Базовая GigaAM v3 E2E CTC INT8 добавляет пунктуацию. Доступна полноточная FP32 для сравнения, а также дополнительные модели, в том числе многоязычные. Язык интерфейса выбирается отдельно от языка распознавания.
- **Инференс на CPU и GPU.** Локальный движок использует ONNX Runtime. В «Среде выполнения» можно выбрать CPU, автоматический режим с возвратом на CPU или «Только GPU». Для совместимых устройств доступны DirectML и NVIDIA CUDA. В гибридном режиме распознавание идёт на GPU, а детектор голосовой активности (VAD) — на CPU.
- **Сравнение на своём аудио.** Запустите две или больше установленных моделей на одной записи и сопоставьте тексты и время обработки. Исходная расшифровка сохраняется. Для WER/CER нужен эталонный текст; время обработки само по себе не измеряет качество. FP32 требует больше памяти, а качество стоит оценивать на своих материалах.
- **Телеметрия исполнения.** Показывает выбранную политику и фактическую модель, провайдер и устройство после запуска, загрузку CPU и RAM процесса. Загрузка GPU и VRAM доступны для NVIDIA через NVML и относятся ко всему устройству. Для DirectML и других GPU поля могут быть пустыми: отсутствие показания не означает нулевую нагрузку. Совместимость и выигрыш в скорости зависят от модели, оборудования и драйвера.

### Приватность и Google Drive Backup

После установки модели захват, локальная транскрибация, история, редактирование и экспорт работают без интернета. Аудио и текст хранятся на компьютере. Внешний ASR, если его выбрать, отправляет аудио настроенному серверу. Для саммари и корректуры можно подключить локальный Ollama/GGUF или внешний OpenAI-совместимый профиль, которому передаются текст и промпт. Это отдельная настройка: базовой транскрибации LLM не нужна.

| Выбранная функция | Какие данные уходят с компьютера |
| --- | --- |
| Локальный ASR | Аудио не отправляется облачному распознавателю |
| Внешний ASR | Аудио передаётся настроенному серверу |
| Локальное саммари | Текст и промпт остаются на компьютере; нужны Ollama или локальный GGUF |
| Внешнее саммари | Текст и промпт передаются выбранному OpenAI-совместимому профилю |
| Google Drive Backup | Выбранные снимки записей или резервная копия библиотеки загружаются в Google Drive |

**Google Drive Backup** включается отдельно. Доступны ручное и автоматическое копирование. Можно сохранять снимки отдельных записей или копию всей библиотеки, включая звук, импортированные файлы, изображения заметок и снимок базы. Модели, ключи и токены исключены. Приложение проверяет восстановленную библиотеку в отдельном каталоге до переключения. Копирование одностороннее, старые объекты на Drive автоматически не удаляются. Сквозная проверка с живым аккаунтом Google не входила в проверку этого релиза. [Как устроено резервное копирование](docs/GOOGLE_DRIVE_BACKUP.md)

### Системные требования

| Компонент | Требования |
| --- | --- |
| ОС | Windows x64 и Microsoft Edge WebView2 Runtime. Проверенная среда — Windows 11 x64. |
| Базовый режим | CPU, около 227 МБ для стартовой модели и место для записей и дополнительных моделей. GPU, Docker и подписка не требуются. |
| DirectML | Совместимая видеокарта с DirectX 12 и драйвером. |
| NVIDIA CUDA | Совместимая видеокарта NVIDIA и драйвер, CUDA 13 runtime и cuDNN 9. Установка runtime доступна из приложения; полный CUDA Toolkit не нужен. |
| Локальное саммари | Ollama или GGUF-модель; для GGUF также нужен локальный runtime. Внешний профиль требует ключ и сеть. |

Сборки не подписаны. Качество распознавания и саммари зависит от модели, языка, шума и речи; результат требует проверки. После сбоя восстанавливаются только уже записанные полные сэмплы. Публичные бинарники этого релиза — для Windows x64; наличие кода других платформ не означает их поддержку наравне с Windows.

### Документация и лицензия

[Первый запуск и перенос данных](docs/VOXSTEN.md) · [Модели и офлайн-подготовка](docs/MODEL.md) · [Резервные копии](docs/GOOGLE_DRIVE_BACKUP.md) · [Сборка](docs/BUILD.md) · [История версий](CHANGELOG.md) · [Примечания к релизу 0.3.6](docs/releases/v0.3.6.md)

VØXSTEN поддерживает **NZDS/SOFTWARE**. Проект основан на [GigaAM Desktop](https://github.com/kwexz/GigaAM-Desktop) автора **kwexz**. Сохранены исходная [лицензия MIT](LICENSE) и авторское уведомление. Это не официальная дистрибуция GigaAM; MIT приложения не перелицензирует веса моделей. У моделей GigaAM, VAD и библиотек действуют собственные условия. [Уведомления о сторонних компонентах](docs/THIRD_PARTY_NOTICES.md) · [Сообщить об ошибке](https://github.com/NEZDES/VOXSTEN/issues)

---

## English

[Русский](#русский) · [Quick Start](#quick-start) · [Summarization](#summarization-profiles-context-and-prompts) · [Interface](#interface) · [Capture](#five-capture-modes) · [Models](#local-asr-and-models) · [Privacy](#privacy-and-google-drive-backup) · [Requirements](#system-requirements) · [Documentation](#documentation-and-license)

**VØXSTEN (VOXSTEN) by NZDS/SOFTWARE** is free, open-source offline speech-to-text software for Windows x64. Record calls and interviews, use local transcription for audio and video, edit the timestamped transcript, and turn it into a summary or meeting note. The default GigaAM model provides Russian ASR with punctuation. Once the model is installed, capture, recognition and editing run offline; summaries run locally through Ollama or GGUF, or through the external profile you choose.

**[↓ Windows x64 installer](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.6/voxsten-0.3.6-windows-x64-setup.exe)** · **[0.3.6 SYNTHESIS release](https://github.com/NEZDES/VOXSTEN/releases/tag/v0.3.6)** · [SHA-256](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.6/SHA256SUMS.txt)

| Release file | What it is |
| --- | --- |
| `voxsten-0.3.6-windows-x64-setup.exe` | Windows x64 installer |
| [`voxsten-0.3.6-windows-x64-portable.zip`](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.6/voxsten-0.3.6-windows-x64-portable.zip) | Portable build |
| `SHA256SUMS.txt` | Checksums for the release files |

Windows x64 · RU / EN · Dark / Light · MIT. Builds are unsigned and may trigger a SmartScreen warning.

### From a conversation to a finished transcript

Capture both sides of a call, import an interview or open a lecture video. Review words against the recording, name speakers, produce a brief or meeting note, and export text or subtitles. Capture, recognition, library, editing and summarization share one application.

**New in SYNTHESIS:** summarization becomes a workspace of its own. Save several connection profiles, set the model context and the generation limit independently, choose Auto, Single or Chunked, build your own prompts, and follow generation as it streams. Local GGUF and Ollama remain. [Changelog →](CHANGELOG.md)

### Quick Start

1. Run the installer or extract the **entire** Portable ZIP and open `voxsten.exe` with its neighboring DLLs in place. Builds are unsigned and may trigger a SmartScreen warning.
2. Download the base model from the home screen when prompted. The download is about 227 MB and requires an internet connection.
3. Open an audio or video file, or choose a source and start recording. Use Application + microphone to capture both sides of a call.
4. Open the result in the **Library**, click a timecode to play the segment, edit the transcript and export it.
5. For a summary, open the summary tab, choose a profile and prompt, then run it. Review and edit the generated text.

### Summarization: profiles, context and prompts

Choose an Ollama, local GGUF or OpenAI-compatible profile. Remote profiles receive the transcript and prompt. Review the generated summary for accuracy. [Settings and processing strategies](docs/releases/v0.3.6.md#whats-new).

<a id="field-interface"></a>

### Interface

![Summary in the English interface](docs/showcase/synthesis/screenshots/06-summary-en-light.png)

A Russian demo summary in the English interface of 0.3.6 SYNTHESIS. [Gallery and capture provenance](docs/showcase/README.md).

### Five capture modes

| Mode | What it captures |
| --- | --- |
| Microphone | Voice from the selected input, for interviews or dictation |
| System audio | Audio playing on the computer |
| Application | Audio from the chosen Windows application’s process tree |
| System audio + microphone | Playback and your voice, on separate tracks |
| Application + microphone | The chosen app and your voice, on separate tracks |

Browser capture can include other tabs in the same process tree. Import WAV, MP3, FLAC, M4A, OGG or MP4 with a supported audio track. Decoding depends on the codec in the container. Save audio as **OGG/Opus** (the default) or **MP3** for smaller files, or choose lossless **FLAC** or **WAV**.

### Local ASR and models

- **Russian ASR.** The default GigaAM v3 E2E CTC INT8 model adds punctuation. A full-precision FP32 variant and optional models, including multilingual variants, are available. Interface language and ASR language are independent: choosing English UI does not change the default Russian model.
- **CPU and GPU acceleration.** The local engine uses ONNX Runtime. Runtime settings offer CPU, automatic selection with CPU fallback, and GPU-only execution. Compatible hardware can use DirectML or NVIDIA CUDA. Hybrid execution runs ASR on the GPU and voice activity detection (VAD) on the CPU.
- **Compare on your own material.** Run at least two installed models on the same recording and compare outputs and processing times. The original transcript is preserved. WER/CER require a reference transcript; processing time alone does not measure accuracy. FP32 uses more memory, and you can evaluate accuracy on your own recordings.
- **Runtime telemetry.** Inspect the configured policy and the actual model, provider and device after inference starts, along with CPU utilization and process RAM. GPU utilization and VRAM are device-wide NVIDIA NVML readings. DirectML and other GPUs can leave those fields blank; unavailable data is not zero load. Compatibility and speed gains depend on the model, hardware and driver.

### Privacy and Google Drive Backup

After model setup, capture, local transcription, history, editing and export work offline. Audio and text are stored on your computer. If you choose external ASR, it sends audio to the configured server. Summaries and proofreading can use local Ollama/GGUF or a configured OpenAI-compatible profile that receives the transcript and prompt. This is a separate setting; base transcription does not need an LLM.

| Selected feature | Data leaving the computer |
| --- | --- |
| Local ASR | Audio is not sent to a cloud recognizer |
| External ASR | Audio goes to the configured server |
| Local summarization | Text and prompt stay on the computer; Ollama or local GGUF is required |
| External summarization | Text and prompt go to the selected OpenAI-compatible profile |
| Google Drive Backup | Selected recording snapshots or a library backup are uploaded to Google Drive |

**Google Drive Backup** is optional. Manual and automatic backup are available. Save individual recording snapshots or back up the whole library, including recordings, imported files, note images and a database snapshot. Models, keys and tokens are excluded. A restore is staged and verified before the app switches libraries. Backup is one-way, and older Drive objects require manual cleanup. A live Google account was not part of this release verification. [Backup and restore documentation](docs/GOOGLE_DRIVE_BACKUP.md)

### System requirements

| Component | Requirements |
| --- | --- |
| OS | Windows x64 and Microsoft Edge WebView2 Runtime. Verified environment: Windows 11 x64. |
| Base mode | CPU, approximately 227 MB for the base model, and storage for recordings and extra models. Runs without a GPU, Docker or a subscription. |
| DirectML | Compatible DirectX 12 GPU and driver. |
| NVIDIA CUDA | Compatible NVIDIA GPU and driver, CUDA 13 runtime and cuDNN 9. Runtime installation is available in the app; the full CUDA Toolkit is not required. |
| Local summarization | Ollama or a GGUF model; GGUF also needs its local runtime. A remote profile requires a key and network access. |

Builds are unsigned. Recognition and summary quality depend on the model, language, noise and speech; review the result. Crash recovery can only restore complete samples already written. Public binaries for this release target Windows x64; code for other platforms does not imply equivalent support.

### Documentation and license

[First run and migration (RU)](docs/VOXSTEN.md) · [Models and offline setup](docs/MODEL.md) · [Backup and restore](docs/GOOGLE_DRIVE_BACKUP.md) · [Build from source](docs/BUILD.md) · [Changelog](CHANGELOG.md) · [0.3.6 release notes](docs/releases/v0.3.6.md)

VØXSTEN is maintained by **NZDS/SOFTWARE** and is based on [GigaAM Desktop](https://github.com/kwexz/GigaAM-Desktop) by **kwexz**. The original [MIT license](LICENSE) and copyright notice are preserved. This is not an official GigaAM distribution; the application's MIT license does not relicense model weights. GigaAM models, VAD and libraries retain their respective terms. [Third-party notices](docs/THIRD_PARTY_NOTICES.md) · [Report an issue](https://github.com/NEZDES/VOXSTEN/issues)

---

**[↑ Русский](#русский) · [↑ Downloads](#download) · [0.3.6 SYNTHESIS](https://github.com/NEZDES/VOXSTEN/releases/tag/v0.3.6)**
