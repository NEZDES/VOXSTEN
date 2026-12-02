# Changelog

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

Verification for this release is local only: `npm run check`, `npm run test` (120 tests),
`npm run build`, the browser UI suite, and a native Windows run with real ASR on an isolated
profile. No release assets were published.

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
