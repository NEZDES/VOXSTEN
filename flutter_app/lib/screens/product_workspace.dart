import 'dart:async';

import 'package:flutter/material.dart';

import '../bridge/voxsten_models.dart';
import '../l10n/strings.dart';
import '../state/voxsten_controller.dart';
import '../theme/voxsten_tokens.dart';
import '../theme/vx_type.dart';
import '../widgets/vox_icons.dart';
import '../widgets/vox_primitives.dart';
import '../widgets/vx_kit.dart';
import 'capture_console.dart';

/// Shared page frame for product workspaces. Content stays left aligned and
/// readable while using the available desktop width instead of stretching
/// forms into a configuration editor.
class ProductPage extends StatelessWidget {
  const ProductPage({
    super.key,
    required this.title,
    required this.subtitle,
    required this.child,
    this.action,
    this.maxWidth = 1180,
  });

  final String title;
  final String subtitle;
  final Widget child;
  final Widget? action;
  final double maxWidth;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    return LayoutBuilder(
      builder: (context, constraints) {
        final compact = constraints.maxWidth < 600;
        final padding = compact ? 18.0 : 32.0;
        return SingleChildScrollView(
          padding: EdgeInsets.fromLTRB(padding, 26, padding, 40),
          child: Align(
            alignment: Alignment.topLeft,
            child: ConstrainedBox(
              constraints: BoxConstraints(maxWidth: maxWidth),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: <Widget>[
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: <Widget>[
                            Text(
                              title,
                              style: VxType.headline(
                                tokens,
                                size: compact ? 26 : 32,
                              ),
                            ),
                            const SizedBox(height: 8),
                            Text(
                              subtitle,
                              style: VxType.body(
                                tokens,
                                size: 13,
                                color: tokens.textMuted,
                              ),
                            ),
                          ],
                        ),
                      ),
                      if (action != null) ...<Widget>[
                        const SizedBox(width: 16),
                        action!,
                      ],
                    ],
                  ),
                  const SizedBox(height: 24),
                  child,
                ],
              ),
            ),
          ),
        );
      },
    );
  }
}

class ProductSection extends StatelessWidget {
  const ProductSection({
    super.key,
    required this.title,
    required this.children,
    this.subtitle,
    this.padding = 18,
  });

  final String title;
  final String? subtitle;
  final List<Widget> children;
  final double padding;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    return Container(
      width: double.infinity,
      padding: EdgeInsets.all(padding),
      decoration: BoxDecoration(
        color: tokens.surface2,
        border: Border.all(color: tokens.border),
        borderRadius: BorderRadius.circular(tokens.radiusMd),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Text(title, style: VxType.title(tokens, size: 15)),
          if (subtitle != null) ...<Widget>[
            const SizedBox(height: 5),
            Text(subtitle!, style: VxType.small(tokens)),
          ],
          const SizedBox(height: 16),
          ...children,
        ],
      ),
    );
  }
}

class ProductEmpty extends StatelessWidget {
  const ProductEmpty({
    super.key,
    required this.icon,
    required this.title,
    required this.body,
    this.action,
  });

  final VoxIconData icon;
  final String title;
  final String body;
  final Widget? action;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 44, horizontal: 20),
      child: Column(
        children: <Widget>[
          VoxIcon(icon, size: 32, color: tokens.accentText),
          const SizedBox(height: 16),
          Text(
            title,
            style: VxType.title(tokens, size: 17),
            textAlign: TextAlign.center,
          ),
          const SizedBox(height: 8),
          ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 480),
            child: Text(
              body,
              style: VxType.body(tokens, color: tokens.textMuted),
              textAlign: TextAlign.center,
            ),
          ),
          if (action != null) ...<Widget>[
            const SizedBox(height: 20),
            action!,
          ],
        ],
      ),
    );
  }
}

class RecordingScreen extends StatelessWidget {
  const RecordingScreen({
    super.key,
    required this.controller,
    this.onOpenSettings,
  });

  final VoxstenController controller;
  final void Function(SettingsSection? section)? onOpenSettings;

  @override
  Widget build(BuildContext context) {
    final active = controller.items.where((item) => item.status.isActive).length;
    return ProductPage(
      key: const ValueKey<String>('recording-screen'),
      title: controller.tr('Запись аудио', 'Audio recording'),
      subtitle: controller.tr(
        'Микрофон, системный звук и приложения — с уровнями, паузой и сохранением исходных дорожек.',
        'Microphone, system and application audio with meters, pause and source-track preservation.',
      ),
      child: LayoutBuilder(
        builder: (context, constraints) {
          final console = CaptureConsole(
            controller: controller,
            onOpenSettings: onOpenSettings,
          );
          final details = Column(
            children: <Widget>[
              ProductSection(
                title: controller.tr('Как сохраняется звук', 'How audio is preserved'),
                children: <Widget>[
                  Text(
                    controller.tr(
                      'При совместной записи микрофон и системный звук остаются раздельными дорожками. Для прослушивания создаётся смешанная версия; редактирование текста не изменяет аудио.',
                      'Combined recording keeps microphone and system audio on separate tracks. A mixed version is created for playback; transcript edits never alter source audio.',
                    ),
                    style: VxType.body(context.voxTokens, size: 13),
                  ),
                  const SizedBox(height: 12),
                  Text(
                    controller.tr(
                      'Частые параметры — источник, микрофон, усиление и формат — находятся прямо на панели записи.',
                      'Source, microphone, gain and format stay on the recording panel instead of a nested menu.',
                    ),
                    style: VxType.small(context.voxTokens),
                  ),
                ],
              ),
              const SizedBox(height: 12),
              ProductSection(
                title: controller.tr('Состояние', 'Current state'),
                children: <Widget>[
                  Wrap(
                    spacing: 8,
                    runSpacing: 8,
                    children: <Widget>[
                      VoxBadge(
                        label: controller.isRecording
                            ? controller.tr('Идёт запись', 'Recording')
                            : controller.tr('Готово к записи', 'Ready to record'),
                        tone: controller.isRecording
                            ? VoxBadgeTone.accent
                            : VoxBadgeTone.ok,
                      ),
                      VoxBadge(
                        label: controller.tr(
                          'Активных задач: $active',
                          'Active jobs: $active',
                        ),
                      ),
                    ],
                  ),
                  if (active > 0) ...<Widget>[
                    const SizedBox(height: 14),
                    VxButton.quiet(
                      label: controller.tr('Открыть очередь', 'Open processing queue'),
                      icon: VoxIconData.history,
                      onPressed: () => controller.navigateTo(PrimaryView.queue),
                    ),
                  ],
                ],
              ),
            ],
          );
          if (constraints.maxWidth >= 940) {
            return Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Expanded(flex: 7, child: console),
                const SizedBox(width: 20),
                Expanded(flex: 4, child: details),
              ],
            );
          }
          return Column(
            children: <Widget>[
              console,
              const SizedBox(height: 16),
              details,
            ],
          );
        },
      ),
    );
  }
}

class ImportScreen extends StatelessWidget {
  const ImportScreen({super.key, required this.controller});

  final VoxstenController controller;

  @override
  Widget build(BuildContext context) {
    final strings = VoxStrings.of(context);
    return ProductPage(
      key: const ValueKey<String>('import-screen'),
      title: controller.tr('Импорт аудио и видео', 'Import audio and video'),
      subtitle: controller.tr(
        'Добавьте существующий материал в локальную очередь распознавания. Исходные файлы не изменяются.',
        'Add existing media to the local transcription queue. Source files are never modified.',
      ),
      child: Column(
        children: <Widget>[
          ProductSection(
            title: controller.tr('Выбрать материал', 'Choose media'),
            subtitle: controller.tr(
              'Можно выбрать несколько файлов. Каждый появится в очереди отдельной задачей.',
              'Select multiple files; each becomes a separate queue job.',
            ),
            children: <Widget>[
              Wrap(
                spacing: 10,
                runSpacing: 10,
                children: <Widget>[
                  VxButton.primary(
                    key: const ValueKey<String>('import-pick-files'),
                    label: strings.consumerImport,
                    icon: VoxIconData.upload,
                    onPressed: () => unawaited(
                      controller.pickAndEnqueueMediaFiles(),
                    ),
                  ),
                  if (controller.canImportSharedAudio)
                    VxButton(
                      key: const ValueKey<String>('import-shared-audio'),
                      label: controller.tr(
                        'Переданное из другого приложения',
                        'Shared from another app',
                      ),
                      icon: VoxIconData.upload,
                      onPressed: () => unawaited(controller.importSharedAudio()),
                    ),
                  VxButton.quiet(
                    label: controller.tr('Открыть очередь', 'Open queue'),
                    icon: VoxIconData.history,
                    onPressed: () => controller.navigateTo(PrimaryView.queue),
                  ),
                ],
              ),
            ],
          ),
          const SizedBox(height: 14),
          ProductSection(
            title: controller.tr('Поддерживаемые контейнеры', 'Supported containers'),
            children: <Widget>[
              Wrap(
                spacing: 8,
                runSpacing: 8,
                children: const <Widget>[
                  VoxBadge(label: 'WAV'),
                  VoxBadge(label: 'MP3'),
                  VoxBadge(label: 'FLAC'),
                  VoxBadge(label: 'Ogg / Opus'),
                  VoxBadge(label: 'WebM'),
                  VoxBadge(label: 'MP4'),
                ],
              ),
              const SizedBox(height: 14),
              Text(
                controller.tr(
                  'Фактическая поддержка зависит от кодека внутри контейнера. Ошибка декодирования будет показана в задаче, без ложного успешного результата.',
                  'Actual support depends on the codec inside the container. Decode errors appear on the job rather than a false success state.',
                ),
                style: VxType.small(context.voxTokens),
              ),
            ],
          ),
        ],
      ),
    );
  }
}

class QueueScreen extends StatelessWidget {
  const QueueScreen({super.key, required this.controller});

  final VoxstenController controller;

  @override
  Widget build(BuildContext context) {
    final items = List<Transcription>.of(controller.items)
      ..sort((a, b) {
        if (a.status.isActive != b.status.isActive) {
          return a.status.isActive ? -1 : 1;
        }
        return b.createdMs.compareTo(a.createdMs);
      });
    final active = items.where((item) => item.status.isActive).length;
    return ProductPage(
      key: const ValueKey<String>('queue-screen'),
      title: controller.tr('Очередь обработки', 'Processing queue'),
      subtitle: controller.tr(
        '$active активных · ${items.length} всего. Запуск, отмена, повтор и открытие результата используют реальные команды backend.',
        '$active active · ${items.length} total. Start, cancel, retry and open use real backend commands.',
      ),
      action: VxIconAction(
        key: const ValueKey<String>('queue-refresh'),
        icon: VoxIconData.refresh,
        tooltip: controller.tr('Обновить очередь', 'Refresh queue'),
        onPressed: () => unawaited(controller.refreshHistory()),
      ),
      child: items.isEmpty
          ? ProductEmpty(
              icon: VoxIconData.waveform,
              title: controller.tr('Очередь пуста', 'The queue is empty'),
              body: controller.tr(
                'Запишите новый материал или импортируйте файлы для распознавания.',
                'Record something new or import media to transcribe it.',
              ),
              action: VxButton.primary(
                label: controller.tr('Импортировать файлы', 'Import files'),
                icon: VoxIconData.upload,
                onPressed: () => controller.navigateTo(PrimaryView.importMedia),
              ),
            )
          : Column(
              children: <Widget>[
                for (final item in items) ...<Widget>[
                  _QueueItem(controller: controller, item: item),
                  const SizedBox(height: 10),
                ],
              ],
            ),
    );
  }
}

class _QueueItem extends StatelessWidget {
  const _QueueItem({required this.controller, required this.item});

  final VoxstenController controller;
  final Transcription item;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final total = item.totalChunks ?? 0;
    final progress = total > 0
        ? (item.completedChunks / total).clamp(0.0, 1.0).toDouble()
        : null;
    final tone = switch (item.status) {
      TranscriptionStatus.completed => VoxBadgeTone.ok,
      TranscriptionStatus.failed => VoxBadgeTone.danger,
      TranscriptionStatus.cancelled => VoxBadgeTone.neutral,
      _ => VoxBadgeTone.warn,
    };
    return Container(
      padding: const EdgeInsets.all(16),
      decoration: BoxDecoration(
        color: tokens.surface2,
        border: Border.all(color: tokens.border),
        borderRadius: BorderRadius.circular(tokens.radiusMd),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              VoxIcon(
                item.kind == TranscriptionKind.live
                    ? VoxIconData.mic
                    : VoxIconData.fileAudio,
                size: 19,
                color: tokens.accentText,
              ),
              const SizedBox(width: 12),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(item.sourceFilename, style: VxType.title(tokens)),
                    const SizedBox(height: 5),
                    Text(
                      '${VoxStrings.formatTimecode(item.durationSeconds ?? 0)} · '
                      '${item.modelVersion ?? controller.tr('Модель не указана', 'Model not reported')}',
                      style: VxType.small(tokens),
                    ),
                  ],
                ),
              ),
              const SizedBox(width: 10),
              VoxBadge(label: strings.statusText(item.status.wire), tone: tone),
            ],
          ),
          if (item.status.isActive) ...<Widget>[
            const SizedBox(height: 14),
            VxProgressLine(
              key: ValueKey<String>('queue-progress-${item.id}'),
              value: progress,
            ),
            const SizedBox(height: 6),
            Text(
              total > 0
                  ? '${item.completedChunks} / $total'
                  : controller.tr('Подготовка…', 'Preparing…'),
              style: VxType.mono(tokens, size: 11),
            ),
          ],
          if (item.error != null && item.error!.isNotEmpty) ...<Widget>[
            const SizedBox(height: 12),
            VxNotice(tone: VxTone.danger, message: item.error!),
          ],
          const SizedBox(height: 14),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: <Widget>[
              if (item.status == TranscriptionStatus.queued ||
                  item.status == TranscriptionStatus.failed ||
                  item.status == TranscriptionStatus.cancelled ||
                  item.status == TranscriptionStatus.interrupted)
                VxButton(
                  key: ValueKey<String>('queue-start-${item.id}'),
                  label: item.status == TranscriptionStatus.queued
                      ? controller.tr('Запустить', 'Start')
                      : controller.tr('Повторить', 'Retry'),
                  icon: VoxIconData.play,
                  onPressed: () => unawaited(
                    controller.startOrRetryTranscription(item.id),
                  ),
                ),
              if (item.status.isActive)
                VxButton(
                  key: ValueKey<String>('queue-cancel-${item.id}'),
                  label: controller.tr('Отменить', 'Cancel'),
                  icon: VoxIconData.close,
                  kind: VxButtonKind.quiet,
                  onPressed: () => unawaited(
                    controller.cancelTranscriptionJob(item.id),
                  ),
                ),
              if (item.status == TranscriptionStatus.queued)
                VxButton.quiet(
                  key: ValueKey<String>('queue-remove-${item.id}'),
                  label: controller.tr('Убрать из очереди', 'Remove from queue'),
                  icon: VoxIconData.trash,
                  onPressed: () => unawaited(controller.removeQueuedItem(item.id)),
                ),
              if (item.status == TranscriptionStatus.completed)
                VxButton.primary(
                  key: ValueKey<String>('queue-open-${item.id}'),
                  label: controller.tr('Открыть текст', 'Open transcript'),
                  icon: VoxIconData.transcript,
                  onPressed: () => unawaited(controller.selectRecording(item.id)),
                ),
            ],
          ),
        ],
      ),
    );
  }
}
