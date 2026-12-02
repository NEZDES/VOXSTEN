# VØXSTEN · REFORGED

[Русский](#русский) · [English](#english) · [Скачать / Download](#download)

![VØXSTEN by NZDS/SOFTWARE. Sound into substance. Графитовый знак Ø с бордовой звуковой волной.](docs/showcase/hero.jpg)

**VØXSTEN (VOXSTEN)** — бесплатное приложение с открытым исходным кодом для локального распознавания речи и транскрибации аудио и видео на Windows. Запишите разговор или откройте файл, отредактируйте расшифровку по таймкодам и сохраните текст либо субтитры.

**VØXSTEN (VOXSTEN)** is free, open-source speech-to-text software for Windows. Record audio or open a media file, edit the timestamped transcript, and export text or subtitles. The default model is designed for Russian speech.

<a name="download"></a>

## Скачать / Download

**[Установщик Windows x64 / Windows x64 installer](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.2/voxsten-0.3.2-windows-x64-setup.exe)** · [Portable ZIP](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.2/voxsten-0.3.2-windows-x64-portable.zip) · [SHA-256](https://github.com/NEZDES/VOXSTEN/releases/download/v0.3.2/SHA256SUMS.txt) · [Релиз / Release v0.3.2](https://github.com/NEZDES/VOXSTEN/releases/tag/v0.3.2)

Запустите установщик или полностью распакуйте ZIP и откройте `voxsten.exe`, оставив DLL рядом. Установщик не подписан.

Run the installer, or extract the entire ZIP and launch `voxsten.exe` with its neighboring DLLs intact. The installer is unsigned.

---

## Русский

[Быстрый старт](#быстрый-старт) · [Интерфейс](#интерфейс) · [FAQ](#частые-вопросы) · [Требования, модели и сборка](#technical)

### Рабочая станция для расшифровок

VØXSTEN от **NZDS/SOFTWARE** объединяет запись, распознавание, библиотеку и редактор в одном настольном приложении. Базовое распознавание русской речи работает офлайн после однократной загрузки модели. Для него достаточно CPU. На совместимом оборудовании доступны DirectML и NVIDIA CUDA.

В **REFORGED** новая оболочка Editorial Workstation, редакционный вид расшифровки и собственный плеер с перемоткой и скоростью. Настройки открываются в отдельном центре управления. Модели и среда выполнения имеют собственные экраны. Интерфейс поддерживает русский и английский языки, тёмную и светлую темы и перестраивает навигацию в узком окне.

### Быстрый старт

1. Скачайте и запустите [сборку Windows x64](#download).
2. На экране **Новая расшифровка** загрузите базовую модель, если приложение предложит это сделать. Загрузка занимает около 227 МБ.
3. Откройте аудио или видео либо выберите источник записи: микрофон, системный звук или приложение Windows.
4. Откройте результат в **Истории**. Прослушайте нужный отрывок по таймкоду, исправьте текст и экспортируйте его.

### Интерфейс

[![Новая расшифровка в VØXSTEN REFORGED: микрофон, системный звук, приложение и импорт записи.](docs/showcase/reforged/ru/01-home.png)](docs/showcase/reforged/ru/01-home.png)

*Запишите выбранный источник или откройте готовую запись.*

[![Редактор VØXSTEN с плеером, таймкодами и расшифровкой русской речи.](docs/showcase/reforged/transcript-ru.jpg)](docs/showcase/reforged/ru/03-transcript.png)

*Вернитесь к нужному фрагменту аудио и отредактируйте текст в контексте.*

[Семь нативных скриншотов на русском](docs/showcase/reforged/README.md#русский) · [Источник демонстрационной речи](docs/showcase/reforged/ATTRIBUTION.md)

### Возможности и сценарии

- **Совещания и звонки.** Запишите микрофон, системный звук или дерево процессов выбранного приложения. Перейдите к нужному фрагменту по таймкоду и подготовьте саммари с настроенным обработчиком.
- **Интервью, лекции и подкасты.** Импортируйте аудио или видео, слушайте запись с нужной скоростью, редактируйте реплики и экспортируйте результат в TXT, Markdown, SRT, WebVTT или JSON. Опциональная диаризация добавляет метки говорящих, которые можно исправить вручную.
- **Голосовые сообщения и архив.** Перетащите файл в окно, скопируйте готовый текст, организуйте записи в папки и найдите их позже поиском в истории.
- **Подбор модели.** Запустите две или больше установленных моделей на одной записи. Сравнение сохраняется отдельно от оригинальной расшифровки. При наличии эталона можно посчитать WER и CER.

VØXSTEN подходит тем, кто регулярно переводит русскоязычное аудио в текст и хочет вручную проверять результат: журналистам, исследователям, авторам и командам, которые расшифровывают совещания. Это локальная альтернатива облачным сервисам транскрибации для индивидуальной работы с записями. В отличие от CLI, здесь есть захват звука и редактор с плеером. Среди универсальных транскрибаторов VØXSTEN выделяется настройками по умолчанию для русской речи и захватом отдельных приложений Windows.

### Частые вопросы

**Что работает без интернета?** После установки модели локальный захват, распознавание, воспроизведение, редактирование и экспорт работают офлайн. Внешний ASR отправляет аудио на выбранный сервер, удалённое саммари или корректура передают текст и запрос настроенному сервису. Резервное копирование в Google Drive включается отдельно.

**Английский интерфейс означает распознавание английской речи?** Язык меню и модель распознавания выбираются отдельно. Основная модель рассчитана на русский. Для смешанной речи есть дополнительные многоязычные варианты, качество стоит проверять на своих записях.

**Обязательна ли видеокарта NVIDIA?** Нет. Доступен CPU, а совместимые видеокарты могут использовать DirectML. В v0.3.2 реальное распознавание повторно проверено через DirectML на RTX 2060. Для CUDA в этом релизе новой проверки инференса нет.

**Можно записать конкретную вкладку браузера?** Захват приложения работает на уровне дерева процессов. В запись могут попасть другие вкладки этого браузера.

**Что установить для саммари или диаризации?** Для диаризации доступна отдельная модель. Для саммари и корректуры настройте локальный Ollama/GGUF или внешний OpenAI-совместимый сервис. Эти результаты хранятся отдельно от исходного текста.

---

## English

[Quick start](#quick-start) · [Interface](#interface) · [FAQ](#faq) · [Requirements, models and build](#technical)

### A desktop workstation for transcripts

VØXSTEN by **NZDS/SOFTWARE** brings recording, local ASR, a searchable library, and transcript editing into one Windows desktop app. The default Russian speech recognition workflow runs offline after a one-time model download. CPU transcription works out of the box once the model is installed. Compatible hardware can use DirectML or NVIDIA CUDA for GPU-accelerated transcription.

**REFORGED** introduces the Editorial Workstation navigation, a document-style transcript and a dedicated player with seeking and playback speed. Settings has its own control center, with separate Models and Runtime workspaces. The interface supports Russian and English, dark and light themes, and compact navigation in narrow windows.

### Quick start

1. Download and launch a [Windows x64 build](#download).
2. In **New transcript**, download the standard model when prompted. The download is approximately 227 MB.
3. Import an audio or video file, or choose microphone, system audio, or a Windows application and start recording.
4. Open the result in **Library**. Play the segment you need from its timecode, edit the text, and export it.

### Interface

[![VØXSTEN REFORGED New transcript workspace showing microphone, system audio, application capture and file import.](docs/showcase/reforged/en/01-home.png)](docs/showcase/reforged/en/01-home.png)

*Record from a selected source or open a media file.*

[![VØXSTEN transcript editor with the built-in player, timecodes and Russian speech in an English interface.](docs/showcase/reforged/transcript-en.jpg)](docs/showcase/reforged/en/03-transcript.png)

*Go back to the original audio and edit the transcript in context.*

[Seven native screenshots in English](docs/showcase/reforged/README.md#english) · [Demo audio credit](docs/showcase/reforged/ATTRIBUTION.md)

### Features and use cases

- **Meetings and calls.** Capture your microphone, the system mix, or the selected application's process tree. Jump to the original audio by timestamp and prepare a summary using a configured provider.
- **Interviews, lectures and podcasts.** Import audio or video, adjust playback speed, edit segments, and export TXT, Markdown, SRT, WebVTT, or JSON. Optional speaker diarization adds labels you can correct manually.
- **Voice messages and archives.** Drop in a recording, copy the transcript, organize recordings in folders, and find them later through library search.
- **Model evaluation.** Run at least two installed models on the same recording and keep the comparison separate from the original transcript. Supply a reference to calculate WER and CER.

VØXSTEN fits journalists, researchers, creators and teams that regularly transcribe Russian speech and review the result. For individual work on recordings, offline transcription offers an alternative to cloud transcription services. The built-in capture, player and editor make it a desktop workflow alongside CLI tools for scripting. Compared with general-purpose multilingual transcribers, VØXSTEN focuses on Russian-first defaults and per-application Windows audio capture.

### FAQ

**What works offline?** After model setup, local recording, transcription, playback, editing and export work offline. External ASR sends audio to the selected server. Remote summarization or proofreading sends the transcript and prompt to the configured endpoint. Google Drive backup is a separate opt-in.

**Does the English interface imply English speech recognition?** The interface language and recognition model are independent. The default model is designed for Russian. Optional multilingual models are available for mixed-language recordings. Evaluate their output on your own material.

**Do I need an NVIDIA GPU?** No. CPU is available, and compatible GPUs can use DirectML. Real transcription on the RTX 2060 was verified again with DirectML for v0.3.2. CUDA inference was not re-verified for this release.

**Can I record just one browser tab?** Application capture works at the process-tree level. It can pick up audio from other tabs in the same browser.

**What do summaries and diarization require?** Diarization has a separate speaker model. To summarize or proofread text, configure local Ollama/GGUF or an external OpenAI-compatible provider. These results are stored separately from the original transcript.

---

<a name="technical"></a>

## Требования, модели и сборка / Requirements, models and build

### Системные требования / System requirements

| Компонент / Component | Требования / Requirements |
| --- | --- |
| Windows | Windows x64. Проверено на Windows 11 / Verified on Windows 11. |
| Desktop runtime | Microsoft Edge WebView2 Runtime. |
| Базовый режим / Basic mode | CPU, место для записей и моделей; загрузка базовой модели ≈227 МБ / CPU, space for recordings and models; base model download ≈227 MB. |
| DirectML | Совместимый GPU с DirectX 12 и драйвером / Compatible DirectX 12 GPU and driver. |
| CUDA | Совместимый NVIDIA GPU и драйвер, CUDA 13 runtime и cuDNN 9 / Compatible NVIDIA GPU and driver, CUDA 13 runtime and cuDNN 9. |

### Модели / Models

| Модель / Model | Назначение / Purpose |
| --- | --- |
| GigaAM v3 E2E CTC INT8 | По умолчанию: русская речь с пунктуацией / Default: Russian speech with punctuation. |
| GigaAM v3 E2E CTC FP32 | Полноточный вариант для сравнения, требует больше памяти / Full-precision variant for comparison, with higher memory use. |
| GigaAM v3 CTC INT8 / FP32 | Русская речь без встроенной пунктуации / Russian speech without built-in punctuation. |
| GigaAM Multilingual CTC INT8 | Дополнительные модели для смешанной речи / Optional models for mixed-language material. |
| GigaAM v3 RNNT / E2E RNNT FP32 | Дополнительные русские модели; требуется ONNX ASR sidecar / Optional Russian models requiring the ONNX ASR sidecar. |

В **Среде выполнения** можно выбрать CPU, автоматический режим с возвратом на CPU или режим «Только GPU», а также проверить состояние DirectML и CUDA.  
In **Runtime**, choose CPU, automatic GPU selection with CPU fallback, or GPU-only mode, and check DirectML and CUDA readiness.

[Модели и офлайн-подготовка / Model files and offline setup](docs/MODEL.md) · [Нативная проверка v0.3.2 / Native verification](docs/qa/0.3.2-reforged.md)

### Сборка / Build

Понадобятся Git, Node.js/npm, Rust из `rust-toolchain.toml`, Visual Studio C++ Build Tools, WebView2 и Python для упаковки.  
Install Git, Node.js/npm, the Rust toolchain pinned in `rust-toolchain.toml`, Visual Studio C++ Build Tools, WebView2, and Python for packaging.

```powershell
git clone --branch v0.3.2 https://github.com/NEZDES/VOXSTEN.git
cd VOXSTEN
npm ci
npm run tauri build
python scripts/package-voxsten-windows.py
```

[Сборка Windows и экспериментальные клиенты / Windows build and development previews](docs/BUILD.md) · [Первый запуск и перенос данных / First run and data migration](docs/VOXSTEN.md)

### Лицензия / License

VØXSTEN поддерживает **NZDS/SOFTWARE**. Проект — независимый форк [GigaAM Desktop](https://github.com/kwexz/GigaAM-Desktop), созданного **kwexz**. Сохранены [лицензия MIT](LICENSE) и авторское уведомление. У моделей и библиотек свои условия.

VØXSTEN is maintained by **NZDS/SOFTWARE**. It is an independent fork of [GigaAM Desktop](https://github.com/kwexz/GigaAM-Desktop), originally developed by **kwexz**. The original [MIT license](LICENSE) and copyright notice are preserved. Models and runtimes have their own terms.

[Уведомления / Third-party notices](docs/THIRD_PARTY_NOTICES.md) · [История версий / Changelog](CHANGELOG.md) · [Сообщить об ошибке / Issues](https://github.com/NEZDES/VOXSTEN/issues) · [Безопасность / Security](SECURITY.md)
