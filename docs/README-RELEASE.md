# VØXSTEN 0.3.6 SYNTHESIS — Windows x64

**Sound into substance.** Локальная запись, транскрибация и саммаризация.

## Русский

### Установка

Запустите `voxsten-0.3.6-windows-x64-setup.exe` либо распакуйте портативную сборку целиком и откройте `voxsten.exe`, оставив DLL рядом. Нужен Windows x64 и Microsoft Edge WebView2 Runtime. Сборки не подписаны и могут вызвать предупреждение SmartScreen. Контрольные суммы — в `SHA256SUMS.txt`. Портативная сборка, если приложена к релизу, использует имя `voxsten-0.3.6-windows-x64-portable.zip`.

Весов в установщике нет: базовая модель скачивается из интерфейса один раз (около 227 МБ), после чего запись, локальное распознавание и редактирование работают без интернета. Саммари идёт локально через Ollama или GGUF либо через выбранный внешний профиль.

### Что нового

- **Профили саммаризации.** Несколько именованных подключений к OpenAI-совместимому API, Ollama или локальному GGUF. Свои адрес, модель, температура, контекст, лимит генерации, таймаут, уровень рассуждения и стратегия фрагментов у каждого профиля. Ключи хранятся в системном хранилище, а не в настройках.
- **Контекст и генерация раздельно.** Окно модели и максимальный ответ задаются независимо; по умолчанию лимит генерации — 8192 токена.
- **Авто, одним запросом или по фрагментам.** «Авто» выбирает один запрос, когда расшифровка помещается, и переходит к фрагментам, когда нет. «По фрагментам» делит текст по абзацам и предложениям и иерархически сводит результат.
- **Библиотека промптов.** Шесть встроенных промптов только для чтения и свои именованные промпты с названиями на русском и английском.
- **Поток и журнал.** Предпросмотр ответа, отмена запуска, этапы обработки и реальные метрики. Рассуждение модели показывается только если провайдер его вернул, только для текущей операции и не сохраняется; оно может содержать фрагменты исходного текста. Ключи в журнал не попадают.

Сохранены локальный GGUF и Ollama, запись, импорт, библиотека, редактор, диаризация, сравнение моделей, заметки, телеметрия и Google Drive Backup.

### Перенос данных

VØXSTEN — отдельная сборка и не заменяет установку GigaAM Desktop. Для переноса истории закройте прежнее приложение и откройте **Настройки → Данные: импорт из GigaAM Desktop**. Импорт работает только в пустую библиотеку и только для чтения; старая библиотека остаётся на месте. Настройки устройства, ключи, внешние подключения, кэш весов и отложенные облачные загрузки автоматически не переносятся. Не удаляйте оригинал до проверки записей и связанных файлов.

### Важно

- Саммари — черновик: проверяйте факты, имена, числа и сроки. Внешний профиль получает текст расшифровки и промпт; локальные Ollama и GGUF оставляют текст на компьютере.
- Пресеты подключений — отправная точка, а не сертификация стороннего сервиса. Доступность, каталог моделей и условия зависят от аккаунта и провайдера.
- Публичные бинарники — Windows x64. Исходный код других платформ не означает равной поддержки.
- MIT-лицензия приложения не перелицензирует веса моделей и сторонние компоненты.

### Происхождение

VØXSTEN поддерживает NZDS/SOFTWARE. Проект основан на GigaAM Desktop автора kwexz; исходная лицензия MIT и авторское уведомление сохранены. Это не официальная дистрибуция GigaAM. См. `LICENSE` и `THIRD_PARTY_NOTICES.md`.

## English

### Install

Run `voxsten-0.3.6-windows-x64-setup.exe`, or extract the portable build completely and open `voxsten.exe` with its DLLs in place. Windows x64 and Microsoft Edge WebView2 Runtime are required. Builds are unsigned and may trigger a SmartScreen warning. Checksums are in `SHA256SUMS.txt`. When attached, the portable build uses `voxsten-0.3.6-windows-x64-portable.zip`.

The installer does not include model weights: the base model is downloaded once from the app (about 227 MB). After that, capture, local transcription and editing work offline. Summaries run locally through Ollama or GGUF, or through the external profile you choose.

### What’s new

- **Summarization profiles.** Several named connections to an OpenAI-compatible API, Ollama or local GGUF. Each profile has its own endpoint, model, temperature, context window, generation limit, timeout, reasoning level and chunk strategy. Keys live in the system credential store, not settings.
- **Separate context and generation.** The model window and the answer limit are independent; the generation limit defaults to 8192 tokens.
- **Auto, Single or Chunked.** Auto uses one request when the transcript fits and switches to chunks when it does not. Chunked splits by paragraphs and sentences and reduces the result hierarchically.
- **Prompt library.** Six read-only built-ins plus your own named prompts, with separate Russian and English names.
- **Streaming and log.** A live preview, cancellation, processing stages and real metrics. Model reasoning appears only when the provider returns it, only for the current operation, and is not persisted; it may quote source text. Keys never enter the log.

Local GGUF and Ollama remain. Capture, import, library, editor, diarization, model comparison, notes, runtime telemetry and Google Drive Backup are preserved.

### Migration

VØXSTEN is a separate build and does not replace a GigaAM Desktop installation. To bring over history, close the previous app and open **Settings → Data: import from GigaAM Desktop**. Import works only into an empty library and is read-only; the old library stays in place. Device settings, keys, external connections, model cache and pending cloud uploads are not transferred automatically. Do not delete the original before checking recordings and related files.

### Important

- A summary is a draft: check facts, names, numbers and dates. A remote profile receives the transcript and prompt; local Ollama and GGUF keep the text on the computer.
- Connection presets are starting points, not third-party certification. Availability, model catalog and terms depend on the account and provider.
- Public binaries target Windows x64. Source for other platforms does not imply equivalent support.
- The application’s MIT license does not relicense model weights or third-party components.

### Provenance

VØXSTEN is maintained by NZDS/SOFTWARE and is based on GigaAM Desktop by kwexz; the original MIT license and copyright notice are preserved. This is not an official GigaAM distribution. See `LICENSE` and `THIRD_PARTY_NOTICES.md`.
