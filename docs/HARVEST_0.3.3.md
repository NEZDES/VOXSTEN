# VØXSTEN 0.3.3 HARVEST — матрица переноса upstream

> **Release Gate: NO-GO.** Прежний GO отозван после ручной эксплуатации:
> браузерный Яндекс Телемост распознаётся обрывками, смена модели может прервать
> запись, а выбор формата и диагностика ошибок не прошли приёмку. Результаты
> ниже — исторические проверки переноса HARVEST, не доказательство готовности.
> Нужна повторная нативная проверка на Windows, включая продолжительный
> двусторонний разговор и сравнение архива, входа ASR и расшифровки.

Аудит: `kwexz/GigaAM-Desktop`, диапазон `v0.2.1..v0.2.3` (HEAD `ab9b8f0`), сверка с реальным
кодом VØXSTEN, а не с release notes. Точка форка определена по совпадению хешей файлов:
диаризация, `gguf_runtime`, `editor-harness` и промпты суммаризации уже соответствовали v0.2.3.

| Коммит upstream | Подсистема | Возможность | Статус в 0.3.3 | Доказательство |
| --- | --- | --- | --- | --- |
| `bb3935c` | ASR/суммаризация | Окна диаризации по всему фрагменту, доминирующий голос, счётчик спикеров | Уже было | `diarization.rs` идентичен v0.2.3 |
| `bb3935c` | ASR | Изменяемый промпт суммаризации, отмена задачи | Уже было, расширено | `summarization.rs:29-88`, `lib.rs` `cancel_summary` |
| `16db107` | ASR | Анализ полного сегмента для диаризации | Уже было | `diarization.rs` |
| `1cfccb9` | ASR | Замер компромиссов окна диаризации | Уже было (docs) | `docs/diarization-window-experiment.md` |
| `32adc6d` | Transcript | Имена спикеров в TXT/SRT/VTT | **Перенесено** | `export.rs` `labeled_text`, тест `renamed_speakers_are_exported_for_all_text_formats` |
| `32adc6d` | Audio | Дробное смещение дорожек при потоковом миксе | **Перенесено (баг)** | `pipeline.rs:728`, тест `streaming_mix_preserves_fractional_track_offset` |
| `32adc6d` | Library | Новые записи сверху списка | Уже было | `storage.rs` `place_new_recording_first` |
| `32adc6d` | Transcript | Изображения заметок отдельными файлами | **Перенесено** | `note_images.rs`, `images/<sha256>.<ext>` |
| `32adc6d` | Transcript | Вкладка заметок к записи | **Перенесено** | `+page.svelte` вкладка «Заметки», `load_comments`/`save_comments` |
| `32adc6d` | Transcript | Вставка изображений в редактор, рендер картинок | **Перенесено** | `MarkdownEditor.svelte` `addImageBlobHook`, `SummaryView.svelte`, `SummaryView.test.ts` |
| `e7825b2` | Audio | Таймстемпованные архивы `microphone-<метка>`, `tracks-<метка>.json` | **Перенесено** | `live.rs` `is_mixed_archive`/`read_track_manifest`/`mixed_archive_stem`, `queue.rs`, `lib.rs` `mixed_session_audio` |
| `e7825b2` | Library | Миграция старых `mixed.<ext>`/`tracks.json` | **Перенесено** | `storage.rs` `migrate_mixed_archives`, вызов в setup |
| `e7825b2` | Drive | Бэкап всей библиотеки: манифест v2, зеркальные папки, пропуск неизменённых файлов | **Перенесено** | `backup_files.rs`, `backup_blocks.rs`, `google_drive::upload_whole_library`, `lib.rs` `save_library_backup` |
| `e7825b2` | Drive | Проверяемое восстановление с отдельным подтверждением и откатом | **Перенесено** | `backup_files::restore`, `lib.rs` `apply_pending_library_restore`, тест `confirmed_library_restore_resumes_and_preserves_previous_library` |
| `e7825b2` | Drive | Панель прогресса и автобэкап в интерфейсе | **Перенесено (REFORGED)** | `src/lib/ui/LibraryBackupPanel.svelte` |
| `e13a30d` | Drive | Дозагрузка файлов > 8 МиБ, возобновление сессии | **Перенесено** | `google_drive.rs` `resume_large_upload`, `DRIVE_CHUNK_SIZE` |
| `30a432a` | Drive | Прототип блочного сравнения, совместимость с манифестом v1 | **Перенесено** | `backup_blocks.rs` (`store_library`, `stage_library_restore`), `restore_current_library` ветка v1 |
| `84b488b` | Docs | Документация v0.2.2 и приватность | Не применимо | Наши README/брендинг не меняем |
| `4482de2` | Release | Versioned bilingual release notes в workflow | Не применимо | Наш процесс релиза другой |
| `ab9b8f0` | — | Merge без уникальных изменений | Не применимо | — |

## Наша реализация сильнее

- **Копии отдельных записей** (снимок записи, неизменяемость, конфликтующие ревизии, outbox,
  разрешение конфликтов) — upstream v0.2.3 её удалил. Мы сохранили оба слоя: снимки записей и
  бэкап всей библиотеки.
- **OAuth на этапе сборки** (`VOXSTEN_GOOGLE_CLIENT_ID`), `secret_store` с тестовым keyring,
  запрет чтения живого профиля владельца — upstream хранит client_id в исходниках и читает
  `APPDATA` напрямую.
- **REFORGED** — все новые UI-возможности адаптированы под Editorial Workstation, старые модалки
  и визуальные паттерны upstream не возвращались.
- **Ядро:** `service.rs`, WAL, asset-protocol hardening, CUDA/DirectML, sidecar — не тронуты.

## Ограничения приёмки

- Дозагрузка и восстановление проверены на имитации Drive; живой аккаунт Google требует
  отдельного тестового окружения.
- Автоудаление старых объектов на Диске не реализовано осознанно (нужна политика хранения).
- Перенос Flutter → Tauri Android и консолидация ядра не выполнялись.

Атрибуция: код upstream используется под MIT, copyright kwexz сохранён; в перенесённых файлах
указано происхождение.

## Проверка (Windows x64, ZPK-I1)

| Проверка | Результат |
| --- | --- |
| `cargo check --lib` | exit 0 |
| `cargo test --lib` | **319 passed, 0 failed, 18 ignored** |
| `npm run check` | 0 errors, 0 warnings |
| `npx vitest run` | **123/123** |
| `npm run build` | ok |
| E2E-гейт `playwright.reforged.config.ts` | **12/12** (RU/EN × dark/light, 390px, настройки, плеер, экспорт) |
| Нативный запуск собранного `voxsten.exe` | WebView2 поднимается, БД создаётся в изолированном профиле |
| Нативная миграция архивов | `mixed.ogg` → `mixed-20240101-120000.ogg`, `tracks.json` → `tracks-20240101-120000.json`, пути в БД пересчитаны, дорожки не тронуты |
| Целостность данных | `backup_blocks` roundtrip, обнаружение повреждения, прерванное восстановление не меняет источник; `PRAGMA quick_check` в проверке копии |
| Обратная совместимость | старый base64 в саммари читается после переоткрытия; манифест v1 восстанавливается; старые архивы мигрируют идемпотентно |

### Ограничение предыдущей проверки E2E

Унаследованные от upstream веб-спеки (`tests/web/application.spec.ts`, `layout.spec.ts`,
`tree.spec.ts`, `transcript-actions.spec.ts`, `summary-settings-reload.spec.ts`) написаны под
DOM до REFORGED: ожидают единственный `header`, aria-label «Expand folder» и англоязычные
вкладки настроек. В предыдущем прогоне они дали 30/43; отдельно прогонялся
`playwright.reforged.config.ts`. Совпадение пяти старых файлов с upstream v0.2.3
объясняет несовпадение DOM, но не подтверждает работоспособность покрываемых
сценариев. Эти результаты нельзя использовать как основание для GO.
