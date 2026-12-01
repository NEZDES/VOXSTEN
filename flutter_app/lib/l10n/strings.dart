import 'package:flutter/widgets.dart';

/// Bilingual (`ru` / `en`) string catalog for VØXSTEN desktop workstation.
///
/// Covers every workspace section: Navigation, Home, Capture Console,
/// App Picker, History/Folders, Transcript, Diarization, Summary/Proofread,
/// Compare, Settings (Basic & Advanced), Google Drive, Legacy Import,
/// Errors, and Accessibility labels.
@immutable
class VoxStrings {
  const VoxStrings(String localeCode)
    : locale = localeCode == 'en' ? 'en' : 'ru';

  const VoxStrings.ru() : locale = 'ru';
  const VoxStrings.en() : locale = 'en';

  factory VoxStrings.fromLocale(String? code) {
    final normalized = (code ?? 'ru').trim().toLowerCase();
    return normalized.startsWith('en')
        ? const VoxStrings.en()
        : const VoxStrings.ru();
  }

  final String locale;

  bool get isRu => locale == 'ru';
  bool get isEn => locale == 'en';

  String tr(String ru, String en) => isRu ? ru : en;

  static VoxStrings of(BuildContext context) {
    final scope = context.dependOnInheritedWidgetOfExactType<VoxStringsScope>();
    if (scope != null) {
      return scope.strings;
    }
    final platformLocale = Localizations.maybeLocaleOf(context);
    if (platformLocale != null &&
        platformLocale.languageCode.toLowerCase() == 'en') {
      return const VoxStrings.en();
    }
    return const VoxStrings.ru();
  }

  // ---------------------------------------------------------------------------
  // Brand & Shell Navigation
  // ---------------------------------------------------------------------------
  String get brandName => 'VØXSTEN';
  String get brandVendor => 'NZDS/SOFTWARE';
  String get brandTagline => 'Sound into substance.';
  String get brandTaglineLocalized =>
      tr('Звук обретает форму.', 'Sound into substance.');

  String get navHome => tr('Главная', 'Workspace');
  String get navCapture => tr('Захват', 'Capture');
  String get navHistory => tr('Записи и папки', 'History & Folders');
  String get navTranscript => tr('Расшифровка', 'Transcript');
  String get navSummary => tr('Сводка и редактура', 'Summary & Proofread');
  String get navCompare => tr('Сравнение моделей', 'Model Compare');
  String get navDrive => tr('Google Диск', 'Google Drive');
  String get navSettings => tr('Настройки', 'Settings');
  String get navQueue => tr('Очередь', 'Queue');
  String get navCollapseSidebar =>
      tr('Свернуть боковую панель', 'Collapse sidebar');
  String get navExpandSidebar =>
      tr('Развернуть боковую панель', 'Expand sidebar');

  // ---------------------------------------------------------------------------
  // Home & Quick Launch
  // ---------------------------------------------------------------------------
  String get homeTitle => tr('Рабочая станция VØXSTEN', 'VØXSTEN Workstation');
  String get homeSubtitle => tr(
    'Локальное распознавание речи, запись источников и редактура расшифровок',
    'Local speech recognition, multi-source capture, and editorial workspace',
  );
  String get homeQuickCaptureTitle => tr('Быстрый старт', 'Quick Capture');
  String get homeOpenFilesButton =>
      tr('Открыть аудиофайлы…', 'Open Audio Files…');
  String get homeDropFilesHint => tr(
    'Выберите аудио- или видеофайлы для постановки в локальную очередь распознавания',
    'Select audio or video files to enqueue for local transcription',
  );
  String get homeRecentSection =>
      tr('Недавние расшифровки', 'Recent Transcriptions');
  String get homeQueueSection => tr('Активная очередь', 'Active Queue');
  String get homeNoActiveJobs =>
      tr('Нет активных задач в очереди', 'No active tasks in queue');

  // ---------------------------------------------------------------------------
  // Capture Console
  // ---------------------------------------------------------------------------
  String get captureTitle => tr('Пульт записи', 'Capture Console');
  String get captureSubtitle => tr(
    'Тактильный контроль уровня сигнала, маршрутизации и живой расшифровки',
    'Tactile signal metering, source routing, and live transcription',
  );
  String get sourceLabel => tr('Источник сигнала', 'Signal Source');
  String get sourceMicrophone => tr('Микрофон', 'Microphone');
  String get sourceSystem => tr('Системный звук', 'System Audio');
  String get sourceSystemAndMic =>
      tr('Система + Микрофон', 'System + Microphone');
  String get sourceApplication => tr('Окно приложения', 'Application Audio');
  String get sourceAppAndMic =>
      tr('Приложение + Микрофон', 'Application + Microphone');
  String get sourceFile => tr('Аудиофайл', 'Audio File');

  String get recordStart => tr('Начать запись', 'Start Recording');
  String get recordPause => tr('Пауза', 'Pause');
  String get recordResume => tr('Продолжить', 'Resume');
  String get recordStop => tr('Остановить', 'Stop Recording');
  String get recordFinalizing =>
      tr('Финализация записи…', 'Finalizing recording…');
  String get recordStatusLive => tr('ИДЁТ ЗАПИСЬ', 'RECORDING');
  String get recordStatusPaused => tr('ПАУЗА', 'PAUSED');
  String get recordStatusIdle => tr('ГОТОВ', 'READY');

  String get micDeviceLabel => tr('Устройство микрофона', 'Microphone Device');
  String get micDeviceDefault =>
      tr('Системный микрофон по умолчанию', 'System default microphone');
  String get micGainLabel => tr('Усиление микрофона', 'Microphone Gain');
  String get micLevelLabel => tr('Уровень микрофона', 'Mic Level');
  String get systemLevelLabel => tr('Уровень системы', 'System Level');
  String get archiveFormatLabel => tr('Формат архива', 'Archive Format');
  String get liveSessionNameLabel => tr('Название сессии', 'Session Title');
  String get liveSessionNamePlaceholder =>
      tr('Например: Созвон по архитектуре…', 'e.g. Architecture sync…');
  String get globalShortcutLabel =>
      tr('Глобальная клавиша записи', 'Global Record Shortcut');
  String get modelReadyBadge => tr('Модель готова', 'Model Ready');
  String get modelNotReadyBadge =>
      tr('Модель не загружена', 'Model Not Installed');

  // ---------------------------------------------------------------------------
  // App Picker (Application Loopback Capture)
  // ---------------------------------------------------------------------------
  String get appPickerTitle =>
      tr('Выбор приложения для захвата звука', 'Select Application to Capture');
  String get appPickerSubtitle => tr(
    'Захват изолированного аудиопотока процесса Windows (WASAPI Process Loopback)',
    'Capture isolated Windows process audio stream (WASAPI Process Loopback)',
  );
  String get appPickerRefresh => tr('Обновить список', 'Refresh List');
  String get appPickerSearchPlaceholder =>
      tr('Фильтр по имени окна или процессу…', 'Filter by window or exe…');
  String get appPickerAudioActiveBadge => tr('Звук активен', 'Audio Active');
  String get appPickerBrowserBadge => tr('Браузер', 'Browser');
  String get appPickerSystemBadge => tr('Системный', 'System');
  String get appPickerEmptyTitle =>
      tr('Активные окна не найдены', 'No Capturable Applications Found');
  String get appPickerEmptySubtitle => tr(
    'Запустите нужное приложение с воспроизведением звука и нажмите «Обновить список».',
    'Launch the target audio-playing application and click Refresh List.',
  );
  String get appPickerSelectAction =>
      tr('Выбрать приложение', 'Select Application');
  String get appPickerUnsupportedWarning => tr(
    'Захват отдельного приложения требует Windows 10 2004+ / Windows 11.',
    'Per-application audio capture requires Windows 10 build 2004+ or Windows 11.',
  );

  // ---------------------------------------------------------------------------
  // History, Queue & Folders
  // ---------------------------------------------------------------------------
  String get historyTitle => tr('Архив записей', 'Recording Archive');
  String get historySearchPlaceholder =>
      tr('Поиск по тексту и названиям…', 'Search transcripts and titles…');
  String get foldersTitle => tr('Папки', 'Folders');
  String get folderAllRecordings => tr('Все записи', 'All Recordings');
  String get folderUnfiled => tr('Без папки', 'Unfiled');
  String get folderNewAction => tr('Новая папка', 'New Folder');
  String get folderRenameAction => tr('Переименовать папку', 'Rename Folder');
  String get folderDeleteAction => tr('Удалить папку', 'Delete Folder');
  String get folderMoveToLabel => tr('Переместить в папку', 'Move to Folder');
  String get folderNamePlaceholder => tr('Название папки…', 'Folder name…');

  String get statusQueued => tr('В очереди', 'Queued');
  String get statusPreparing => tr('Подготовка', 'Preparing');
  String get statusTranscribing => tr('Распознавание', 'Transcribing');
  String get statusCompleted => tr('Готово', 'Completed');
  String get statusCancelled => tr('Отменено', 'Cancelled');
  String get statusFailed => tr('Ошибка', 'Failed');
  String get statusInterrupted => tr('Прервано', 'Interrupted');
  String get statusUnknown => tr('Неизвестно', 'Unknown');

  /// Consumer-facing label for a raw job status coming from the native service.
  ///
  /// Accepts the canonical wire values emitted by the Rust domain
  /// (`queued`, `preparing`, `transcribing`, `completed`, `cancelled`,
  /// `failed`, `interrupted`) plus common equivalent spellings. Anything
  /// unrecognised — empty or purely technical codes — falls back to
  /// [statusUnknown] so raw diagnostic tokens never reach the main interface.
  String statusText(String raw) {
    return switch (raw.trim().toLowerCase()) {
      'queued' || 'pending' || 'waiting' || 'scheduled' => statusQueued,
      'preparing' ||
      'starting' ||
      'loading' ||
      'initializing' ||
      'downloading' => statusPreparing,
      'transcribing' ||
      'running' ||
      'processing' ||
      'in_progress' ||
      'in-progress' ||
      'active' => statusTranscribing,
      'completed' ||
      'complete' ||
      'done' ||
      'finished' ||
      'succeeded' => statusCompleted,
      'cancelled' || 'canceled' || 'stopped' || 'aborted' => statusCancelled,
      'failed' || 'failure' || 'error' => statusFailed,
      'interrupted' || 'recovered' => statusInterrupted,
      _ => statusUnknown,
    };
  }

  String get kindFileBadge => tr('Файл', 'File');
  String get kindLiveBadge => tr('Запись', 'Live');

  String get actionRetry => tr('Повторить', 'Retry');
  String get actionCancelJob => tr('Отменить задачу', 'Cancel Task');
  String get actionRemoveFromQueue =>
      tr('Убрать из очереди', 'Remove from Queue');
  String get actionDeleteRecording => tr('Удалить запись', 'Delete Recording');
  String get confirmDeleteRecordingTitle =>
      tr('Удалить запись из архива?', 'Delete recording from archive?');
  String get confirmDeleteRecordingBody => tr(
    'Текст расшифровки, сегменты и связанные файлы будут удалены безвозвратно.',
    'The transcript text, segments, and associated session data will be permanently deleted.',
  );

  String get emptyHistoryTitle => tr('Архив записей пуст', 'No Recordings Yet');
  String get emptyHistorySubtitle => tr(
    'Начните живую запись с микрофона/системы или добавьте аудиофайл для расшифровки.',
    'Start a live capture from microphone/system or open an audio file to transcribe.',
  );

  // ---------------------------------------------------------------------------
  // Transcript & Diarization
  // ---------------------------------------------------------------------------
  String get transcriptTitle => tr('Расшифровка', 'Transcript');
  String get transcriptEmptyTitle =>
      tr('Запись не выбрана', 'No Recording Selected');
  String get transcriptEmptySubtitle => tr(
    'Выберите запись в боковой панели или начните новый захват.',
    'Select a recording from the sidebar or start a new capture session.',
  );
  String get transcriptNoSegmentsTitle =>
      tr('Сегменты речи не обнаружены', 'No Speech Segments Found');
  String get transcriptNoSegmentsSubtitle => tr(
    'Аудиозапись не содержит распознанной речи или ещё обрабатывается.',
    'This audio contains no recognized speech or is still being processed.',
  );
  String get transcriptSearchPlaceholder =>
      tr('Найти в тексте расшифровки…', 'Find in transcript…');
  String get segmentEditAction => tr('Редактировать сегмент', 'Edit Segment');
  String get segmentSaveAction => tr('Сохранить сегмент', 'Save Segment');
  String get segmentMergeAction => tr('Объединить выбранные', 'Merge Selected');
  String get transcriptRenameAction =>
      tr('Переименовать запись', 'Rename Recording');
  String get transcriptClearAction => tr('Очистить текст', 'Clear Transcript');
  String get transcriptCopyAction => tr('Копировать текст', 'Copy Transcript');
  String get transcriptCopiedToast =>
      tr('Скопировано в буфер обмена', 'Copied to clipboard');
  String get transcriptExportAction => tr('Экспорт…', 'Export…');
  String get transcriptRevealAction =>
      tr('Показать в Проводнике', 'Reveal in Explorer');

  String get exportFormatTxt => tr('Текст (.txt)', 'Plain Text (.txt)');
  String get exportFormatMd => tr('Markdown (.md)', 'Markdown (.md)');
  String get exportFormatSrt => tr('Субтитры (.srt)', 'Subtitles (.srt)');
  String get exportFormatVtt => tr('WebVTT (.vtt)', 'WebVTT (.vtt)');
  String get exportFormatJson => tr('JSON (.json)', 'JSON (.json)');

  String get trackMicrophone => tr('Микрофон', 'Microphone');
  String get trackSystem => tr('Система', 'System');
  String get trackFile => tr('Аудиофайл', 'File Track');

  String get segmentProvisionalBadge => tr('Черновик', 'Provisional');
  String get segmentFinalBadge => tr('Финал', 'Final');

  // Diarization
  String get diarizeTitle => tr('Диаризация спикеров', 'Speaker Diarization');
  String get diarizeSubtitle => tr(
    'Разделение реплик по голосам и переименование участников',
    'Separate utterances by voice characteristics and rename participants',
  );
  String get diarizeRunAction => tr('Разделить по спикерам', 'Run Diarization');
  String get diarizeSpeakerCountLabel => tr('Число спикеров', 'Speaker Count');
  String get diarizeSpeakerCountAuto => tr('Автоопределение', 'Auto-detect');
  String get diarizeModelReady =>
      tr('Модель диаризации установлена', 'Diarization model installed');
  String get diarizeModelMissing =>
      tr('Модель диаризации не скачана', 'Diarization model not installed');
  String get diarizeDownloadModelAction =>
      tr('Скачать модель диаризации', 'Download Diarization Model');
  String get speakerRenameTitle =>
      tr('Переименовать спикера', 'Rename Speaker');
  String get speakerOldNameLabel => tr('Текущее имя', 'Current Name');
  String get speakerNewNameLabel => tr('Новое имя спикера', 'New Speaker Name');
  String get speakerDefaultPrefix => tr('Спикер', 'Speaker');
  String get phraseRecognitionLabel => tr(
    'Распознавание фраз и границ реплик',
    'Phrase & Utterance Boundary Detection',
  );

  // ---------------------------------------------------------------------------
  // Summary & Proofread
  // ---------------------------------------------------------------------------
  String get summaryTabTitle => tr('Сводка', 'Summary');
  String get proofreadTabTitle => tr('Вычитка и корректура', 'Proofread');
  String get summaryGenerateAction => tr('Создать сводку', 'Generate Summary');
  String get summaryCancelAction =>
      tr('Остановить генерацию', 'Stop Generation');
  String get summarySaveAction => tr('Сохранить сводку', 'Save Summary');
  String get summaryExportAction => tr('Экспорт сводки…', 'Export Summary…');
  String get summaryCopyAction => tr('Копировать сводку', 'Copy Summary');
  String get summaryEmptyState => tr(
    'Сводка ещё не создана. Выберите движок (Ollama, локальный GGUF или API) и нажмите «Создать сводку».',
    'No summary generated yet. Choose an engine (Ollama, local GGUF, or API) and click Generate Summary.',
  );

  String get proofreadRunAction =>
      tr('Выполнить корректуру', 'Run Proofreading');
  String get proofreadSaveAction =>
      tr('Сохранить вычитку', 'Save Proofread Text');
  String get proofreadCopyAction =>
      tr('Копировать вычитку', 'Copy Proofread Text');
  String get proofreadEmptyState => tr(
    'Вычитка исправляет опечатки, пунктуацию и согласование без искажения фактов.',
    'Proofreading fixes punctuation, casing, and recognition slips without altering facts.',
  );

  String get llmSourceLabel => tr('Движок генерации', 'Inference Source');
  String get llmSourceOllama => tr('Ollama (локальный)', 'Ollama (Local)');
  String get llmSourceGguf => tr('Локальный GGUF', 'Local GGUF');
  String get llmSourceApi =>
      tr('OpenAI-совместимый API', 'OpenAI-Compatible API');

  String get llmEndpointLabel => tr('URL эндпоинта', 'Endpoint URL');
  String get llmModelLabel => tr('Модель', 'Model');
  String get llmGgufPathLabel => tr('Путь к GGUF-файлу', 'GGUF File Path');
  String get llmPickGgufAction => tr('Выбрать GGUF…', 'Pick GGUF…');
  String get llmApiKeyLabel => tr('API-ключ', 'API Key');
  String get llmSaveApiKeyAction => tr('Сохранить ключ', 'Save API Key');
  String get llmRefreshModelsAction => tr('Обновить модели', 'Refresh Models');
  String get llmInstallRuntimeAction =>
      tr('Установить локальный рантайм', 'Install Local Runtime');
  String get llmDownloadDefaultModelAction =>
      tr('Скачать рекомендуемую GGUF-модель', 'Download Default GGUF Model');
  String get llmPromptLabel => tr('Системный промпт сводки', 'Summary Prompt');
  String get llmPresetLabel => tr('Шаблон сводки', 'Summary Preset');
  String get llmPresetShort => tr('Краткая сводка', 'Concise Brief');
  String get llmPresetDetailed => tr('Подробный протокол', 'Detailed Minutes');
  String get llmPresetTasks =>
      tr('Решения и задачи', 'Decisions & Action Items');
  String get llmPresetCustom => tr('Пользовательский', 'Custom');
  String get llmTemperatureLabel => tr('Температура', 'Temperature');
  String get llmMaxTokensLabel => tr('Макс. токенов', 'Max Tokens');
  String get llmTimeoutLabel => tr('Таймаут (сек)', 'Timeout (sec)');

  // ---------------------------------------------------------------------------
  // Compare (Multi-Model ASR Benchmark)
  // ---------------------------------------------------------------------------
  String get compareTitle =>
      tr('Сравнение моделей распознавания', 'ASR Model Comparison');
  String get compareSubtitle => tr(
    'Запуск нескольких вариантов GigaAM на одной записи с оценкой RTF, WER/CER и пиковой памяти',
    'Benchmark multiple GigaAM variants on the same recording with RTF, WER/CER, and peak memory metrics',
  );
  String get compareRunAction => tr('Запустить сравнение', 'Run Comparison');
  String get compareCancelAction =>
      tr('Отменить сравнение', 'Cancel Comparison');
  String get compareSelectVariantsLabel =>
      tr('Варианты моделей для теста', 'Model Variants to Compare');
  String get compareReferenceLabel => tr(
    'Эталонный текст (необязательно, для расчёта WER/CER)',
    'Reference Transcript (optional, for WER/CER)',
  );
  String get compareReferencePlaceholder => tr(
    'Вставьте эталонный текст для вычисления ошибки по словам (WER) и символам (CER)…',
    'Paste ground-truth reference text to compute Word Error Rate (WER) and Character Error Rate (CER)…',
  );
  String get compareMetricRtf => tr('RTF (скорость)', 'RTF');
  String get compareMetricWer => tr('WER (слова)', 'WER');
  String get compareMetricCer => tr('CER (символы)', 'CER');
  String get compareMetricLoad => tr('Загрузка', 'Cold Load');
  String get compareMetricProcess => tr('Обработка', 'Process Time');
  String get compareMetricVram => tr('Пик VRAM', 'Peak VRAM');
  String get compareMetricNodes => tr('Узлы GPU/CPU', 'GPU/CPU Nodes');
  String get compareMetricSegments => tr('Сегментов', 'Segments');
  String get compareEmptyTitle =>
      tr('Отчёт сравнения отсутствует', 'No Comparison Report Yet');
  String get compareEmptySubtitle => tr(
    'Выберите минимум две модели и запустите сравнение на текущей аудиозаписи.',
    'Select two or more ASR variants and run a benchmark on the current recording.',
  );

  // ---------------------------------------------------------------------------
  // Settings (Basic & Advanced)
  // ---------------------------------------------------------------------------
  String get settingsTitle =>
      tr('Настройки рабочей станции', 'Workstation Settings');
  String get settingsSubtitle => tr(
    'Оформление, профили распознавания, ускорение GPU, модели и интеграции',
    'Appearance, transcription profiles, GPU acceleration, models, and integrations',
  );
  String get settingsModeBasic => tr('Основные', 'Basic');
  String get settingsModeAdvanced => tr('Инженерные (Advanced)', 'Advanced');

  String get settingsSectionAppearance =>
      tr('Интерфейс и язык', 'Appearance & Language');
  String get settingsThemeLabel => tr('Тема оформления', 'Color Theme');
  String get settingsThemeDescription => tr(
    'Обсидиановая тёмная тема для студии или тёплая бумажная для длительного чтения',
    'Obsidian studio dark palette or warm editorial paper light palette',
  );
  String get themeOptionSystem => tr('Системная', 'System');
  String get themeOptionDark => tr('Тёмная (Obsidian)', 'Dark (Obsidian)');
  String get themeOptionLight =>
      tr('Светлая (Warm Paper)', 'Light (Warm Paper)');

  String get settingsLanguageLabel =>
      tr('Язык интерфейса', 'Interface Language');
  String get settingsLanguageDescription => tr(
    'Мгновенное переключение RU / EN без перезапуска',
    'Instant RU / EN switch without restart',
  );
  String get languageOptionRu => 'Русский (RU)';
  String get languageOptionEn => 'English (EN)';

  String get settingsDefaultSourceLabel =>
      tr('Источник на главной по умолчанию', 'Default Home Capture Source');

  String get settingsSectionWorkflow =>
      tr('Профиль и постобработка', 'Workflow Profile & Post-Processing');
  String get settingsProfileLabel =>
      tr('Профиль рабочей станции', 'Workstation Profile');
  String get settingsApplyProfileAction =>
      tr('Применить профиль', 'Apply Profile');
  String get settingsPunctuationLabel =>
      tr('Режим пунктуации', 'Punctuation Mode');
  String get punctuationOptionNative =>
      tr('Встроенная (E2E модель)', 'Native (End-to-End Model)');
  String get punctuationOptionLocalRules =>
      tr('Локальные правила', 'Local Heuristic Rules');
  String get punctuationOptionOff => tr('Без пунктуации', 'Disabled');

  String get settingsAutoCopyLabel =>
      tr('Автокопирование после завершения', 'Auto-Copy on Completion');
  String get autoCopyOptionOff => tr('Выключено', 'Off');
  String get autoCopyOptionTranscript =>
      tr('Текст расшифровки', 'Transcript Text');
  String get autoCopyOptionSummary => tr('Текст сводки', 'Summary Text');

  String get settingsKeepAudioLabel =>
      tr('Сохранять аудиофайлы в архиве', 'Retain Audio Files in Archive');
  String get settingsAutoSummarizeLabel =>
      tr('Автоматически создавать сводку', 'Auto-Generate Summary');
  String get settingsDefaultDiarizeLabel =>
      tr('Диаризация по умолчанию', 'Enable Speaker Diarization by Default');
  String get settingsAllowNetworkLabel => tr(
    'Разрешить внешние сетевые подключения',
    'Allow External Network Requests',
  );

  String get settingsSectionModels =>
      tr('Модели распознавания GigaAM', 'GigaAM ASR Model Catalog');
  String get modelInstalledBadge => tr('Установлена', 'Installed');
  String get modelSelectedBadge => tr('Активна', 'Active');
  String get modelRecommendedBadge => tr('Рекомендуется', 'Recommended');
  String get modelSelectAction => tr('Выбрать', 'Select');
  String get modelDownloadAction => tr('Скачать модель', 'Download Model');
  String get modelCancelDownloadAction =>
      tr('Отменить загрузку', 'Cancel Download');
  String get modelUnloadAction =>
      tr('Выгрузить из памяти', 'Unload from Memory');
  String get modelOpenDirAction =>
      tr('Открыть папку моделей', 'Open Models Folder');

  String get settingsSectionHardware => tr(
    'Ускорение GPU и диагностика ONNX/Sidecar',
    'GPU Acceleration & Runtime Diagnostics',
  );
  String get deviceModeLabel =>
      tr('Режим вычислителя', 'Execution Device Mode');
  String get deviceModeAuto =>
      tr('Авто (GPU с откатом на CPU)', 'Auto (GPU with CPU Fallback)');
  String get deviceModeGpuOnly => tr('Только GPU', 'GPU Only');
  String get deviceModeCpuOnly => tr('Только CPU', 'CPU Only');

  String get preferredGpuLabel =>
      tr('Предпочтительный провайдер GPU', 'Preferred GPU Provider');
  String get gpuProviderAuto => tr('Автовыбор', 'Auto');
  String get gpuProviderCuda => 'NVIDIA CUDA';
  String get gpuProviderDirectMl => 'DirectML (DX12)';

  String get cudaInstallAction => tr(
    'Установить библиотеки CUDA Runtime',
    'Install CUDA Runtime Libraries',
  );
  String get sidecarStatusLabel =>
      tr('Статус ASR Sidecar', 'ASR Sidecar Status');
  String get sidecarInstallAction =>
      tr('Установить / Пересобрать Sidecar', 'Install / Repair Sidecar');
  String get sidecarRunningBadge => tr('Запущен', 'Running');
  String get sidecarStoppedBadge => tr('Остановлен', 'Stopped');

  String get settingsSectionExternalStt => tr(
    'Внешний STT сервер (OpenAI Audio API)',
    'External STT Server (OpenAI Audio API)',
  );
  String get externalSttEnabledLabel =>
      tr('Использовать внешний STT сервер', 'Enable External STT Endpoint');
  String get externalSttBaseUrlLabel => tr('Базовый URL', 'Base URL');
  String get externalSttModelLabel => tr('Имя модели', 'Model Name');
  String get externalSttLanguageLabel => tr('Код языка', 'Language Code');
  String get externalSttTimeoutLabel => tr('Таймаут (сек)', 'Timeout (sec)');
  String get externalSttAllowHttpLabel => tr(
    'Разрешить незашифрованный HTTP (не localhost)',
    'Allow Insecure Remote HTTP',
  );
  String get externalSttConsentLabel => tr(
    'Подтверждаю отправку аудио на удалённый сервер',
    'I consent to sending audio to this remote endpoint',
  );
  String get externalSttTestAction =>
      tr('Проверить соединение', 'Test Connection');

  String get settingsSectionPaths => tr(
    'Пути данных и изоляция профиля',
    'Data Directories & Profile Isolation',
  );
  String get pathDataDirLabel => tr('Каталог данных', 'Data Directory');
  String get pathLocalDataDirLabel =>
      tr('Локальный каталог', 'Local Data Directory');
  String get pathModelsDirLabel => tr('Каталог моделей', 'Models Directory');
  String get pathLogsDirLabel => tr('Каталог логов', 'Logs Directory');

  // ---------------------------------------------------------------------------
  // Google Drive Sync & Snapshots
  // ---------------------------------------------------------------------------
  String get driveTitle =>
      tr('Синхронизация с Google Диском', 'Google Drive Cloud Snapshots');
  String get driveSubtitle => tr(
    'Резервное копирование записей, дерево ревизий и разрешение конфликтов веток',
    'Backup recording snapshots, inspect revision trees, and resolve branch conflicts',
  );
  String get driveConnectAction =>
      tr('Подключить Google Диск', 'Connect Google Drive');
  String get driveDisconnectAction => tr('Отключить', 'Disconnect');
  String get driveConnectedBadge => tr('Подключено', 'Connected');
  String get driveDisconnectedBadge => tr('Не подключено', 'Not Connected');
  String get drivePrepareFolderAction =>
      tr('Проверить папку облака', 'Prepare Cloud Folder');
  String get driveUploadAction => tr('Выгрузить снимок', 'Upload Snapshot');
  String get driveRestoreAction => tr('Восстановить копию', 'Restore Snapshot');
  String get driveTrashAction =>
      tr('Удалить снимок в корзину', 'Move Snapshot to Trash');
  String get driveResolveAction =>
      tr('Разрешить конфликт веток', 'Resolve Branch Conflict');
  String get driveSaveSelectionAction =>
      tr('Сохранить выбор синхронизации', 'Save Sync Selection');
  String get driveQueuePending => tr('Ожидают', 'Pending');
  String get driveQueueUploading => tr('Загрузка', 'Uploading');
  String get driveQueueSynced => tr('Синхронизировано', 'Synced');
  String get driveQueueAuthRequired => tr('Требуется вход', 'Auth Required');
  String get driveSnapshotsSection => tr('Облачные снимки', 'Remote Snapshots');
  String get driveBranchesSection =>
      tr('Ветки и история ревизий', 'Branches & Revision Lineage');
  String get driveHeadBadge => tr('Актуальная (HEAD)', 'HEAD');
  String get driveConcurrentBadge => tr('Конфликт веток', 'Concurrent Branch');

  // ---------------------------------------------------------------------------
  // Legacy Upstream Import
  // ---------------------------------------------------------------------------
  String get legacyImportTitle =>
      tr('Импорт из предыдущей версии', 'Legacy Archive Import');
  String get legacyImportSubtitle => tr(
    'Безопасная миграция записей и аудиофайлов из старого профиля приложения',
    'Non-destructive migration of recordings and audio files from a previous installation profile',
  );
  String get legacyImportRunAction =>
      tr('Импортировать архив', 'Import Legacy Archive');
  String get legacyImportAvailableBadge =>
      tr('Найден архив для импорта', 'Legacy Archive Detected');
  String get legacyImportUnavailableBadge =>
      tr('Старый архив не обнаружен', 'No Legacy Archive Found');
  String get legacyImportDoneBadge =>
      tr('Импорт уже выполнен', 'Already Imported');

  // ---------------------------------------------------------------------------
  // Audio Player Dock
  // ---------------------------------------------------------------------------
  String get playerPlay => tr('Воспроизвести', 'Play');
  String get playerPause => tr('Пауза', 'Pause');
  String get playerStop => tr('Остановить плеер', 'Stop Playback');
  String get playerSeekTooltip => tr('Перемотка аудио', 'Seek audio position');
  String get playerMissingAudioNotice => tr(
    'Аудиофайл для этой записи недоступен или был удалён',
    'Audio file for this recording is missing or was not retained',
  );
  String get playerNoTrackLoaded =>
      tr('Аудиодорожка не загружена', 'No audio track loaded');

  // ---------------------------------------------------------------------------
  // Common Actions, Dialogs, Errors & Accessibility
  // ---------------------------------------------------------------------------
  String get actionSave => tr('Сохранить', 'Save');
  String get actionCancel => tr('Отмена', 'Cancel');
  String get actionClose => tr('Закрыть', 'Close');
  String get actionConfirm => tr('Подтвердить', 'Confirm');
  String get actionApply => tr('Применить', 'Apply');
  String get actionRefresh => tr('Обновить', 'Refresh');
  String get actionCopy => tr('Копировать', 'Copy');
  String get actionDismiss => tr('Скрыть', 'Dismiss');
  String get actionBrowse => tr('Обзор…', 'Browse…');

  String get loadingLabel => tr('Загрузка…', 'Loading…');
  String get errorBannerTitle => tr('Ошибка выполнения', 'Operation Error');
  String get warningBannerTitle => tr('Предупреждение', 'Warning');
  String get diagnosticsShowLabel =>
      tr('Техническая диагностика', 'Technical Diagnostics');
  String get copyDiagnosticsAction =>
      tr('Скопировать диагностику', 'Copy Diagnostics');

  // Accessibility (Semantics)
  String get a11yCloseDialog => tr('Закрыть диалоговое окно', 'Close dialog');
  String get a11yToggleOn => tr('Включено', 'Enabled');
  String get a11yToggleOff => tr('Выключено', 'Disabled');
  String get a11yChecked => tr('Отмечено', 'Checked');
  String get a11yUnchecked => tr('Не отмечено', 'Unchecked');
  String get a11ySelected => tr('Выбрано', 'Selected');
  String get a11yNotSelected => tr('Не выбрано', 'Not selected');
  String get a11yOpenDropdown =>
      tr('Открыть выпадающий список', 'Open dropdown menu');
  String get a11yVuMeter =>
      tr('Индикатор уровня сигнала', 'Signal level meter');
  String get a11ySeekSlider =>
      tr('Ползунок позиции воспроизведения', 'Playback position slider');

  // ---------------------------------------------------------------------------
  // Consumer capture-to-transcript workspace
  // ---------------------------------------------------------------------------
  String get consumerNavCreate => tr('Новая расшифровка', 'New transcript');
  String get consumerNavLibrary => tr('Библиотека', 'Library');
  String get consumerNavCompare => tr('Сравнение', 'Compare');
  String get consumerLocalOnly =>
      tr('Только на этом устройстве', 'On this device');
  String get consumerLocalOnlyDetail => tr(
    'Аудио и текст остаются на компьютере, пока вы сами не выберете экспорт или внешний сервис.',
    'Audio and text stay on this computer unless you choose an export or an external service.',
  );
  String get consumerHeroEyebrow =>
      tr('ЛОКАЛЬНАЯ РАСШИФРОВКА', 'LOCAL TRANSCRIPTION');
  String get consumerHeroTitle =>
      tr('Разговор —\nв готовый текст.', 'Conversation,\nmade useful.');
  String get consumerHeroBody => tr(
    'Запишите встречу или откройте аудио. VØXSTEN превратит речь в аккуратный текст, который удобно читать, править и передавать дальше.',
    'Record a conversation or open an audio file. VØXSTEN turns speech into a clear document that is easy to read, refine, and share.',
  );
  String get consumerCaptureTitle =>
      tr('Что будем слушать?', 'What should VØXSTEN hear?');
  String get consumerCaptureSubtitle => tr(
    'Выберите один источник. Технические параметры можно открыть перед записью.',
    'Choose one source. Recording options stay out of the way until you need them.',
  );
  String get consumerSourceMicHint =>
      tr('Ваш голос и голоса рядом', 'Your voice and the room');
  String get consumerSourceSystemHint => tr(
    'Всё, что звучит на этом компьютере',
    'Everything playing on this computer',
  );
  String get consumerSourceApplicationHint => tr(
    'Звук одного выбранного приложения',
    'Audio from one selected application',
  );
  String get consumerImport => tr('Импортировать аудио', 'Import audio');
  String get consumerImportHint => tr(
    'WAV, MP3, FLAC, OGG, M4A или видео',
    'WAV, MP3, FLAC, OGG, M4A, or video',
  );
  String get consumerRecordingOptions =>
      tr('Настройки записи', 'Recording options');
  String get consumerHideOptions => tr('Скрыть настройки', 'Hide options');
  String get consumerAddMicrophone => tr(
    'Добавить микрофон к системному звуку',
    'Add microphone to computer audio',
  );
  String get consumerApplicationLabel => tr('Приложение', 'Application');
  String get consumerApplicationPlaceholder =>
      tr('Выберите звучащее приложение', 'Choose a playing application');
  String get consumerApplicationRequired => tr(
    'Чтобы продолжить, выберите звучащее приложение.',
    'Choose a playing application to continue.',
  );
  String get consumerApplicationHelp => tr(
    'Системный звук не подменит выбранный процесс.',
    'VØXSTEN never substitutes system audio for the selected process.',
  );
  String get consumerReady => tr('Можно начинать', 'Ready when you are');
  String get consumerRecordingLive => tr('Идёт запись', 'Listening now');
  String get consumerRecordingPaused =>
      tr('Запись на паузе', 'Recording paused');
  String get consumerFinishRecording =>
      tr('Завершить и расшифровать', 'Finish & transcribe');
  String get consumerFinalizingBody => tr(
    'Сохраняем аудио и готовим расшифровку. Не закрывайте приложение.',
    'Saving the audio and preparing your transcript. Keep VØXSTEN open for a moment.',
  );
  String get consumerModelNeeded => tr(
    'Сначала выберите локальную модель распознавания.',
    'Choose a local recognition model to get started.',
  );
  String get consumerChooseModel => tr('Выбрать модель', 'Choose model');
  String get consumerRecent => tr('Недавние тексты', 'Recent transcripts');
  String get consumerViewLibrary => tr('Вся библиотека', 'View library');
  String get consumerEmptyLibraryTitle =>
      tr('Здесь появятся ваши расшифровки', 'Your transcripts will live here');
  String get consumerEmptyLibraryBody => tr(
    'Завершите запись или импортируйте аудио — исходник и текст останутся в локальной библиотеке.',
    'Finish a recording or import audio. The source and transcript will stay together in your local library.',
  );
  String get consumerLibraryTitle => tr('Ваши записи', 'Your library');
  String get consumerLibrarySearch =>
      tr('Поиск по названиям и тексту', 'Search titles and transcripts');
  String get consumerNoSearchResults => tr(
    'Ничего не найдено. Попробуйте другой запрос.',
    'No matches. Try a different search.',
  );
  String consumerLibraryCount(int count) =>
      tr('$count в библиотеке', '$count in library');
  String get consumerOpenTranscript =>
      tr('Открыть расшифровку', 'Open transcript');
  String get consumerBackToLibrary => tr('К библиотеке', 'Back to library');
  String get consumerTextTab => tr('Текст', 'Transcript');
  String get consumerSummaryTab => tr('Сводка', 'Summary');
  String get consumerRefineTab => tr('Корректура', 'Refine');
  String get consumerEdit => tr('Изменить', 'Edit');
  String get consumerSave => tr('Сохранить', 'Save');
  String get consumerPlaySegment =>
      tr('Прослушать фрагмент', 'Play this passage');
  String consumerWordCount(int count) {
    if (!isRu) return '$count words';
    final lastTwo = count % 100;
    final last = count % 10;
    final suffix = lastTwo >= 11 && lastTwo <= 14
        ? 'слов'
        : last == 1
        ? 'слово'
        : last >= 2 && last <= 4
        ? 'слова'
        : 'слов';
    return '$count $suffix';
  }

  String get consumerMore => tr('Ещё', 'More');
  String get consumerProcessing => tr('Распознаём речь', 'Transcribing audio');
  String get consumerProcessingBody => tr(
    'Текст появляется по мере обработки. Можно остановить задачу — уже записанный звук сохранится.',
    'Text appears as processing continues. You can cancel; the recorded audio stays in your library.',
  );
  String get consumerCancelProcessing =>
      tr('Остановить обработку', 'Cancel processing');
  String get consumerProcessingFailed =>
      tr('Не удалось завершить расшифровку', 'Transcription did not finish');
  String get consumerEmptyTranscript => tr('Текст пока пуст', 'No text yet');
  String get consumerEmptyTranscriptBody => tr(
    'В этой записи пока нет распознанной речи. Исходное аудио сохранено.',
    'No recognized speech is available yet. The original audio is still preserved.',
  );
  String get consumerSummaryEmpty => tr(
    'Соберите главное из разговора: темы, решения и следующие шаги.',
    'Distill the conversation into themes, decisions, and next steps.',
  );
  String get consumerSummaryBusy => tr('Создаём сводку…', 'Writing summary…');
  String get consumerRefineEmpty => tr(
    'Исправьте пунктуацию, опечатки и очевидные ошибки распознавания, не меняя факты и исходный текст.',
    'Fix punctuation, typos, and recognition slips without changing the facts or the original transcript.',
  );
  String get consumerRefineAction => tr('Улучшить текст', 'Refine transcript');
  String get consumerRefineBusy => tr('Корректируем…', 'Refining…');
  String get consumerRefineNote => tr(
    'Новая версия сохраняется отдельно. Исходная расшифровка не изменится.',
    'The revision is saved separately. Your original transcript stays untouched.',
  );
  String get consumerRevisionHint => tr(
    'Версию можно отредактировать вручную перед сохранением или копированием.',
    'Edit this revision manually before saving or copying it.',
  );
  String get consumerSaveRevision => tr('Сохранить версию', 'Save revision');
  String get consumerCopyRevision => tr('Копировать версию', 'Copy revision');
  String get consumerTheme => tr('Сменить тему', 'Change theme');
  String get consumerLanguage => tr('Язык интерфейса', 'Interface language');
  String get consumerOpenCapture => tr('Открыть запись', 'Open capture');
  String get consumerNewRecording => tr('Новая запись', 'New recording');
  String get consumerRefresh => tr('Обновить', 'Refresh');
  String get consumerUntitled => tr('Без названия', 'Untitled transcript');
  String get consumerLocalProcessing =>
      tr('Локальная обработка', 'Local processing');

  /// Formats seconds into fixed tabular `HH:MM:SS` (`00:00:00`).
  static String formatTimecode(double seconds) {
    if (!seconds.isFinite || seconds < 0) {
      return '00:00:00';
    }
    final totalSecs = seconds.floor();
    final hours = totalSecs ~/ 3600;
    final minutes = (totalSecs % 3600) ~/ 60;
    final secs = totalSecs % 60;
    final hh = hours.toString().padLeft(2, '0');
    final mm = minutes.toString().padLeft(2, '0');
    final ss = secs.toString().padLeft(2, '0');
    return '$hh:$mm:$ss';
  }
}

/// Optional [InheritedWidget] to provide [VoxStrings] down the widget tree.
class VoxStringsScope extends InheritedWidget {
  const VoxStringsScope({
    super.key,
    required this.strings,
    required super.child,
  });

  final VoxStrings strings;

  @override
  bool updateShouldNotify(VoxStringsScope oldWidget) =>
      oldWidget.strings.locale != strings.locale;
}
