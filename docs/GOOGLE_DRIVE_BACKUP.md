# Резервное копирование библиотеки в Google Drive

VØXSTEN хранит на Google Drive два независимых слоя, и они не мешают друг другу.

**Копии отдельных записей** (`Google Drive` → «Копии записей») — снимок одной записи:
метаданные, сегменты, спикеры, организация. Такие снимки неизменяемы, конфликтующие версии
сохраняются обе, а восстановление всегда создаёт отдельную локальную копию.

**Резервная копия всей библиотеки** (`Google Drive` → «Резервная копия библиотеки») — одна
актуальная копия всего рабочего каталога. После подключения Drive её можно обновлять вручную
кнопкой **«Сохранить сейчас»** или включить **«Автоматически»**.

## Что попадает в копию

Звук записей (`live/`), импортированные исходники (`imports/`), изображения заметок (`images/`),
согласованный снимок базы `gigaam.sqlite3` (записи, папки, сегменты, спикеры, саммари, заметки,
структура библиотеки). Не попадают: модели, токены, ключи, временные файлы и очередь копий
отдельных записей.

На Диске это обычные файлы в папках `live/`, `imports/` и `images/`. Файл по тому же пути
заменяется на месте; старые дубли и файлы, переименованные локально, автоматически не удаляются.

## Как экономятся трафик и время

Перед отправкой считается SHA-256 каждого файла. Файлы с совпадающими размером и хешем
пропускаются. Файлы больше 8 МиБ отправляются частями и после обрыва продолжаются с байта,
подтверждённого Диском; истёкшая сессия перезапускает только этот файл. Небольшие прерванные
загрузки начинаются заново. Манифест публикуется последним, поэтому прерванная копия не
становится «текущей».

## Восстановление

**«Восстановить всё»** сначала собирает и проверяет библиотеку в отдельном каталоге
(`library-backup/restores/…`): контрольные суммы файлов, `PRAGMA quick_check`, затем пересчёт
путей к звуку внутри копии базы. Текущая библиотека в этот момент не меняется. Замена выполняется
только после отдельного подтверждения и перезапуска приложения; прежние файлы сохраняются в
`library-backup/previous-…` для отката.

## Ограничения

- Это односторонняя копия, не двусторонняя синхронизация.
- Drive обновляет файлы по одному, поэтому прерванная копия может не пройти проверку
  восстановления до следующего успешного сохранения.
- Автоматическое удаление старых объектов на Диске не выполняется: для этого нужна отдельная
  политика хранения.
- Запись и сохранение никогда не зависят от Drive: без сети библиотека работает как обычно,
  копия ждёт следующей попытки.
- Дозагрузка проверена на имитации Drive; сквозная проверка на реальном аккаунте Google
  выполняется только при наличии отдельного тестового окружения.

---

# Library backup to Google Drive

VØXSTEN keeps two independent layers on Google Drive.

**Per-recording snapshots** (`Google Drive` → *Recording snapshots*) capture one recording:
metadata, segments, speakers and organisation. They are immutable, conflicting revisions are both
retained, and restoring always creates a separate local copy.

**Whole-library backup** (`Google Drive` → *Library backup*) is one current copy of the working
folder. Use **Save now** for a manual backup or enable **Automatic**.

## What is included

Recorded audio (`live/`), imported sources (`imports/`), note images (`images/`) and a consistent
snapshot of `gigaam.sqlite3` (recordings, folders, segments, speakers, summaries, notes, library
structure). Models, tokens, keys, temporary files and the per-recording upload queue are excluded.

On Drive these are ordinary files in `live/`, `imports/` and `images/`. A file at the same path is
replaced in place; old duplicates and files renamed locally are not deleted automatically.

## Saving traffic and time

Every file is hashed with SHA-256 before upload. Files whose size and hash already match are
skipped. Files larger than 8 MiB are sent in chunks and resume at the byte confirmed by Drive; an
expired session restarts that file only. Small interrupted uploads restart from the beginning. The
manifest is published last, so an interrupted backup never becomes the current one.

## Restore

**Restore everything** first assembles and verifies a library in a separate folder
(`library-backup/restores/…`): file checksums, `PRAGMA quick_check`, then audio paths are rebased
inside the restored database copy. The active library is untouched at this point. The switch happens
only after explicit confirmation and an app restart; previous files stay in `library-backup/previous-…`
for rollback.

## Limitations

- One-way backup, not two-way synchronisation.
- Drive updates files one at a time, so an interrupted backup may fail restore verification until
  the next successful save.
- Old Drive objects are never deleted automatically; that needs a separate retention policy.
- Recording and saving never depend on Drive: without a network the library works normally and the
  backup waits for the next attempt.
- Upload resume was verified against a simulated Drive endpoint; live Google account testing requires
  a separate test environment.
