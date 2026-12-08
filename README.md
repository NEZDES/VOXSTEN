<a id="top"></a>

# VØXSTEN · 0.3.6 SYNTHESIS

**[Русский](#русский) · [English](#english)**

**Звук становится текстом. Текст — в результат.**

VØXSTEN (VOXSTEN) — бесплатная рабочая станция для записи созвонов, транскрибации аудио и видео, редактирования расшифровок и саммаризации на Windows. Локальный ASR, пять режимов захвата, ускорение на GPU и несколько профилей для превращения расшифровки в готовый документ. После загрузки модели запись, распознавание и редактирование доступны офлайн, без подписки и облачного ASR.

<a id="download"></a>

**[↓ Установщик для Windows x64](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.6/voxsten-0.3.6-windows-x64-setup.exe)** · **[Релиз 0.3.6](https://github.com/NEZDES/VOXSTEN/releases/tag/v0.3.6)** · **[SHA-256](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.6/SHA256SUMS.txt)**

| Файл релиза | Что это |
| --- | --- |
| `voxsten-0.3.6-windows-x64-setup.exe` | Установщик для Windows x64 |
| `voxsten-0.3.6-windows-x64-portable.zip` | Портативная сборка, если приложена к релизу |
| `SHA256SUMS.txt` | Контрольные суммы файлов |

Windows x64 · RU / EN · Dark / Light · MIT. Сборки не подписаны и могут вызвать предупреждение SmartScreen.

**[Быстрый старт](#быстрый-старт)** · **[Quick Start](#quick-start)** · [Документация / Docs](#документация-и-лицензия)

---

## Русский

[Быстрый старт](#быстрый-старт) · [Саммаризация](#саммаризация-профили-контекст-и-промпты) · [Интерфейс](#интерфейс) · [Захват](#пять-режимов-захвата) · [ASR и модели](#локальное-распознавание-и-модели) · [Приватность](#приватность-и-google-drive-backup) · [Требования](#системные-требования)

**VØXSTEN (VOXSTEN) от NZDS/SOFTWARE** — бесплатная рабочая станция с открытым исходным кодом для записи и транскрибации на Windows x64. В одном окне доступны запись созвона, импорт аудио и видео, локальное распознавание речи (ASR), библиотека, редактор и саммаризация. Базовая модель GigaAM распознаёт русскую речь с пунктуацией. После загрузки модели запись, распознавание и редактирование работают офлайн; саммари — локально через Ollama или GGUF либо через выбранный внешний профиль.

### От разговора до готового материала

Запишите обе стороны рабочего созвона, расшифруйте интервью или откройте видео лекции. Проверьте слова по таймкодам, подпишите говорящих, соберите выжимку или протокол и сохраните текст либо субтитры. Запись, распознавание, библиотека, редактор и саммаризация работают в одном приложении.

| Для вашей задачи | Что даёт VØXSTEN |
| --- | --- |
| Созвоны и интервью | Звук приложения или всей системы вместе с вашим микрофоном; отдельные дорожки для смешанных режимов |
| Аудио и видео | Импорт файлов и локальная транскрибация без загрузки исходника в облачный ASR |
| Текст и субтитры | Плеер, таймкоды, редактирование сегментов и имён говорящих; TXT, Markdown, SRT, WebVTT и JSON |
| Выжимка и протокол | Несколько профилей саммаризации, раздельные контекст и лимит генерации, библиотека промптов, потоковый предпросмотр и журнал операции |
| Контроль результата | Сравнение моделей на одной записи, фактическое устройство исполнения и телеметрия ресурсов |

**Что нового в SYNTHESIS:** саммаризация становится отдельной рабочей областью. Сохраняйте несколько профилей подключения, задавайте контекст модели и лимит генерации раздельно, выбирайте стратегию «Авто», «Одним запросом» или «По фрагментам», собирайте собственные промпты и следите за генерацией в потоке. Локальный GGUF и Ollama сохранены. [Все изменения →](CHANGELOG.md)

### Быстрый старт

1. Запустите установщик или распакуйте **весь** Portable ZIP и откройте `voxsten.exe`. Оставьте DLL рядом с исполняемым файлом. Сборки не подписаны и могут вызвать предупреждение SmartScreen.
2. Загрузите базовую модель с главного экрана по запросу приложения. Потребуется подключение к интернету и около 227 МБ трафика.
3. Откройте аудио или видео либо выберите источник и начните запись. Для созвона выберите «Приложение + микрофон», чтобы захватить собеседников и свой голос.
4. Откройте результат в **Истории**. Щёлкните по таймкоду, прослушайте фрагмент, поправьте текст и экспортируйте расшифровку.
5. Для выжимки откройте вкладку саммари, выберите профиль и промпт, затем запустите обработку. Готовый текст можно проверить и отредактировать.

### Саммаризация: профили, контекст и промпты

| Русский · тёмная | English · light |
| --- | --- |
| [![Настройки саммаризации: профили подключения, модель, контекст и стратегия фрагментов. Русский интерфейс, тёмная тема.](docs/showcase/synthesis/ru-dark.png)](docs/showcase/synthesis/ru-dark.png) | [![Summarization settings: provider profiles, model, context window and chunk strategy. English interface, light theme.](docs/showcase/synthesis/en-light.png)](docs/showcase/synthesis/en-light.png) |

**Профили.** Сохраняйте несколько именованных подключений и переключайтесь между ними без повторной настройки. Профиль может использовать OpenAI-совместимый API, Ollama или локальный GGUF. Готовые пресеты — OpenRouter, NVIDIA NIM, Ollama, LM Studio и свой адрес — заполняют стартовые значения, но каждое поле можно изменить. У каждого профиля свой адрес, модель, температура, лимит генерации, окно контекста, таймаут, уровень рассуждения (если провайдер его поддерживает) и стратегия фрагментов. Активный профиль применяется к новым запускам; профиль можно дублировать, не копируя ключ. Ключи хранятся в системном хранилище учётных данных Windows, а не в файле настроек.

**Контекст и генерация раздельно.** «Контекст, токенов» описывает окно модели, а «Лимит генерации» — максимальный ответ; по умолчанию это 8192 токена. Значения не подменяют друг друга: если запрос не помещается, приложение сообщает об этом, а не молча урезает выбранный лимит.

**Стратегия фрагментов.** «Авто» отправляет расшифровку одним запросом, когда она помещается в бюджет, и переходит к фрагментам, когда нет. «Одним запросом» всегда отправляет текст целиком. «По фрагментам» делит его по абзацам и предложениям, обрабатывает части и иерархически сводит результат в единый документ. Для корректуры фрагменты собираются обратно по порядку, без сокращения.

**Библиотека промптов.** Шесть встроенных промптов доступны только для чтения: краткая выжимка, подробный разбор, протокол встречи, техническая дискуссия, только задачи и корректура. Свои промпты можно создавать, дублировать, переименовывать и удалять; название задаётся отдельно на русском и английском. Выбранный промпт применяется к следующему запуску.

**Поток и журнал.** Ответ появляется по мере генерации, а запуск можно отменить. Журнал показывает этапы обработки и реальные метрики токенов и времени. Рассуждение модели отображается только тогда, когда провайдер его вернул, и только для текущей операции: оно не сохраняется и не попадает в копируемую диагностику, но может содержать фрагменты исходного текста. Ключи в журнал не попадают. Неудачный или отменённый запуск не перезаписывает ранее сохранённое саммари.

**Границы.** Саммари — черновик: проверяйте факты, имена, числа и сроки. Внешний профиль получает текст расшифровки и промпт; локальные Ollama и GGUF оставляют текст на компьютере, но требуют установленного runtime и модели. Пресеты подключений — удобная отправная точка, а не сертификация стороннего сервиса: доступность, каталог моделей и условия зависят от вашего аккаунта и выбранного провайдера.

### Интерфейс

Основные экраны записи, библиотеки и редактора не менялись в SYNTHESIS. Ниже — нативные кадры **0.3.5 FIELD**; они показывают рабочую станцию, на которую опирается саммаризация.

[![Запись в VØXSTEN: таймер и индикаторы уровня, выбор источника и недавние расшифровки. Русский интерфейс, тёмная тема.](docs/showcase/field/screenshots/02-recording-ru-dark.png)](docs/showcase/field/screenshots/02-recording-ru-dark.png)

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

Все 10 кадров FIELD сняты с упакованного Windows Portable **0.3.5 FIELD (build 73)**. Расшифровки и сравнение получены реальными локальными запусками на синтезированной русской речи. Это демонстрация интерфейса, не бенчмарк точности. Оригиналы не ретушировались. [Условия съёмки](docs/showcase/field/CAPTURE-NOTES.md). [Происхождение и атрибуция кадров](docs/showcase/field/ATTRIBUTION.md) · [Манифест](docs/showcase/field/manifest.json)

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

**Your audio. Your words. Your machine.**

[Русский](#русский) · [Quick Start](#quick-start) · [Summarization](#summarization-profiles-context-and-prompts) · [Interface](#interface) · [Capture](#five-capture-modes) · [Models](#local-asr-and-models) · [Privacy](#privacy-and-google-drive-backup) · [Requirements](#system-requirements) · [Documentation](#documentation-and-license)

**VØXSTEN (VOXSTEN) by NZDS/SOFTWARE** is free, open-source offline speech-to-text software for Windows x64. Record calls and interviews, use local transcription for audio and video, edit the timestamped transcript, and turn it into a summary or meeting note. The default GigaAM model provides Russian ASR with punctuation. Once the model is installed, capture, recognition and editing run offline; summaries run locally through Ollama or GGUF, or through the external profile you choose.

**[↓ Windows x64 installer](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.6/voxsten-0.3.6-windows-x64-setup.exe)** · **[0.3.6 SYNTHESIS release](https://github.com/NEZDES/VOXSTEN/releases/tag/v0.3.6)** · [SHA-256](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.6/SHA256SUMS.txt)

| Release file | What it is |
| --- | --- |
| `voxsten-0.3.6-windows-x64-setup.exe` | Windows x64 installer |
| `voxsten-0.3.6-windows-x64-portable.zip` | Portable build, when attached to the release |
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

| Russian · dark | English · light |
| --- | --- |
| [![Summarization settings: connection profiles, model, context window and chunk strategy. Russian interface, dark theme.](docs/showcase/synthesis/ru-dark.png)](docs/showcase/synthesis/ru-dark.png) | [![Summarization settings: provider profiles, model, context window and chunk strategy. English interface, light theme.](docs/showcase/synthesis/en-light.png)](docs/showcase/synthesis/en-light.png) |

**Profiles.** Keep several named connections and switch without re-entering settings. A profile can use an OpenAI-compatible API, Ollama or local GGUF. Built-in presets for OpenRouter, NVIDIA NIM, Ollama, LM Studio and a custom endpoint fill in starting values; every field remains editable. Each profile has its own endpoint, model, temperature, generation limit, context window, timeout, reasoning level (where the provider supports it) and chunk strategy. The active profile is used for new runs; duplicating a profile does not copy its key. Keys live in the Windows credential store, never in the settings file.

**Context and generation are separate.** “Context, tokens” describes the model window; “Generation limit” caps the answer and defaults to 8192 tokens. One does not silently change the other: when a request cannot fit, the app reports it instead of lowering your chosen limit.

**Chunk strategy.** Auto sends the transcript in one request when it fits the budget and switches to chunks when it does not. Single always sends it whole. Chunked splits by paragraphs and sentences, processes the parts and reduces them hierarchically into one coherent document. Proofreading concatenates corrected fragments in order instead of shortening them.

**Prompt library.** Six built-in prompts are read-only: brief, detailed, meeting notes, technical discussion, actions only and proofread. Create, duplicate, rename and delete your own prompts, with separate Russian and English names. The selected prompt applies to the next run.

**Streaming and log.** The answer appears as it is generated, and a run can be cancelled. The log shows processing stages and real token and time metrics. Model reasoning appears only when the provider returns it and only for the current operation: it is not persisted or included in copied diagnostics, but it may quote source text. Keys never enter the log. A failed or cancelled run does not overwrite the previously saved summary.

**Limits.** A summary is a draft: check facts, names, numbers and dates. A remote profile receives the transcript and prompt; local Ollama and GGUF keep the text on the computer but require an installed runtime and model. Connection presets are convenient starting points, not third-party certification: availability, model catalog and terms depend on your account and provider.

### Interface

The main recording, library and editor screens are unchanged in SYNTHESIS. The native captures below document **0.3.5 FIELD**, the workstation that summarization builds on.

[![VØXSTEN record and import workspace, with source controls and recent transcripts, in English and light theme.](docs/showcase/field/screenshots/01-home-en-light.png)](docs/showcase/field/screenshots/01-home-en-light.png)

**Record and import.** The capture console is built into Home. The segmented meters reflect the actual signal level.

[![English light-theme transcript editor with a player, timestamps, library and transcript tabs.](docs/showcase/field/screenshots/04-transcript-en-light.png)](docs/showcase/field/screenshots/04-transcript-en-light.png)

**Transcript editor.** Seek by timecode, adjust playback speed, edit segments and speaker names, and organize recordings in searchable folders. Attach notes and images to recordings. Export TXT, Markdown, SRT, WebVTT or JSON. Optional diarization labels speakers, and you can set their names manually. Review speaker separation accuracy.

| Workspace | Native captures |
| --- | --- |
| Home and recording | [Home · RU, dark](docs/showcase/field/screenshots/01-home-ru-dark.png) · [Active capture · RU, dark](docs/showcase/field/screenshots/02-recording-ru-dark.png) |
| Library and editing | [History](docs/showcase/field/screenshots/03-history-ru-dark.png) · [Editor · RU, dark](docs/showcase/field/screenshots/04-transcript-ru-dark.png) |
| Local ASR | [Models](docs/showcase/field/screenshots/06-models-ru-dark.png) · [Model comparison](docs/showcase/field/screenshots/05-compare-ru-dark.png) |
| Diagnostics and appearance | [Runtime telemetry](docs/showcase/field/screenshots/07-runtime-ru-dark.png) · [Theme and language](docs/showcase/field/screenshots/08-settings-ru-dark.png) |

All ten FIELD captures come from packaged **0.3.5 FIELD Windows portable (build 73)**. Transcripts and comparisons are actual local runs on synthetic Russian speech, illustrating the interface rather than measuring recognition accuracy. Originals are unretouched. [Capture conditions](docs/showcase/field/CAPTURE-NOTES.md). [Capture provenance and credit](docs/showcase/field/ATTRIBUTION.md) · [Manifest](docs/showcase/field/manifest.json)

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
