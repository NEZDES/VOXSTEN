import 'dart:async';

import 'package:flutter/material.dart';

import '../bridge/voxsten_models.dart';
import '../l10n/strings.dart';
import '../state/transcript_helpers.dart';
import '../state/voxsten_controller.dart';
import '../theme/voxsten_tokens.dart';
import '../theme/vx_type.dart';
import '../widgets/vox_icons.dart';
import '../widgets/vx_kit.dart';

/// One readable passage of the transcript: either a sentence/utterance group
/// (phrase view) or a single segment (segment view).
class TranscriptPassage {
  const TranscriptPassage({
    required this.key,
    required this.leadSegment,
    required this.text,
    required this.group,
  });

  final String key;
  final TranscriptSegment leadSegment;
  final String text;
  final List<SegmentFragment>? group;

  int get index => leadSegment.index;
}

/// Builds the visible [TranscriptPassage] list for the controller's current
/// mode, mirroring `groupSentenceSegments` for the phrase view.
List<TranscriptPassage> buildTranscriptPassages(VoxstenController controller) {
  if (controller.sentenceView) {
    final groups = groupSentenceSegments(controller.segments);
    return <TranscriptPassage>[
      for (var i = 0; i < groups.length; i++)
        TranscriptPassage(
          key: 'group-$i-${groups[i].first.key}',
          leadSegment: groups[i].first.segment,
          text: groups[i].map((f) => f.text).join(' '),
          group: groups[i],
        ),
    ];
  }
  final segments = controller.segments;
  return <TranscriptPassage>[
    for (var i = 0; i < segments.length; i++)
      TranscriptPassage(
        key: 'segment-$i-${segments[i].id}',
        leadSegment: segments[i],
        text: segments[i].text,
        group: null,
      ),
  ];
}

/// Passage indices whose text contains [query] (case-insensitive).
List<int> matchPassageIndices(List<TranscriptPassage> passages, String query) {
  final lower = query.trim().toLowerCase();
  if (lower.isEmpty) {
    return const <int>[];
  }
  return <int>[
    for (var i = 0; i < passages.length; i++)
      if (passages[i].text.toLowerCase().contains(lower)) i,
  ];
}

/// Wraps each occurrence of [query] in [text] with [highlight].
TextSpan highlightMatches(
  String text,
  String query, {
  required TextStyle base,
  required TextStyle highlight,
}) {
  final needle = query.trim().toLowerCase();
  if (needle.isEmpty) {
    return TextSpan(text: text, style: base);
  }
  final lower = text.toLowerCase();
  final spans = <TextSpan>[];
  var cursor = 0;
  while (cursor < text.length) {
    final hit = lower.indexOf(needle, cursor);
    if (hit < 0) {
      spans.add(TextSpan(text: text.substring(cursor), style: base));
      break;
    }
    if (hit > cursor) {
      spans.add(TextSpan(text: text.substring(cursor, hit), style: base));
    }
    spans.add(
      TextSpan(
        text: text.substring(hit, hit + needle.length),
        style: highlight,
      ),
    );
    cursor = hit + needle.length;
  }
  return TextSpan(style: base, children: spans);
}

/// Speaker / source-track label for a segment (falls back to track name).
String speakerDisplayLabel(TranscriptSegment segment, VoxStrings strings) {
  final speaker = segment.speakerId?.trim() ?? '';
  if (speaker.isNotEmpty) {
    return speaker;
  }
  if (segment.sourceTrack == SourceTrack.microphone) {
    return strings.trackMicrophone;
  }
  if (segment.sourceTrack == SourceTrack.system) {
    return strings.trackSystem;
  }
  return strings.trackFile;
}

/// Editable identity of a speaker: the (source track, name) pair the backend
/// renames together.
class SpeakerIdentity {
  const SpeakerIdentity({required this.track, required this.name});

  final SourceTrack track;
  final String name;

  static String? of(TranscriptSegment segment) {
    final name = segment.speakerId?.trim() ?? '';
    if (name.isEmpty) {
      return null;
    }
    return '${segment.sourceTrack.wire}:$name';
  }
}

/// Speaker count dialog: `Auto-detect` or an explicit 1..12.
Future<int?> showSpeakerCountDialog(
  BuildContext context, {
  required VoxStrings strings,
  required String title,
  String? subtitle,
  String confirmLabel = '',
  bool confirmBusy = false,
}) async {
  const autoValue = 'auto';
  var chosen = autoValue;
  final result = await VxDialog.show<String>(
    context: context,
    title: title,
    builder: (dialogContext) => StatefulBuilder(
      builder: (dialogContext, setDialogState) {
        final tokens = dialogContext.voxTokens;
        return Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            if (subtitle != null && subtitle.isNotEmpty) ...<Widget>[
              Text(subtitle, style: VxType.small(tokens)),
              const SizedBox(height: 14),
            ],
            Text(strings.diarizeSpeakerCountLabel, style: VxType.small(tokens)),
            const SizedBox(height: 8),
            Wrap(
              spacing: 8,
              runSpacing: 8,
              children: <Widget>[
                VxChoice<String>(
                  keyPrefix: 'diarize-count',
                  value: chosen,
                  onChanged: (v) => setDialogState(() => chosen = v),
                  options: <VxOption<String>>[
                    VxOption<String>(
                      autoValue,
                      strings.diarizeSpeakerCountAuto,
                    ),
                    for (var n = 1; n <= 12; n++) VxOption<String>('$n', '$n'),
                  ],
                ),
              ],
            ),
          ],
        );
      },
    ),
    actions: (dialogContext) => <Widget>[
      VxButton.quiet(
        label: strings.actionCancel,
        onPressed: () => Navigator.of(dialogContext).pop(),
      ),
      VxButton.primary(
        icon: VoxIconData.diarize,
        label: confirmLabel.isEmpty ? strings.diarizeRunAction : confirmLabel,
        onPressed: confirmBusy
            ? null
            : () => Navigator.of(dialogContext).pop(chosen),
      ),
    ],
  );
  if (result == null || result == autoValue) {
    return null;
  }
  return int.tryParse(result);
}

/// Asks for a new speaker name. Returns `null` when cancelled; an empty
/// string means "clear the label".
Future<String?> showSpeakerRenameDialog(
  BuildContext context, {
  required VoxStrings strings,
  required String oldName,
}) async {
  final editor = TextEditingController(text: oldName);
  editor.selection = TextSelection(baseOffset: 0, extentOffset: oldName.length);
  final next = await VxDialog.show<String>(
    context: context,
    title: strings.speakerRenameTitle,
    builder: (dialogContext) => Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        Text(
          strings.speakerOldNameLabel,
          style: VxType.small(context.voxTokens),
        ),
        const SizedBox(height: 4),
        Text(oldName, style: VxType.body(context.voxTokens)),
        const SizedBox(height: 14),
        VxTextField(
          key: const ValueKey<String>('speaker-rename-field'),
          controller: editor,
          label: strings.speakerNewNameLabel,
          autofocus: true,
          onSubmitted: (value) => Navigator.of(dialogContext).pop(value),
        ),
      ],
    ),
    actions: (dialogContext) => <Widget>[
      VxButton.quiet(
        label: strings.actionCancel,
        onPressed: () => Navigator.of(dialogContext).pop(),
      ),
      VxButton.primary(
        key: const ValueKey<String>('speaker-rename-save'),
        icon: VoxIconData.check,
        label: strings.actionSave,
        onPressed: () => Navigator.of(dialogContext).pop(editor.text),
      ),
    ],
  );
  editor.dispose();
  return next;
}

/// Secondary technical details: processing telemetry, reveal-in-explorer and
/// "retry on GPU" — everything that must not crowd the editorial header.
Future<void> showTranscriptDetailsDialog(
  BuildContext context, {
  required VoxstenController controller,
  required Transcription selected,
  required VoxStrings strings,
  Future<void> Function()? onDiarizeWithCount,
}) async {
  final tokenStore = context.voxTokens;
  final tel = controller.selectedTelemetry;
  final audioPath = selected.audioPath ?? controller.activeAudioPath ?? '';
  final filePath = selected.kind == TranscriptionKind.live
      ? (audioPath.isNotEmpty ? audioPath : selected.sourcePath)
      : (selected.sourcePath.isNotEmpty ? selected.sourcePath : audioPath);
  final tr = controller.tr;
  var showManualAction = false;
  if (!selected.status.isActive && tel == null) {
    showManualAction = true;
  }

  Widget kv(String label, String value, {bool mono = false}) => Padding(
    padding: const EdgeInsets.only(bottom: 8),
    child: Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        SizedBox(
          width: 130,
          child: Text(
            label,
            style: VxType.small(tokenStore, color: tokenStore.textMuted),
          ),
        ),
        Expanded(
          child: Text(
            value,
            style: mono
                ? VxType.mono(tokenStore, size: 11.5)
                : VxType.body(tokenStore, size: 13),
          ),
        ),
      ],
    ),
  );

  await VxDialog.show<void>(
    context: context,
    maxWidth: 560,
    title: tr('Информация об обработке', 'Processing information'),
    builder: (dialogContext) {
      // Re-render the dialog body live while diarization runs.
      return ListenableBuilder(
        listenable: controller,
        builder: (dialogContext, _) {
          final current =
              controller.items.where((e) => e.id == selected.id).firstOrNull ??
              selected;
          final details = <Widget>[
            if (current.modelVersion.isNotEmpty)
              kv(tr('Модель', 'Model'), current.modelVersion, mono: true),
            if (current.status.wire.isNotEmpty)
              kv(
                tr('Состояние', 'Status'),
                strings.statusText(current.status.wire),
              ),
            if (current.durationSeconds != null)
              kv(
                tr('Длительность', 'Duration'),
                VoxStrings.formatTimecode(current.durationSeconds!),
                mono: true,
              ),
            if (current.totalChunks != null && current.totalChunks! > 0)
              kv(
                tr('Чанки', 'Chunks'),
                '${current.completedChunks}/${current.totalChunks}',
                mono: true,
              ),
            if (filePath.isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(bottom: 8),
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    SizedBox(
                      width: 130,
                      child: Text(
                        tr('Файл', 'File'),
                        style: VxType.small(
                          tokenStore,
                          color: tokenStore.textMuted,
                        ),
                      ),
                    ),
                    Expanded(
                      child: VxPressable(
                        semanticLabel: strings.transcriptRevealAction,
                        tooltip: strings.transcriptRevealAction,
                        onTap: () => unawaited(controller.revealPath(filePath)),
                        builder: (context, state) => Text(
                          filePath,
                          style: VxType.mono(
                            tokenStore,
                            size: 11.5,
                            color: state.hovered
                                ? tokenStore.accentText
                                : tokenStore.text,
                          ),
                        ),
                      ),
                    ),
                    VxIconAction(
                      key: const ValueKey<String>('transcript-reveal'),
                      icon: VoxIconData.folderReveal,
                      tooltip: strings.transcriptRevealAction,
                      onPressed: () =>
                          unawaited(controller.revealPath(filePath)),
                    ),
                  ],
                ),
              ),
            if (controller.selectedTelemetry != null) ...[
              const Padding(
                padding: EdgeInsets.symmetric(vertical: 6),
                child: VxRule(),
              ),
              kv(
                tr('Движок', 'Engine'),
                '${controller.selectedTelemetry!.provider} · '
                '${controller.selectedTelemetry!.deviceName}',
              ),
              kv(
                tr('Точность', 'Precision'),
                controller.selectedTelemetry!.precision,
                mono: true,
              ),
              kv(
                tr('Время', 'Timing'),
                '${tr('загрузка', 'load')} '
                '${controller.selectedTelemetry!.coldLoadMs} ms · '
                '${tr('обработка', 'process')} '
                '${controller.selectedTelemetry!.processMs} ms · '
                'RTF ${controller.selectedTelemetry!.rtf.toStringAsFixed(3)}',
                mono: true,
              ),
              if (controller.selectedTelemetry!.peakVramMb != null)
                kv(
                  'VRAM',
                  '${controller.selectedTelemetry!.peakVramMb} MB',
                  mono: true,
                ),
              kv(
                'GPU/CPU',
                '${controller.selectedTelemetry!.gpuNodes}/'
                    '${controller.selectedTelemetry!.cpuNodes}',
                mono: true,
              ),
              if (controller.selectedTelemetry!.fallbackReason?.isNotEmpty ==
                  true)
                VxNotice(
                  message: controller.selectedTelemetry!.fallbackReason!,
                  tone: VxTone.warn,
                  actionLabel: tr('Повторить на GPU', 'Retry on GPU'),
                  onAction: () => unawaited(controller.retryGpuFromFallback()),
                ),
            ] else if (!current.status.isActive && showManualAction)
              Text(
                tr(
                  'Технические данные появятся после обработки.',
                  'Technical details appear after processing.',
                ),
                style: VxType.small(tokenStore, color: tokenStore.textMuted),
              ),
            if (controller.diarizationBusy) ...[
              const SizedBox(height: 10),
              const VxProgressLine(),
            ],
            const SizedBox(height: 6),
            if (!current.status.isActive && onDiarizeWithCount != null)
              VxButton.quiet(
                key: const ValueKey<String>('transcript-diarize-counted'),
                icon: VoxIconData.diarize,
                label: tr(
                  'Диаризация с числом спикеров…',
                  'Diarize with speaker count…',
                ),
                onPressed: controller.diarizationBusy
                    ? null
                    : () {
                        Navigator.of(dialogContext).pop();
                        unawaited(onDiarizeWithCount());
                      },
              ),
          ];
          return Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: details,
          );
        },
      );
    },
    actions: (dialogContext) => <Widget>[
      VxButton.quiet(
        label: strings.actionClose,
        onPressed: () => Navigator.of(dialogContext).pop(),
      ),
    ],
  );
}

/// Call-map row filter for the transcript navigation rail
/// ("Карта созвона" / "Call map"): every marker or only decision-like rows.
const String callMapFilterAll = 'all';
const String callMapFilterKey = 'key';

/// Reads a stored filter value injected by the host; unknown means [callMapFilterAll].
String normalizeCallMapFilter(String? raw) =>
    raw == callMapFilterKey ? callMapFilterKey : callMapFilterAll;

/// Per-minute navigation markers for the call map, reusing the base helper.
List<TranscriptSegment> callMapMarkers(List<TranscriptSegment> segments) =>
    buildTimelineMarkers(segments);

/// Applies the call-map filter to the available markers.
List<TranscriptSegment> filterCallMapMarkers(
  List<TranscriptSegment> markers,
  String filter,
) {
  if (normalizeCallMapFilter(filter) == callMapFilterAll) {
    return markers;
  }
  return markers.where(isDecisionSegment).toList();
}

/// Passage index containing [segmentId] in the current phrase/segment mode,
/// `-1` when absent.
int callMapTargetIndex(List<TranscriptPassage> passages, String segmentId) {
  for (var i = 0; i < passages.length; i++) {
    final group = passages[i].group;
    if (group == null) {
      if (passages[i].leadSegment.id == segmentId) {
        return i;
      }
      continue;
    }
    if (group.any((f) => f.segment.id == segmentId)) {
      return i;
    }
  }
  return -1;
}

/// Summary prompt choice for the Summary tab: built-in preset or the user's
/// custom prompt stored in UI preferences.
///
/// Returns the newly selected preset id, or `null` when the custom prompt
/// editor was opened (nothing to set here).
Future<String?> showSummaryPromptSheet(
  BuildContext context, {
  required VoxstenController controller,
  required VoxStrings strings,
}) async {
  final tr = controller.tr;
  final tokens = context.voxTokens;
  final current = controller.summarySettings.promptPreset;
  final selected = await VxDialog.show<String>(
    context: context,
    maxWidth: 560,
    title: tr('Промпт для краткого содержания', 'Summary prompt'),
    builder: (dialogContext) => Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        for (final preset in kSummaryPresets)
          VxPressable(
            key: ValueKey<String>('summary-prompt-${preset.id}'),
            semanticLabel: tr(preset.ru, preset.en),
            tooltip: tr(preset.ru, preset.en),
            onTap: () => Navigator.of(dialogContext).pop(preset.id),
            builder: (context, state) => Container(
              margin: const EdgeInsets.only(bottom: 4),
              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
              decoration: BoxDecoration(
                color: state.hovered ? tokens.surface2 : Colors.transparent,
                borderRadius: BorderRadius.circular(8),
                border: Border.all(
                  color: preset.id == current
                      ? tokens.accentText
                      : tokens.border,
                ),
              ),
              child: Row(
                children: <Widget>[
                  Expanded(
                    child: Text(
                      tr(preset.ru, preset.en),
                      style: VxType.body(tokens, size: 13),
                    ),
                  ),
                  if (preset.id == current)
                    VoxIcon(
                      VoxIconData.check,
                      size: 14,
                      color: tokens.accentText,
                    ),
                ],
              ),
            ),
          ),
        const SizedBox(height: 6),
        Text(
          tr(
            'При ручном создании сводки отправку текста во внешний сервис '
                'нужно подтвердить.',
            'When you request a summary, sending transcript text to an '
                'external service requires confirmation.',
          ),
          style: VxType.small(tokens, color: tokens.textMuted),
        ),
      ],
    ),
    actions: (dialogContext) => <Widget>[
      VxButton.quiet(
        label: strings.actionCancel,
        onPressed: () => Navigator.of(dialogContext).pop(),
      ),
    ],
  );
  if (!context.mounted || selected == null) {
    return null;
  }
  if (selected == 'custom') {
    final saved = await showCustomSummaryPromptDialog(
      context,
      controller: controller,
      strings: strings,
    );
    if (!saved) return null;
  }
  return selected;
}

/// Edits the custom summary prompt through [VoxstenController.setCustomSummaryPrompt].
Future<bool> showCustomSummaryPromptDialog(
  BuildContext context, {
  required VoxstenController controller,
  required VoxStrings strings,
}) async {
  final tr = controller.tr;
  final editor = TextEditingController(text: controller.uiPrefs.summaryPrompt);
  try {
    final result = await VxDialog.show<String>(
      context: context,
      maxWidth: 560,
      title: tr('Свой промпт', 'Custom prompt'),
      builder: (dialogContext) => VxTextField(
        key: const ValueKey<String>('summary-prompt-custom-field'),
        controller: editor,
        minLines: 4,
        maxLines: 8,
        autofocus: true,
        hint: tr(
          'Например: выдели решения, договорённости и задачи с владельцами.',
          'For example: list decisions, agreements and tasks with owners.',
        ),
      ),
      actions: (dialogContext) => <Widget>[
        VxButton.quiet(
          label: strings.actionCancel,
          onPressed: () => Navigator.of(dialogContext).pop(),
        ),
        VxButton.primary(
          key: const ValueKey<String>('summary-prompt-custom-save'),
          label: strings.actionSave,
          icon: VoxIconData.check,
          onPressed: () => Navigator.of(dialogContext).pop(editor.text.trim()),
        ),
      ],
    );
    if (result == null || !context.mounted) return false;
    controller.setCustomSummaryPrompt(result);
    return true;
  } finally {
    editor.dispose();
  }
}

/// True when re-transcription of [selected] replaces existing recognized text
/// (`retry_transcription` runs then the job is started again).
bool repeatTranscriptionOverwrites(Transcription selected) =>
    !selected.status.isActive && selected.status != TranscriptionStatus.queued;

/// Confirms a repeat transcription; text is replaced for completed, failed and
/// interrupted recordings, and the dialog never enables it while active.
Future<bool> confirmRepeatTranscription(
  BuildContext context, {
  required Transcription selected,
  required VoxstenController controller,
  required VoxStrings strings,
}) async {
  final tr = controller.tr;
  final confirmed = await VxDialog.show<bool>(
    context: context,
    title: tr('Повторить распознавание?', 'Repeat transcription?'),
    builder: (dialogContext) => Text(
      repeatTranscriptionOverwrites(selected)
          ? tr(
              'Текущая расшифровка и правки будут удалены перед повторной обработкой. '
                  'Исходное аудио сохранится.',
              'The current transcript and edits will be cleared before reprocessing. '
                  'The original audio will be kept.',
            )
          : tr(
              'Запись будет добавлена в очередь на распознавание.',
              'The recording will be queued for transcription.',
            ),
      style: VxType.body(context.voxTokens),
    ),
    actions: (dialogContext) => <Widget>[
      VxButton.quiet(
        label: strings.actionCancel,
        onPressed: () => Navigator.of(dialogContext).pop(false),
      ),
      VxButton.primary(
        key: const ValueKey<String>('transcript-repeat-confirm'),
        label: strings.actionRetry,
        icon: VoxIconData.refresh,
        onPressed: () => Navigator.of(dialogContext).pop(true),
      ),
    ],
  );
  return confirmed == true;
}
