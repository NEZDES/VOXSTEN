import 'dart:async';

import 'package:flutter/material.dart';

import '../bridge/voxsten_models.dart';
import '../l10n/strings.dart';
import '../state/voxsten_controller.dart';
import '../theme/vx_type.dart';
import '../widgets/vox_icons.dart';
import '../widgets/vox_primitives.dart';
import '../widgets/vx_kit.dart';
import 'product_workspace.dart';
import 'transcript_actions.dart';

class SpeakersScreen extends StatelessWidget {
  const SpeakersScreen({super.key, required this.controller});

  final VoxstenController controller;

  Future<void> _rename(
    BuildContext context,
    SourceTrack track,
    String oldName,
  ) async {
    final next = await showSpeakerRenameDialog(
      context,
      strings: VoxStrings.of(context),
      oldName: oldName,
    );
    if (next == null || next.trim() == oldName) return;
    await controller.renameSpeaker(
      track: track,
      oldName: oldName,
      newName: next.trim(),
    );
  }

  @override
  Widget build(BuildContext context) {
    final selected = controller.selectedTranscription;
    final identities = <String, List<TranscriptSegment>>{};
    for (final segment in controller.segments) {
      final name = segment.speakerId?.trim() ?? '';
      if (name.isEmpty) continue;
      final key = '${segment.sourceTrack.wire}:$name';
      identities.putIfAbsent(key, () => <TranscriptSegment>[]).add(segment);
    }
    return ProductPage(
      key: const ValueKey<String>('speakers-screen'),
      title: controller.tr('Спикеры', 'Speaker management'),
      subtitle: selected == null
          ? controller.tr(
              'Откройте расшифровку, чтобы увидеть и исправить метки говорящих.',
              'Open a transcript to review and correct speaker labels.',
            )
          : controller.tr(
              '${selected.sourceFilename}. Переименование применяется ко всем репликам этой дорожки через backend.',
              '${selected.sourceFilename}. Renaming updates every matching segment on this track through the backend.',
            ),
      child: selected == null
          ? ProductEmpty(
              icon: VoxIconData.diarize,
              title: controller.tr('Расшифровка не выбрана', 'No transcript selected'),
              body: controller.tr(
                'Выберите запись в библиотеке. Метки спикеров появятся после распознавания или диаризации.',
                'Choose a recording in the library. Speaker labels appear after transcription or diarization.',
              ),
              action: VxButton.primary(
                label: controller.tr('Открыть библиотеку', 'Open library'),
                icon: VoxIconData.history,
                onPressed: () => controller.navigateTo(PrimaryView.history),
              ),
            )
          : Column(
              children: <Widget>[
                if (identities.isEmpty)
                  ProductEmpty(
                    icon: VoxIconData.diarize,
                    title: controller.tr('Меток спикеров пока нет', 'No speaker labels yet'),
                    body: controller.tr(
                      'Запустите диаризацию в рабочей области расшифровки или назначьте имена при редактировании реплик.',
                      'Run diarization in the transcript workspace or assign names while editing segments.',
                    ),
                    action: VxButton(
                      label: controller.tr('Открыть расшифровку', 'Open transcript'),
                      icon: VoxIconData.transcript,
                      onPressed: () => controller.navigateTo(PrimaryView.history),
                    ),
                  )
                else
                  for (final entry in identities.entries) ...<Widget>[
                    _SpeakerCard(
                      controller: controller,
                      identity: entry.key,
                      segments: entry.value,
                      onRename: () => unawaited(
                        _rename(
                          context,
                          entry.value.first.sourceTrack,
                          entry.value.first.speakerId!,
                        ),
                      ),
                    ),
                    const SizedBox(height: 10),
                  ],
                const SizedBox(height: 16),
                Align(
                  alignment: Alignment.centerLeft,
                  child: VxButton.quiet(
                    label: controller.tr('Вернуться к расшифровке', 'Back to transcript'),
                    icon: VoxIconData.transcript,
                    onPressed: () => controller.navigateTo(PrimaryView.history),
                  ),
                ),
              ],
            ),
    );
  }
}

class _SpeakerCard extends StatelessWidget {
  const _SpeakerCard({
    required this.controller,
    required this.identity,
    required this.segments,
    required this.onRename,
  });

  final VoxstenController controller;
  final String identity;
  final List<TranscriptSegment> segments;
  final VoidCallback onRename;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final first = segments.first;
    final name = first.speakerId!;
    final track = switch (first.sourceTrack) {
      SourceTrack.microphone => controller.tr('Микрофон', 'Microphone'),
      SourceTrack.system => controller.tr('Системный звук', 'System audio'),
      _ => controller.tr('Файл', 'File'),
    };
    final duration = segments.fold<double>(
      0,
      (sum, segment) => sum + (segment.endSeconds - segment.startSeconds).clamp(0, 86400),
    );
    return Container(
      padding: const EdgeInsets.all(16),
      decoration: BoxDecoration(
        color: tokens.surface2,
        border: Border.all(color: tokens.border),
        borderRadius: BorderRadius.circular(tokens.radiusMd),
      ),
      child: Row(
        children: <Widget>[
          Container(
            width: 42,
            height: 42,
            alignment: Alignment.center,
            decoration: BoxDecoration(
              color: tokens.accentWash,
              borderRadius: BorderRadius.circular(21),
            ),
            child: Text(
              name.characters.first.toUpperCase(),
              style: VxType.headline(tokens, size: 19, color: tokens.accentText),
            ),
          ),
          const SizedBox(width: 14),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Text(name, style: VxType.title(tokens, size: 16)),
                const SizedBox(height: 4),
                Text(
                  '$track · ${segments.length} ${controller.tr('реплик', 'segments')} · '
                  '${VoxStrings.formatTimecode(duration)}',
                  style: VxType.small(tokens),
                ),
              ],
            ),
          ),
          const SizedBox(width: 12),
          VxButton.quiet(
            key: ValueKey<String>('speaker-rename-$identity'),
            label: controller.tr('Переименовать', 'Rename'),
            icon: VoxIconData.tune,
            onPressed: onRename,
          ),
        ],
      ),
    );
  }
}
