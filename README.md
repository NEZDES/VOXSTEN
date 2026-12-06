<a id="top"></a>

# VØXSTEN · 0.3.5 FIELD

**[Русский](#русский) · [English](#english)**

![VØXSTEN FIELD от NZDS/SOFTWARE — бесплатное локальное распознавание речи на Windows. Нативный интерфейс активной записи, русский язык, тёмная тема.](docs/showcase/field/hero.png)

**Звук становится текстом. На вашем компьютере.**

VØXSTEN (VOXSTEN) — бесплатная рабочая станция для записи созвонов, транскрибации аудио и видео и редактирования расшифровок на Windows. Локальный ASR, пять режимов захвата, ускорение на GPU. После загрузки модели основной рабочий цикл доступен офлайн, без подписки и облачного ASR.

<a id="download"></a>

<p>
<a href="https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.5/voxsten-0.3.5-windows-x64-setup.exe"><img src="docs/showcase/field/download-installer.svg" width="310" alt="Скачать установщик / Download Windows x64 installer — 0.3.5 FIELD"></a>
<a href="https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.5/voxsten-0.3.5-windows-x64-portable.zip"><img src="docs/showcase/field/download-portable.svg" width="310" alt="Скачать Portable ZIP / Download portable — Windows x64, 0.3.5 FIELD"></a>
</p>

**[↓ Установщик](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.5/voxsten-0.3.5-windows-x64-setup.exe)** · **[↓ Portable ZIP](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.5/voxsten-0.3.5-windows-x64-portable.zip)** · [Релиз / Release](https://github.com/NEZDES/VOXSTEN/releases/tag/v0.3.5) · [SHA-256](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.5/SHA256SUMS.txt)

**[Быстрый старт](#быстрый-старт)** · **[Quick Start](#quick-start)** · [Документация / Docs](#документация-и-лицензия)

Windows x64 · RU / EN · Dark / Light · MIT

---

## Русский

[Быстрый старт](#быстрый-старт) · [Интерфейс](#интерфейс-field) · [Захват](#пять-режимов-захвата) · [ASR и модели](#локальное-распознавание-и-модели) · [Приватность](#приватность-и-google-drive-backup) · [Требования](#системные-требования)

**VØXSTEN (VOXSTEN) от NZDS/SOFTWARE** — бесплатная рабочая станция с открытым исходным кодом для записи и транскрибации на Windows x64. В одном окне доступны запись созвона, импорт аудио и видео, локальное распознавание речи (ASR), библиотека и редактор. Базовая модель GigaAM распознаёт русскую речь с пунктуацией. После загрузки модели весь этот цикл работает офлайн.

### От разговора до готового материала

Запишите обе стороны рабочего созвона, расшифруйте интервью или откройте видео лекции. Проверьте слова по таймкодам, подпишите говорящих и сохраните текст либо субтитры. Запись, распознавание, библиотека и редактор работают в одном приложении.

| Для вашей задачи | Что даёт VØXSTEN |
| --- | --- |
| Созвоны и интервью | Звук приложения или всей системы вместе с вашим микрофоном; отдельные дорожки для смешанных режимов |
| Аудио и видео | Импорт файлов и локальная транскрибация без загрузки исходника в облачный ASR |
| Текст и субтитры | Плеер, таймкоды, редактирование сегментов и имён говорящих; TXT, Markdown, SRT, WebVTT и JSON |
| Контроль результата | Сравнение моделей на одной записи, фактическое устройство исполнения и телеметрия ресурсов |

**Что нового в FIELD:** встроенная консоль записи, 24-сегментные индикаторы реального уровня сигнала, телеметрия исполнения и более спокойный экран сравнения моделей. Релиз также включает резервное копирование всей библиотеки, заметки с изображениями и улучшения восстановления записей. [Все изменения →](CHANGELOG.md)

### Быстрый старт

1. Запустите установщик или распакуйте **весь** Portable ZIP и откройте `voxsten.exe`. Оставьте DLL рядом с исполняемым файлом. Обе сборки не подписаны и могут вызвать предупреждение SmartScreen.
2. Загрузите базовую модель с главного экрана по запросу приложения. Потребуется подключение к интернету и около 227 МБ трафика.
3. Откройте аудио или видео либо выберите источник и начните запись. Для созвона выберите «Приложение + микрофон», чтобы захватить собеседников и свой голос.
4. Откройте результат в **Истории**. Щёлкните по таймкоду, прослушайте фрагмент, поправьте текст и экспортируйте расшифровку.

### Интерфейс FIELD

[![Запись в VØXSTEN FIELD: таймер и индикаторы уровня, выбор источника и недавние расшифровки. Русский интерфейс, тёмная тема.](docs/showcase/field/screenshots/02-recording-ru-dark.png)](docs/showcase/field/screenshots/02-recording-ru-dark.png)

**Запись и импорт.** Консоль захвата встроена в главный экран. Сегментные индикаторы показывают фактический уровень сигнала.

[![Редактор расшифровки с плеером, таймкодами, библиотекой и вкладками текста и заметок. Русский интерфейс, тёмная тема.](docs/showcase/field/screenshots/04-transcript-ru-dark.png)](docs/showcase/field/screenshots/04-transcript-ru-dark.png)

**Расшифровка и редактор.** Перематывайте по таймкодам, меняйте скорость воспроизведения, правьте сегменты и имена говорящих. В библиотеке есть поиск и папки, к записи можно прикрепить заметки с изображениями. Экспорт текста — TXT, Markdown, SRT, WebVTT и JSON. Опциональная диаризация выделяет говорящих, имена можно назначить вручную. Точность разделения говорящих стоит проверять.

**Русский и английский. Тёмная и светлая темы.**

[![Редактор VØXSTEN в двух вариантах: русский с тёмной темой и английский со светлой. Оба изображения — нативные скриншоты.](docs/showcase/field/interface-pair.png)](docs/showcase/field/interface-pair.png)

Язык интерфейса и язык распознавания независимы: выбор English не меняет русскую базовую модель на английскую.

| Рабочая область | Нативные кадры |
| --- | --- |
| Главный экран | [RU · тёмная](docs/showcase/field/screenshots/01-home-ru-dark.png) · [EN · светлая](docs/showcase/field/screenshots/01-home-en-light.png) |
| Библиотека и редактор | [История · RU](docs/showcase/field/screenshots/03-history-ru-dark.png) · [Редактор · EN, светлая](docs/showcase/field/screenshots/04-transcript-en-light.png) |
| Локальный ASR | [Модели](docs/showcase/field/screenshots/06-models-ru-dark.png) · [Сравнение](docs/showcase/field/screenshots/05-compare-ru-dark.png) |
| Диагностика и оформление | [Среда выполнения и телеметрия](docs/showcase/field/screenshots/07-runtime-ru-dark.png) · [Тема и язык](docs/showcase/field/screenshots/08-settings-ru-dark.png) |

<p>
<a href="docs/showcase/field/screenshots/06-models-ru-dark.png"><img width="48%" src="docs/showcase/field/screenshots/06-models-ru-dark.png" alt="Каталог моделей GigaAM, установленные варианты INT8 и FP32"></a>
<a href="docs/showcase/field/screenshots/07-runtime-ru-dark.png"><img width="48%" src="docs/showcase/field/screenshots/07-runtime-ru-dark.png" alt="Среда выполнения с данными об устройстве NVIDIA и провайдере ONNX Runtime"></a>
</p>

Все 10 кадров сняты с упакованного Windows Portable **0.3.5 FIELD (build 73)**. Расшифровки и сравнение получены реальными локальными запусками на синтезированной русской речи. Это демонстрация интерфейса, не бенчмарк точности. Оригиналы не ретушировались. [Условия съёмки](docs/showcase/field/CAPTURE-NOTES.md). [Происхождение и атрибуция кадров](docs/showcase/field/ATTRIBUTION.md) · [Манифест](docs/showcase/field/manifest.json)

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

После установки модели захват, локальная транскрибация, история, редактирование и экспорт работают без интернета. Аудио и текст хранятся на компьютере. Внешний ASR, если его выбрать, отправляет аудио настроенному серверу. Для саммари и корректуры можно подключить локальный Ollama/GGUF или внешний OpenAI-совместимый сервис, которому передаются текст и запрос. Это отдельная настройка: базовой транскрибации LLM не нужна.

| Выбранная функция | Какие данные уходят с компьютера |
| --- | --- |
| Локальный ASR | Аудио не отправляется облачному распознавателю |
| Внешний ASR | Аудио передаётся настроенному серверу |
| Внешняя обработка текста | Текст и запрос передаются выбранному OpenAI-совместимому сервису |
| Google Drive Backup | Выбранные снимки записей или резервная копия библиотеки загружаются в Google Drive |

**Google Drive Backup** включается отдельно. Доступны ручное и автоматическое копирование. Можно сохранять снимки отдельных записей или копию всей библиотеки, включая звук, импортированные файлы, изображения заметок и снимок базы. Модели, ключи и токены исключены. Приложение проверяет восстановленную библиотеку в отдельном каталоге до переключения. Копирование одностороннее, старые объекты на Drive автоматически не удаляются. В 0.3.5 сквозная проверка с живым аккаунтом Google не проводилась. [Как устроено резервное копирование](docs/GOOGLE_DRIVE_BACKUP.md)

### Системные требования

| Компонент | Требования |
| --- | --- |
| ОС | Windows x64 и Microsoft Edge WebView2 Runtime. Проверенная среда — Windows 11 x64. |
| Базовый режим | CPU, около 227 МБ для стартовой модели и место для записей и дополнительных моделей. GPU, Docker и подписка не требуются. |
| DirectML | Совместимая видеокарта с DirectX 12 и драйвером. |
| NVIDIA CUDA | Совместимая видеокарта NVIDIA и драйвер, CUDA 13 runtime и cuDNN 9. Установка runtime доступна из приложения; полный CUDA Toolkit не нужен. |

Сборки не подписаны. Качество распознавания зависит от языка модели, шума и речи; результат требует проверки. После сбоя восстанавливаются только уже записанные полные сэмплы. Публичные бинарники этого релиза — для Windows x64; наличие кода других платформ не означает их поддержку наравне с Windows.

### Документация и лицензия

[Первый запуск и перенос данных](docs/VOXSTEN.md) · [Модели и офлайн-подготовка](docs/MODEL.md) · [Резервные копии](docs/GOOGLE_DRIVE_BACKUP.md) · [Сборка](docs/BUILD.md) · [История версий](CHANGELOG.md)

VØXSTEN поддерживает **NZDS/SOFTWARE**. Проект основан на [GigaAM Desktop](https://github.com/kwexz/GigaAM-Desktop) автора **kwexz**. Сохранены исходная [лицензия MIT](LICENSE) и авторское уведомление. Это не официальная дистрибуция GigaAM; MIT приложения не перелицензирует веса моделей. У моделей GigaAM, VAD и библиотек действуют собственные условия. [Уведомления о сторонних компонентах](docs/THIRD_PARTY_NOTICES.md) · [Сообщить об ошибке](https://github.com/NEZDES/VOXSTEN/issues)

---

## English

**Your audio. Your words. Your machine.**

[Русский](#русский) · [Quick Start](#quick-start) · [Interface](#field-interface) · [Capture](#five-capture-modes) · [Models](#local-asr-and-models) · [Privacy](#privacy-and-google-drive-backup) · [Requirements](#system-requirements) · [Documentation](#documentation-and-license)

**VØXSTEN (VOXSTEN) by NZDS/SOFTWARE** is free, open-source offline speech-to-text software for Windows x64. Record calls and interviews, use local transcription for audio and video, edit the timestamped transcript and export text or subtitles. The default GigaAM model provides Russian ASR with punctuation. Once the model is installed, the core workflow runs offline.

**[↓ Windows x64 installer](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.5/voxsten-0.3.5-windows-x64-setup.exe)** · **[↓ Portable ZIP](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.5/voxsten-0.3.5-windows-x64-portable.zip)** · [0.3.5 FIELD release](https://github.com/NEZDES/VOXSTEN/releases/tag/v0.3.5) · [SHA-256](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.5/SHA256SUMS.txt)

### From a conversation to a finished transcript

Capture both sides of a call, import an interview or open a lecture video. Review words against the recording, name speakers and export text or subtitles. Capture, recognition, library and editing share one application.

**New in FIELD:** an integrated capture console, real 24-segment level meters, runtime telemetry and a cleaner model comparison screen. The release also includes whole-library backup, image notes and recording recovery improvements. [Changelog →](CHANGELOG.md)

### Quick Start

1. Run the installer or extract the **entire** Portable ZIP and open `voxsten.exe` with its neighboring DLLs in place. Both builds are unsigned and may trigger a SmartScreen warning.
2. Download the base model from the home screen when prompted. The download is about 227 MB and requires an internet connection.
3. Open an audio or video file, or choose a source and start recording. Use Application + microphone to capture both sides of a call.
4. Open the result in the **Library**, click a timecode to play the segment, edit the transcript and export it.

### FIELD interface

[![VØXSTEN FIELD record and import workspace, with source controls and recent transcripts, in English and light theme.](docs/showcase/field/screenshots/01-home-en-light.png)](docs/showcase/field/screenshots/01-home-en-light.png)

**Record and import.** The capture console is built into Home. The segmented meters reflect the actual signal level.

[![English light-theme transcript editor with a player, timestamps, library and transcript tabs.](docs/showcase/field/screenshots/04-transcript-en-light.png)](docs/showcase/field/screenshots/04-transcript-en-light.png)

**Transcript editor.** Seek by timecode, adjust playback speed, edit segments and speaker names, and organize recordings in searchable folders. Attach notes and images to recordings. Export TXT, Markdown, SRT, WebVTT or JSON. Optional diarization labels speakers, and you can set their names manually. Review speaker separation accuracy.

| Workspace | Native captures |
| --- | --- |
| Home and recording | [Home · RU, dark](docs/showcase/field/screenshots/01-home-ru-dark.png) · [Active capture · RU, dark](docs/showcase/field/screenshots/02-recording-ru-dark.png) |
| Library and editing | [History](docs/showcase/field/screenshots/03-history-ru-dark.png) · [Editor · RU, dark](docs/showcase/field/screenshots/04-transcript-ru-dark.png) |
| Local ASR | [Models](docs/showcase/field/screenshots/06-models-ru-dark.png) · [Model comparison](docs/showcase/field/screenshots/05-compare-ru-dark.png) |
| Diagnostics and appearance | [Runtime telemetry](docs/showcase/field/screenshots/07-runtime-ru-dark.png) · [Theme and language](docs/showcase/field/screenshots/08-settings-ru-dark.png) |

All ten native captures come from packaged **0.3.5 FIELD Windows portable (build 73)**. Transcripts and comparisons are actual local runs on synthetic Russian speech, illustrating the interface rather than measuring recognition accuracy. Originals are unretouched. [Capture conditions](docs/showcase/field/CAPTURE-NOTES.md). [Capture provenance and credit](docs/showcase/field/ATTRIBUTION.md) · [Manifest](docs/showcase/field/manifest.json)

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

After model setup, capture, local transcription, history, editing and export work offline. Audio and text are stored on your computer. If you choose external ASR, it sends audio to the configured server. Summaries and proofreading can use local Ollama/GGUF or a configured OpenAI-compatible endpoint that receives the transcript and prompt.

| Selected feature | Data leaving the computer |
| --- | --- |
| Local ASR | Audio is not sent to a cloud recognizer |
| External ASR | Audio goes to the configured server |
| External text processing | The chosen OpenAI-compatible endpoint receives text and the prompt |
| Google Drive Backup | Selected recording snapshots or a library backup are uploaded to Google Drive |

**Google Drive Backup** is optional. Manual and automatic backup are available. Save individual recording snapshots or back up the whole library, including recordings, imported files, note images and a database snapshot. Models, keys and tokens are excluded. A restore is staged and verified before the app switches libraries. Backup is one-way, and older Drive objects require manual cleanup. End-to-end testing on a live Google account was outside the 0.3.5 release verification. [Backup and restore documentation](docs/GOOGLE_DRIVE_BACKUP.md)

### System requirements

| Component | Requirements |
| --- | --- |
| OS | Windows x64 and Microsoft Edge WebView2 Runtime. Verified environment: Windows 11 x64. |
| Base mode | CPU, approximately 227 MB for the base model, and storage for recordings and extra models. Runs without a GPU, Docker or a subscription. |
| DirectML | Compatible DirectX 12 GPU and driver. |
| NVIDIA CUDA | Compatible NVIDIA GPU and driver, CUDA 13 runtime and cuDNN 9. Runtime installation is available in the app; the full CUDA Toolkit is not required. |

Builds are unsigned. Recognition accuracy depends on model language, noise and speech; review the transcript. Crash recovery can only restore complete samples already written. Public binaries for this release target Windows x64; code for other platforms does not imply equivalent support.

### Documentation and license

[First run and migration (RU)](docs/VOXSTEN.md) · [Models and offline setup](docs/MODEL.md) · [Backup and restore](docs/GOOGLE_DRIVE_BACKUP.md) · [Build from source](docs/BUILD.md) · [Changelog](CHANGELOG.md)

VØXSTEN is maintained by **NZDS/SOFTWARE** and is based on [GigaAM Desktop](https://github.com/kwexz/GigaAM-Desktop) by **kwexz**. The original [MIT license](LICENSE) and copyright notice are preserved. This is not an official GigaAM distribution; the application's MIT license does not relicense model weights. GigaAM models, VAD and libraries retain their respective terms. [Third-party notices](docs/THIRD_PARTY_NOTICES.md) · [Report an issue](https://github.com/NEZDES/VOXSTEN/issues)

---

**[↑ Русский](#русский) · [↑ Downloads](#download) · [0.3.5 FIELD](https://github.com/NEZDES/VOXSTEN/releases/tag/v0.3.5)**
