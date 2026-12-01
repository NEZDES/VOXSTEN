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
import 'home_screen.dart';
import 'transcript_actions.dart';

/// Editorial transcript, playback, correction, and non-destructive revisions.
class TranscriptWorkspace extends StatefulWidget {
  const TranscriptWorkspace({
    super.key,
    required this.controller,
    this.onOpenSettings,
  });

  final VoxstenController controller;
  final void Function(SettingsSection? section)? onOpenSettings;

  @override
  State<TranscriptWorkspace> createState() => _TranscriptWorkspaceState();
}

class _TranscriptWorkspaceState extends State<TranscriptWorkspace> {
  final TextEditingController _segmentEditor = TextEditingController();
  final TextEditingController _findController = TextEditingController();
  final ScrollController _scrollController = ScrollController();
  String? _editingSegmentId;
  String? _editingGroupKey;
  double? _seekPosition;

  bool _findOpen = false;

  String _findQuery = '';
  int _matchCursor = 0;

  VoxstenController get _controller => widget.controller;

  @override
  void dispose() {
    _segmentEditor.dispose();
    _findController.dispose();
    _scrollController.dispose();
    super.dispose();
  }

  void _beginEdit(TranscriptSegment segment) {
    setState(() {
      _editingSegmentId = segment.id;
      _editingGroupKey = null;
      _segmentEditor.text = segment.text;
      _segmentEditor.selection = TextSelection.collapsed(
        offset: _segmentEditor.text.length,
      );
    });
  }

  void _beginGroupEdit(TranscriptPassage passage) {
    setState(() {
      _editingSegmentId = null;
      _editingGroupKey = passage.key;
      _segmentEditor.text = passage.text;
      _segmentEditor.selection = TextSelection.collapsed(
        offset: _segmentEditor.text.length,
      );
    });
  }

  Future<void> _saveEdit(TranscriptSegment segment) async {
    await _controller.updateSingleSegmentText(segment, _segmentEditor.text);
    if (mounted) setState(() => _editingSegmentId = null);
  }

  Future<void> _saveGroupEdit(TranscriptPassage passage) async {
    final group = passage.group;
    if (group == null) return;
    await _controller.updateGroupSegmentText(group, _segmentEditor.text);
    if (mounted) setState(() => _editingGroupKey = null);
  }

  void _openSettings([SettingsSection? section]) {
    final callback = widget.onOpenSettings;
    if (callback != null) {
      callback(section);
    } else {
      _controller.openSettings(section);
    }
  }

  Future<void> _rename(Transcription selected) async {
    final strings = VoxStrings.of(context);
    final editor = TextEditingController(text: selected.sourceFilename);
    final next = await VxDialog.show<String>(
      context: context,
      title: strings.transcriptRenameAction,
      builder: (dialogContext) => VxTextField(
        controller: editor,
        autofocus: true,
        onSubmitted: (value) => Navigator.of(dialogContext).pop(value),
      ),
      actions: (dialogContext) => <Widget>[
        VxButton.quiet(
          label: strings.actionCancel,
          onPressed: () => Navigator.of(dialogContext).pop(),
        ),
        VxButton.primary(
          label: strings.actionSave,
          onPressed: () => Navigator.of(dialogContext).pop(editor.text),
        ),
      ],
    );
    editor.dispose();
    if (next != null) await _controller.renameRecording(selected.id, next);
  }

  Future<void> _renameSpeaker(TranscriptSegment segment) async {
    final identity = SpeakerIdentity.of(segment);
    if (identity == null) {
      return;
    }
    final strings = VoxStrings.of(context);
    if (!mounted) {
      return;
    }
    final next = await showSpeakerRenameDialog(
      context,
      strings: strings,
      oldName: segment.speakerId!.trim(),
    );
    if (next == null) {
      return;
    }
    final trimmed = next.trim();
    if (trimmed == segment.speakerId!.trim()) {
      return;
    }
    await _controller.renameSpeaker(
      track: segment.sourceTrack,
      oldName: segment.speakerId,
      newName: trimmed,
    );
  }

  Future<void> _diarize(Transcription selected) async {
    final strings = VoxStrings.of(context);
    if (!mounted) {
      return;
    }
    final hasSegments = _controller.segments.isNotEmpty;
    final count = await showSpeakerCountDialog(
      context,
      strings: strings,
      title: strings.diarizeTitle,
      subtitle: strings.diarizeSubtitle,
      confirmLabel: hasSegments
          ? strings.diarizeRunAction
          : _controller.tr('Распознать', 'Transcribe'),
      confirmBusy: _controller.diarizationBusy,
    );
    await _controller.runDiarization(id: selected.id, speakerCount: count);
  }

  Future<void> _openDetails(Transcription selected) async {
    final strings = VoxStrings.of(context);
    if (!mounted) {
      return;
    }
    await showTranscriptDetailsDialog(
      context,
      controller: _controller,
      selected: selected,
      strings: strings,
      onDiarizeWithCount: _controller.segments.isEmpty
          ? null
          : () => _diarize(selected),
    );
  }

  void _setFindQuery(String value) {
    setState(() {
      _findQuery = value;
      _matchCursor = 0;
    });
  }

  void _closeFind() {
    setState(() {
      _findOpen = false;
      _findQuery = '';
      _matchCursor = 0;
      _findController.clear();
    });
  }

  void _jumpToMatch(
    List<int> matches,
    List<TranscriptPassage> passages,
    int step,
  ) {
    if (matches.isEmpty) {
      return;
    }
    setState(() {
      _matchCursor = (_matchCursor + step) % matches.length;
      if (_matchCursor < 0) {
        _matchCursor += matches.length;
      }
    });
    _scrollToPassage(matches[_matchCursor], passages.length);
  }

  void _scrollToPassage(int index, int total) {
    if (!_scrollController.hasClients || total <= 0) {
      return;
    }
    final position = _scrollController.position;
    final maxExtent = position.maxScrollExtent;
    final estimated = ((index + 1) / total) * maxExtent;
    _scrollController.animateTo(
      estimated.clamp(0.0, maxExtent).toDouble(),
      duration: VoxstenTokens.motionDurationOf(context),
      curve: Curves.easeOutCubic,
    );
  }

  Future<bool> _confirmOutbound() async {
    if (_controller.summarySettings.source != 'api') return true;
    final strings = VoxStrings.of(context);
    final endpoint = _controller.summarySettings.endpoint;
    final confirmed = await VxDialog.show<bool>(
      context: context,
      title: _controller.tr(
        'Отправить текст на внешний API?',
        'Send transcript to an external API?',
      ),
      builder: (dialogContext) => Text(
        _controller.tr(
          'Расшифровка и промпт будут отправлены по сети на $endpoint. Продолжить только с вашего разрешения.',
          'The transcript and prompt will be sent over the network to $endpoint. Continue only with your permission.',
        ),
        style: VxType.body(context.voxTokens),
      ),
      actions: (dialogContext) => <Widget>[
        VxButton.quiet(
          label: strings.actionCancel,
          onPressed: () => Navigator.of(dialogContext).pop(false),
        ),
        VxButton.primary(
          label: strings.actionConfirm,
          icon: VoxIconData.check,
          onPressed: () => Navigator.of(dialogContext).pop(true),
        ),
      ],
    );
    return confirmed == true;
  }

  Future<void> _runSummary() async {
    if (await _confirmOutbound()) await _controller.runSummarize();
  }

  Future<void> _runProofread() async {
    if (await _confirmOutbound()) await _controller.runProofread();
  }

  Future<void> _clearTranscript() async {
    final strings = VoxStrings.of(context);
    final confirmed = await VxDialog.show<bool>(
      context: context,
      title: strings.transcriptClearAction,
      builder: (dialogContext) => Text(
        _controller.tr(
          'Распознанный текст будет удалён. Исходное аудио останется в библиотеке.',
          'The recognized text will be cleared. The original audio stays in your library.',
        ),
        style: VxType.body(context.voxTokens),
      ),
      actions: (dialogContext) => <Widget>[
        VxButton.quiet(
          label: strings.actionCancel,
          onPressed: () => Navigator.of(dialogContext).pop(false),
        ),
        VxButton.danger(
          label: strings.transcriptClearAction,
          icon: VoxIconData.trash,
          onPressed: () => Navigator.of(dialogContext).pop(true),
        ),
      ],
    );
    if (confirmed == true) await _controller.clearCurrentTranscript();
  }

  String _summaryPromptLabel() {
    final current = _controller.summarySettings.promptPreset;
    final preset = kSummaryPresets.where((p) => p.id == current).firstOrNull;
    final name = preset == null
        ? _controller.tr('Свой промпт', 'Custom prompt')
        : _controller.tr(preset.ru, preset.en);
    return _controller.tr('Промпт: $name', 'Prompt: $name');
  }

  Future<void> _chooseSummaryPrompt() async {
    final strings = VoxStrings.of(context);
    final preset = await showSummaryPromptSheet(
      context,
      controller: _controller,
      strings: strings,
    );
    if (mounted && preset != null) _controller.setSummaryPreset(preset);
  }

  Future<void> _repeatTranscription(Transcription selected) async {
    final strings = VoxStrings.of(context);
    if (selected.status.isActive) return;
    final confirmed = await confirmRepeatTranscription(
      context,
      selected: selected,
      controller: _controller,
      strings: strings,
    );
    if (confirmed && mounted) {
      await _controller.startOrRetryTranscription(selected.id);
    }
  }

  Future<void> _openCallMap() async {
    final strings = VoxStrings.of(context);
    final selectedId = _controller.selectedId;
    final markers = callMapMarkers(_controller.segments);
    var filter = callMapFilterAll;
    final target = await VxDialog.show<TranscriptSegment>(
      context: context,
      title: strings.tr('Навигация по записи', 'Recording timeline'),
      builder: (dialogContext) => StatefulBuilder(
        builder: (context, update) {
          final visible = filterCallMapMarkers(markers, filter);
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Wrap(
                spacing: 8,
                children: [
                  for (final (value, label) in [
                    (callMapFilterAll, strings.tr('Все', 'All')),
                    (callMapFilterKey, strings.tr('Решения', 'Key decisions')),
                  ])
                    VxButton(
                      key: ValueKey('call-map-filter-$value'),
                      label: label,
                      kind: filter == value
                          ? VxButtonKind.primary
                          : VxButtonKind.outline,
                      onPressed: () => update(() => filter = value),
                    ),
                ],
              ),
              const SizedBox(height: 12),
              if (visible.isEmpty)
                Text(
                  strings.tr('Нет отмеченных решений', 'No decisions found'),
                ),
              for (final marker in visible)
                VxButton.quiet(
                  key: ValueKey('call-map-jump-${marker.id}'),
                  label:
                      '${VoxStrings.formatTimecode(marker.startSeconds)}  ${marker.text}',
                  tooltip: marker.text,
                  expand: true,
                  onPressed: () => Navigator.of(dialogContext).pop(marker),
                ),
            ],
          );
        },
      ),
      actions: (dialogContext) => [
        VxButton.quiet(
          label: strings.actionClose,
          onPressed: () => Navigator.of(dialogContext).pop(),
        ),
      ],
    );
    if (!mounted || target == null || _controller.selectedId != selectedId) {
      return;
    }
    _controller.setInspectorTab(InspectorTab.text);
    final passages = buildTranscriptPassages(_controller);
    final index = callMapTargetIndex(passages, target.id);
    if (index >= 0) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted && _controller.selectedId == selectedId) {
          _scrollToPassage(index, passages.length);
        }
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final selected = _controller.selectedTranscription;
    if (selected == null) {
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(32),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              VoxIcon(
                VoxIconData.transcript,
                size: 36,
                color: tokens.textFaint,
              ),
              const SizedBox(height: 18),
              Text(
                strings.consumerEmptyTranscript,
                style: VxType.headline(tokens),
              ),
              const SizedBox(height: 18),
              VxButton.primary(
                label: strings.consumerNewRecording,
                icon: VoxIconData.plus,
                onPressed: () => _controller.navigateTo(PrimaryView.home),
              ),
            ],
          ),
        ),
      );
    }

    return LayoutBuilder(
      builder: (context, constraints) {
        final compact = constraints.maxWidth < 600;
        final horizontal = compact ? 18.0 : 36.0;
        return Container(
          color: tokens.bg,
          child: CustomScrollView(
            key: const ValueKey<String>('transcript-scroll'),
            controller: _scrollController,
            slivers: <Widget>[
              SliverPadding(
                padding: EdgeInsets.fromLTRB(
                  horizontal,
                  compact ? 20 : 32,
                  horizontal,
                  0,
                ),
                sliver: SliverToBoxAdapter(
                  child: Center(
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: 880),
                      child: _DocumentHeader(
                        selected: selected,
                        controller: _controller,
                        compact: compact,
                        seekPosition: _seekPosition,
                        onSeekChanged: (value) =>
                            setState(() => _seekPosition = value),
                        onSeekFinished: (value) {
                          setState(() => _seekPosition = null);
                          unawaited(_controller.seekAndPlayAudio(value));
                        },
                        onRename: () => unawaited(_rename(selected)),
                        onDiarize: () => unawaited(_diarize(selected)),
                        onClear: () => unawaited(_clearTranscript()),
                        onSettings: () => _openSettings(SettingsSection.models),
                        onDetails: () => unawaited(_openDetails(selected)),
                        onRepeat: () =>
                            unawaited(_repeatTranscription(selected)),
                        onSummaryPrompt: () =>
                            unawaited(_chooseSummaryPrompt()),
                        onCallMap: () => unawaited(_openCallMap()),
                      ),
                    ),
                  ),
                ),
              ),
              SliverPadding(
                padding: EdgeInsets.fromLTRB(horizontal, 22, horizontal, 0),
                sliver: SliverToBoxAdapter(
                  child: Center(
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: 880),
                      child: _DocumentModeSwitcher(controller: _controller),
                    ),
                  ),
                ),
              ),
              ..._buildBodySlivers(selected, compact, horizontal),
              const SliverPadding(padding: EdgeInsets.only(bottom: 64)),
            ],
          ),
        );
      },
    );
  }

  List<Widget> _buildBodySlivers(
    Transcription selected,
    bool compact,
    double horizontal,
  ) {
    if (_controller.inspectorTab == InspectorTab.summary) {
      return <Widget>[
        _bodyPadding(
          horizontal,
          Align(
            alignment: Alignment.centerRight,
            child: VxButton.quiet(
              key: const ValueKey<String>('summary-prompt-open'),
              dense: true,
              icon: VoxIconData.summary,
              label: _summaryPromptLabel(),
              tooltip: VoxStrings.of(context).llmPresetLabel,
              onPressed: () => unawaited(_chooseSummaryPrompt()),
            ),
          ),
        ),
        _bodyPadding(
          horizontal,
          _RevisionPanel(
            key: ValueKey<String>(
              'summary-${selected.id}-${_controller.summaryText.hashCode}',
            ),
            icon: VoxIconData.summary,
            text: _controller.summaryText,
            emptyCopy: VoxStrings.of(context).consumerSummaryEmpty,
            actionLabel: VoxStrings.of(context).summaryGenerateAction,
            busyLabel: VoxStrings.of(context).consumerSummaryBusy,
            busy: _controller.summaryBusy,
            onRun: _runSummary,
            onCancel: _controller.cancelSummarize,
            onSave: _controller.saveSummaryText,
            onCopy: _controller.copyText,
          ),
        ),
      ];
    }
    if (_controller.inspectorTab == InspectorTab.proofread) {
      return <Widget>[
        _bodyPadding(
          horizontal,
          _RevisionPanel(
            key: ValueKey<String>(
              'proofread-${selected.id}-${_controller.proofreadText.hashCode}',
            ),
            icon: VoxIconData.proofread,
            text: _controller.proofreadText,
            emptyCopy: VoxStrings.of(context).consumerRefineEmpty,
            actionLabel: VoxStrings.of(context).consumerRefineAction,
            actionKey: const ValueKey<String>('proofread-run'),
            busyLabel: VoxStrings.of(context).consumerRefineBusy,
            busy: _controller.proofreadBusy,
            onRun: _runProofread,
            onSave: _controller.saveProofreadText,
            onCopy: _controller.copyText,
          ),
        ),
      ];
    }

    final segments = _controller.segments;
    if (segments.isEmpty) {
      return <Widget>[
        _bodyPadding(
          horizontal,
          _EmptyTranscript(selected: selected, controller: _controller),
        ),
      ];
    }

    final passages = buildTranscriptPassages(_controller);
    final matches = _findOpen
        ? matchPassageIndices(passages, _findQuery)
        : const <int>[];
    final activeMatch = matches.isEmpty
        ? null
        : matches[_matchCursor % matches.length];
    return <Widget>[
      SliverPadding(
        padding: EdgeInsets.fromLTRB(horizontal, 18, horizontal, 0),
        sliver: SliverToBoxAdapter(
          child: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 880),
              child: _TextToolbar(
                controller: _controller,
                strings: VoxStrings.of(context),
                findController: _findController,
                findOpen: _findOpen,
                findQuery: _findQuery,
                matchLabel: matches.isEmpty
                    ? '0/0'
                    : '${(_matchCursor % matches.length) + 1}/${matches.length}',
                onOpenFind: () => setState(() => _findOpen = true),
                onCloseFind: _closeFind,
                onFindChanged: _setFindQuery,
                onPrevious: () => _jumpToMatch(matches, passages, -1),
                onNext: () => _jumpToMatch(matches, passages, 1),
              ),
            ),
          ),
        ),
      ),
      if (_controller.diarizationBusy)
        _bodyPadding(
          horizontal,
          Padding(
            padding: const EdgeInsets.only(top: 14),
            child: Row(
              children: <Widget>[
                VoxIcon(
                  VoxIconData.diarize,
                  size: 15,
                  color: context.voxTokens.accentText,
                ),
                const SizedBox(width: 8),
                Text(
                  _controller.tr(
                    'Определение говорящих (диаризация)…',
                    'Identifying speakers (diarization)…',
                  ),
                  key: const ValueKey<String>('transcript-diarizing'),
                  style: VxType.small(context.voxTokens),
                ),
              ],
            ),
          ),
        ),
      SliverPadding(
        padding: EdgeInsets.fromLTRB(horizontal, 30, horizontal, 0),
        sliver: SliverList(
          delegate: SliverChildBuilderDelegate((context, index) {
            final passage = passages[index];
            final isMatch = matches.contains(index);
            return Center(
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 880),
                child: _SegmentPassage(
                  key: ValueKey<String>('passage-${passage.key}'),
                  passage: passage,
                  compact: compact,
                  editing:
                      _editingGroupKey == passage.key ||
                      _editingSegmentId == passage.leadSegment.id,
                  editor: _segmentEditor,
                  isSearchMatch: isMatch && activeMatch == index,
                  query: isMatch ? _findQuery : '',
                  onPlay: () => unawaited(
                    _controller.toggleSegmentPlayback(passage.leadSegment),
                  ),
                  onEdit: () => passage.group == null
                      ? _beginEdit(passage.leadSegment)
                      : _beginGroupEdit(passage),
                  onSave: () => unawaited(
                    passage.group == null
                        ? _saveEdit(passage.leadSegment)
                        : _saveGroupEdit(passage),
                  ),
                  onCancel: () => setState(() {
                    _editingSegmentId = null;
                    _editingGroupKey = null;
                  }),
                  onRenameSpeaker: () =>
                      unawaited(_renameSpeaker(passage.leadSegment)),
                ),
              ),
            );
          }, childCount: passages.length),
        ),
      ),
    ];
  }

  Widget _bodyPadding(double horizontal, Widget child) {
    return SliverPadding(
      padding: EdgeInsets.fromLTRB(horizontal, 30, horizontal, 0),
      sliver: SliverToBoxAdapter(
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 880),
            child: child,
          ),
        ),
      ),
    );
  }
}

/// Phrase/segment view choice plus in-document find with previous/next.
class _TextToolbar extends StatelessWidget {
  const _TextToolbar({
    required this.controller,
    required this.strings,
    required this.findController,
    required this.findOpen,
    required this.findQuery,
    required this.matchLabel,
    required this.onOpenFind,
    required this.onCloseFind,
    required this.onFindChanged,
    required this.onPrevious,
    required this.onNext,
  });

  final VoxstenController controller;
  final VoxStrings strings;
  final TextEditingController findController;
  final bool findOpen;
  final String findQuery;
  final String matchLabel;
  final VoidCallback onOpenFind;
  final VoidCallback onCloseFind;
  final ValueChanged<String> onFindChanged;
  final VoidCallback onPrevious;
  final VoidCallback onNext;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final tr = controller.tr;
    return Wrap(
      spacing: 10,
      runSpacing: 8,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: <Widget>[
        VxChoice<bool>(
          keyPrefix: 'transcript-view',
          value: controller.sentenceView,
          onChanged: (value) => unawaited(controller.setSentenceView(value)),
          options: <VxOption<bool>>[
            VxOption<bool>(true, tr('Фразы', 'Phrases')),
            VxOption<bool>(false, tr('Сегменты', 'Segments')),
          ],
        ),
        if (findOpen) ...<Widget>[
          SizedBox(
            width: 220,
            child: VxTextField(
              key: const ValueKey<String>('transcript-find-field'),
              controller: findController,
              hint: strings.transcriptSearchPlaceholder,
              dense: true,
              autofocus: true,
              prefixIcon: VoxIconData.search,
              onChanged: onFindChanged,
            ),
          ),
          Text(
            matchLabel,
            key: const ValueKey<String>('transcript-find-count'),
            style: VxType.mono(tokens, size: 11.5, color: tokens.textMuted),
          ),
          VxIconAction(
            key: const ValueKey<String>('transcript-find-prev'),
            size: 28,
            iconSize: 14,
            icon: VoxIconData.chevronUp,
            tooltip: tr('Предыдущее совпадение', 'Previous match'),
            onPressed: matchLabel == '0/0' ? null : onPrevious,
          ),
          VxIconAction(
            key: const ValueKey<String>('transcript-find-next'),
            size: 28,
            iconSize: 14,
            icon: VoxIconData.chevronDown,
            tooltip: tr('Следующее совпадение', 'Next match'),
            onPressed: matchLabel == '0/0' ? null : onNext,
          ),
          VxIconAction(
            size: 28,
            iconSize: 14,
            icon: VoxIconData.close,
            tooltip: strings.actionClose,
            onPressed: onCloseFind,
          ),
        ] else
          VxIconAction(
            key: const ValueKey<String>('transcript-find-open'),
            size: 30,
            iconSize: 15,
            icon: VoxIconData.search,
            tooltip: strings.transcriptSearchPlaceholder,
            onPressed: onOpenFind,
          ),
      ],
    );
  }
}

class _DocumentHeader extends StatelessWidget {
  const _DocumentHeader({
    required this.selected,
    required this.controller,
    required this.compact,
    required this.seekPosition,
    required this.onSeekChanged,
    required this.onSeekFinished,
    required this.onRename,
    required this.onDiarize,
    required this.onClear,
    required this.onSettings,
    required this.onDetails,
    required this.onRepeat,
    required this.onSummaryPrompt,
    required this.onCallMap,
  });

  final Transcription selected;
  final VoxstenController controller;
  final bool compact;
  final double? seekPosition;
  final ValueChanged<double> onSeekChanged;
  final ValueChanged<double> onSeekFinished;
  final VoidCallback onRename;
  final VoidCallback onDiarize;
  final VoidCallback onClear;
  final VoidCallback onSettings;
  final VoidCallback onDetails;
  final VoidCallback onRepeat;
  final VoidCallback onSummaryPrompt;
  final VoidCallback onCallMap;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final hasAudio = controller.activeAudioPath != null;
    final duration =
        selected.durationSeconds ??
        (controller.playbackStatus.durationSeconds > 0
            ? controller.playbackStatus.durationSeconds
            : 0.0);

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Row(
          children: <Widget>[
            VoxBadge(
              label: selected.kind == TranscriptionKind.live
                  ? strings.kindLiveBadge
                  : strings.kindFileBadge,
              tone: VoxBadgeTone.neutral,
              icon: selected.kind == TranscriptionKind.live
                  ? VoxIconData.mic
                  : VoxIconData.fileAudio,
            ),
            const Spacer(),

            VxIconAction(
              key: const ValueKey<String>('transcript-settings'),
              icon: VoxIconData.tune,
              tooltip: strings.navSettings,
              onPressed: onSettings,
            ),
          ],
        ),
        const SizedBox(height: 20),
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            Expanded(
              child: Text(
                selected.sourceFilename.isEmpty
                    ? strings.consumerUntitled
                    : selected.sourceFilename,
                key: const ValueKey<String>('transcript-title'),
                style: VxType.display(tokens, size: compact ? 30 : 38),
              ),
            ),
            const SizedBox(width: 8),
            VxIconAction(
              key: const ValueKey<String>('transcript-rename'),
              icon: VoxIconData.proofread,
              tooltip: strings.transcriptRenameAction,
              onPressed: onRename,
            ),
          ],
        ),
        const SizedBox(height: 14),
        Wrap(
          spacing: 14,
          runSpacing: 8,
          children: <Widget>[
            Text(
              VoxStrings.formatTimecode(duration),
              style: VxType.mono(tokens, color: tokens.textMuted),
            ),
            Text(
              strings.consumerWordCount(
                transcriptWordCount(controller.segments),
              ),
              style: VxType.small(tokens),
            ),
            if (selected.modelVersion.isNotEmpty)
              Text(selected.modelVersion, style: VxType.small(tokens)),
          ],
        ),
        const SizedBox(height: 20),
        Wrap(
          spacing: 8,
          runSpacing: 8,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: <Widget>[
            VxButton.quiet(
              key: const ValueKey<String>('transcript-copy'),
              label: strings.actionCopy,
              icon: VoxIconData.copy,
              onPressed: controller.segments.isEmpty
                  ? null
                  : () => unawaited(controller.copyTranscriptToClipboard()),
            ),
            VxMenu(
              key: const ValueKey<String>('transcript-export'),
              icon: VoxIconData.download,
              tooltip: strings.transcriptExportAction,
              label: strings.transcriptExportAction,
              items: <VxMenuItem>[
                for (final format in <String>[
                  'txt',
                  'md',
                  'srt',
                  'vtt',
                  'json',
                ])
                  VxMenuItem(
                    key: ValueKey<String>('export-$format'),
                    label: format.toUpperCase(),
                    onTap: controller.segments.isEmpty
                        ? null
                        : () => unawaited(
                            controller.exportCurrentTranscription(format),
                          ),
                  ),
              ],
            ),
            VxMenu(
              key: const ValueKey<String>('transcript-more'),
              icon: VoxIconData.chevronDown,
              tooltip: strings.consumerMore,
              label: strings.consumerMore,
              items: <VxMenuItem>[
                VxMenuItem(
                  key: const ValueKey<String>('transcript-compare'),
                  label: strings.navCompare,
                  icon: VoxIconData.compare,
                  onTap: () => unawaited(
                    controller.openCompareForRecording(selected.id),
                  ),
                ),
                VxMenuItem(
                  key: const ValueKey<String>('transcript-diarize'),
                  label: strings.diarizeRunAction,
                  icon: VoxIconData.diarize,
                  onTap: controller.diarizationBusy ? null : onDiarize,
                ),
                VxMenuItem(
                  key: const ValueKey<String>('transcript-reveal-open-details'),
                  label: strings.transcriptRevealAction,
                  icon: VoxIconData.folderReveal,
                  onTap: onDetails,
                ),
                VxMenuItem(
                  key: const ValueKey<String>('transcript-details'),
                  label: controller.tr(
                    'Информация об обработке',
                    'Processing information',
                  ),
                  icon: VoxIconData.gpu,
                  onTap: onDetails,
                ),
                VxMenuItem(
                  key: const ValueKey<String>('transcript-repeat'),
                  label: controller.tr(
                    'Повторить распознавание…',
                    'Repeat transcription…',
                  ),
                  icon: VoxIconData.refresh,
                  onTap: selected.status.isActive ? null : onRepeat,
                ),
                VxMenuItem(
                  key: const ValueKey<String>('transcript-summary-prompt'),
                  label: controller.tr('Промпт для сводки…', 'Summary prompt…'),
                  icon: VoxIconData.summary,
                  onTap: onSummaryPrompt,
                ),
                VxMenuItem(
                  key: const ValueKey<String>('transcript-call-map'),
                  label: strings.tr(
                    'Навигация по записи',
                    'Recording timeline',
                  ),
                  icon: VoxIconData.clock,
                  onTap: controller.segments.isEmpty ? null : onCallMap,
                ),
                VxMenuItem(
                  key: const ValueKey<String>('transcript-clear'),
                  label: strings.transcriptClearAction,
                  icon: VoxIconData.trash,
                  danger: true,
                  onTap: controller.segments.isEmpty || controller.isRecording
                      ? null
                      : onClear,
                ),
              ],
            ),
          ],
        ),
        if (hasAudio && duration > 0) ...<Widget>[
          const SizedBox(height: 22),
          Container(
            padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
            decoration: BoxDecoration(
              color: tokens.surface2,
              borderRadius: BorderRadius.circular(12),
              border: Border.all(color: tokens.border),
            ),
            child: Row(
              children: <Widget>[
                VxIconAction(
                  key: const ValueKey<String>('transcript-play'),
                  icon: controller.playbackStatus.playing
                      ? VoxIconData.pause
                      : VoxIconData.play,
                  tooltip: controller.playbackStatus.playing
                      ? strings.playerPause
                      : strings.playerPlay,
                  onPressed: () => unawaited(controller.togglePlayPauseAudio()),
                ),
                Expanded(
                  child: Slider(
                    value:
                        (seekPosition ??
                                controller.playbackStatus.positionSeconds)
                            .clamp(0.0, duration)
                            .toDouble(),
                    max: duration,
                    onChanged: onSeekChanged,
                    onChangeEnd: onSeekFinished,
                  ),
                ),
                Text(
                  VoxStrings.formatTimecode(
                    seekPosition ?? controller.playbackStatus.positionSeconds,
                  ),
                  style: VxType.mono(tokens, size: 11),
                ),
                const SizedBox(width: 8),
              ],
            ),
          ),
        ],
        if (selected.status.isActive) ...<Widget>[
          const SizedBox(height: 22),
          _ProcessingNotice(selected: selected, controller: controller),
        ],
        if (selected.status == TranscriptionStatus.failed) ...<Widget>[
          const SizedBox(height: 22),
          VxNotice(
            message: '${strings.consumerProcessingFailed} · ${selected.error}',
            tone: VxTone.danger,
            actionLabel: strings.actionRetry,
            onAction: () =>
                unawaited(controller.startOrRetryTranscription(selected.id)),
          ),
        ],
        if (selected.status == TranscriptionStatus.cancelled ||
            selected.status == TranscriptionStatus.interrupted) ...<Widget>[
          const SizedBox(height: 22),
          VxNotice(
            message: strings.statusText(selected.status.wire),
            tone: VxTone.warn,
            actionLabel: strings.actionRetry,
            onAction: () =>
                unawaited(controller.startOrRetryTranscription(selected.id)),
          ),
        ],
        if (controller.isRecording &&
            selected.kind == TranscriptionKind.live) ...<Widget>[
          const SizedBox(height: 18),
          VxNotice(
            message:
                '${strings.consumerRecordingLive} · ${VoxStrings.formatTimecode(controller.liveElapsedSeconds)}',
            tone: VxTone.accent,
            actionLabel: strings.recordStop,
            onAction: () => unawaited(controller.stopLiveCapture()),
          ),
          const SizedBox(height: 8),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: <Widget>[
              VxButton.quiet(
                label: controller.isPaused
                    ? strings.recordResume
                    : strings.recordPause,
                icon: controller.isPaused
                    ? VoxIconData.play
                    : VoxIconData.pause,
                onPressed: () => unawaited(controller.togglePauseLiveCapture()),
              ),
            ],
          ),
        ],
      ],
    );
  }
}

class _ProcessingNotice extends StatelessWidget {
  const _ProcessingNotice({required this.selected, required this.controller});

  final Transcription selected;
  final VoxstenController controller;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final total = selected.totalChunks;
    return Container(
      key: const ValueKey<String>('transcript-progress'),
      padding: const EdgeInsets.all(18),
      decoration: BoxDecoration(
        color: tokens.surface2,
        borderRadius: BorderRadius.circular(14),
        border: Border.all(color: tokens.border),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              Expanded(
                child: Text(
                  strings.consumerProcessing,
                  style: VxType.title(tokens),
                ),
              ),
              if (total != null && total > 0)
                Text(
                  '${selected.completedChunks}/$total',
                  style: VxType.mono(tokens, color: tokens.accentText),
                ),
            ],
          ),
          const SizedBox(height: 8),
          Text(strings.consumerProcessingBody, style: VxType.small(tokens)),
          const SizedBox(height: 14),
          VxProgressLine(
            value: total != null && total > 0
                ? (selected.completedChunks / total).clamp(0.0, 1.0).toDouble()
                : null,
          ),
          const SizedBox(height: 12),
          VxButton.quiet(
            key: const ValueKey<String>('transcript-cancel'),
            label: strings.consumerCancelProcessing,
            icon: VoxIconData.close,
            onPressed: () =>
                unawaited(controller.cancelTranscriptionJob(selected.id)),
          ),
        ],
      ),
    );
  }
}

class _DocumentModeSwitcher extends StatelessWidget {
  const _DocumentModeSwitcher({required this.controller});

  final VoxstenController controller;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    return Container(
      padding: const EdgeInsets.all(4),
      decoration: BoxDecoration(
        color: tokens.surface2,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: tokens.border),
      ),
      child: Row(
        children: <Widget>[
          _ModeButton(
            key: const ValueKey<String>('transcript-mode-text'),
            label: strings.consumerTextTab,
            icon: VoxIconData.transcript,
            selected: controller.inspectorTab == InspectorTab.text,
            onTap: () => controller.setInspectorTab(InspectorTab.text),
          ),
          _ModeButton(
            key: const ValueKey<String>('transcript-mode-summary'),
            label: strings.consumerSummaryTab,
            icon: VoxIconData.summary,
            selected: controller.inspectorTab == InspectorTab.summary,
            onTap: () => controller.setInspectorTab(InspectorTab.summary),
          ),
          _ModeButton(
            key: const ValueKey<String>('transcript-mode-refine'),
            label: strings.consumerRefineTab,
            icon: VoxIconData.proofread,
            selected: controller.inspectorTab == InspectorTab.proofread,
            onTap: () => controller.setInspectorTab(InspectorTab.proofread),
          ),
        ],
      ),
    );
  }
}

class _ModeButton extends StatelessWidget {
  const _ModeButton({
    super.key,
    required this.label,
    required this.icon,
    required this.selected,
    required this.onTap,
  });

  final String label;
  final VoxIconData icon;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    return Expanded(
      child: VxPressable(
        onTap: onTap,
        selected: selected,
        semanticLabel: label,
        builder: (context, state) => DecoratedBox(
          decoration: vxFocusDecoration(
            tokens,
            focused: state.focused,
            radius: 9,
            color: selected ? tokens.surface : const Color(0x00000000),
          ),
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 11),
            decoration: BoxDecoration(
              color: selected ? tokens.surface : const Color(0x00000000),
              borderRadius: BorderRadius.circular(9),
              border: Border.all(
                color: selected ? tokens.border : const Color(0x00000000),
              ),
            ),
            child: Row(
              mainAxisAlignment: MainAxisAlignment.center,
              children: <Widget>[
                VoxIcon(
                  icon,
                  size: 16,
                  color: selected ? tokens.accentText : tokens.textMuted,
                ),
                const SizedBox(width: 7),
                Flexible(
                  child: Text(
                    label,
                    style: VxType.control(
                      tokens,
                      size: 12.5,
                      color: selected ? tokens.text : tokens.textMuted,
                    ),
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _SegmentPassage extends StatelessWidget {
  const _SegmentPassage({
    super.key,
    required this.passage,
    required this.compact,
    required this.editing,
    required this.editor,
    required this.isSearchMatch,
    required this.query,
    required this.onPlay,
    required this.onEdit,
    required this.onSave,
    required this.onCancel,
    required this.onRenameSpeaker,
  });

  final TranscriptPassage passage;
  final bool compact;
  final bool editing;
  final TextEditingController editor;
  final bool isSearchMatch;
  final String query;
  final VoidCallback onPlay;
  final VoidCallback onEdit;
  final VoidCallback onSave;
  final VoidCallback onCancel;
  final VoidCallback onRenameSpeaker;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final segment = passage.leadSegment;
    final speaker = speakerDisplayLabel(segment, strings);
    final hasSpeakerName = segment.speakerId?.trim().isNotEmpty == true;
    final readingStyle = VxType.reading(tokens, size: compact ? 16 : 18);

    return Padding(
      padding: const EdgeInsets.only(bottom: 30),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          SizedBox(
            width: compact ? 48 : 62,
            child: VxPressable(
              key: ValueKey<String>('play-segment-${segment.id}'),
              onTap: onPlay,
              semanticLabel: strings.playerPlay,
              builder: (context, state) => DecoratedBox(
                decoration: vxFocusDecoration(
                  tokens,
                  focused: state.focused,
                  radius: 6,
                  color: state.hovered ? tokens.surfaceHover : null,
                ),
                child: Padding(
                  // Compact widths get a ~38px tall play target instead of ~26px.
                  padding: EdgeInsets.symmetric(vertical: compact ? 12 : 6),
                  child: Text(
                    VoxStrings.formatTimecode(
                      segment.startSeconds,
                    ).substring(3),
                    style: VxType.mono(
                      tokens,
                      size: compact ? 10 : 11,
                      color: tokens.accentText,
                    ),
                  ),
                ),
              ),
            ),
          ),
          SizedBox(width: compact ? 12 : 22),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Row(
                  children: <Widget>[
                    Flexible(
                      child: hasSpeakerName
                          ? VxPressable(
                              key: ValueKey<String>(
                                'speaker-${segment.sourceTrack.wire}-'
                                '${segment.speakerId}',
                              ),
                              onTap: onRenameSpeaker,
                              semanticLabel: strings.speakerRenameTitle,
                              tooltip: strings.speakerRenameTitle,
                              builder: (context, state) => Text(
                                speaker,
                                style: VxType.eyebrow(
                                  tokens,
                                  size: 10,
                                  color: state.hovered
                                      ? tokens.accentText
                                      : tokens.textMuted,
                                ),
                              ),
                            )
                          : Text(
                              speaker,
                              style: VxType.eyebrow(
                                tokens,
                                size: 10,
                                color: tokens.textMuted,
                              ),
                            ),
                    ),
                    if (!editing)
                      VxPressable(
                        key: ValueKey<String>('edit-segment-${segment.id}'),
                        onTap: onEdit,
                        semanticLabel: strings.consumerEdit,
                        builder: (context, state) => DecoratedBox(
                          decoration: vxFocusDecoration(
                            tokens,
                            focused: state.focused,
                            radius: 6,
                            color: state.hovered ? tokens.surfaceHover : null,
                          ),
                          child: Padding(
                            // Compact widths get a ~32px tall link instead of ~20px.
                            padding: EdgeInsets.symmetric(
                              horizontal: compact ? 10 : 6,
                              vertical: compact ? 8 : 3,
                            ),
                            child: Text(
                              strings.consumerEdit,
                              style: VxType.small(
                                tokens,
                                size: compact ? 12 : 11,
                                color: tokens.accentText,
                              ),
                            ),
                          ),
                        ),
                      ),
                  ],
                ),
                const SizedBox(height: 8),
                if (editing) ...<Widget>[
                  TextField(
                    key: ValueKey<String>('segment-editor-${segment.id}'),
                    controller: editor,
                    autofocus: true,
                    minLines: 3,
                    maxLines: 12,
                    style: VxType.reading(tokens, size: compact ? 16 : 17),
                  ),
                  const SizedBox(height: 10),
                  Wrap(
                    spacing: 8,
                    runSpacing: 8,
                    children: <Widget>[
                      VxButton.primary(
                        key: ValueKey<String>('save-segment-${segment.id}'),
                        label: strings.consumerSave,
                        icon: VoxIconData.check,
                        onPressed: onSave,
                      ),
                      VxButton.quiet(
                        label: strings.actionCancel,
                        onPressed: onCancel,
                      ),
                    ],
                  ),
                ] else
                  Container(
                    key: ValueKey<String>('passage-text-${passage.key}'),
                    padding: const EdgeInsets.symmetric(
                      horizontal: 4,
                      vertical: 2,
                    ),
                    decoration: isSearchMatch
                        ? BoxDecoration(
                            color: tokens.warn.withValues(alpha: 0.10),
                            borderRadius: BorderRadius.circular(6),
                          )
                        : null,
                    child: SelectableText.rich(
                      highlightMatches(
                        passage.text,
                        query,
                        base: readingStyle,
                        highlight: readingStyle.copyWith(
                          backgroundColor: tokens.warn.withValues(alpha: 0.35),
                          fontWeight: FontWeight.w600,
                        ),
                      ),
                    ),
                  ),
                if (segment.state == SegmentState.provisional) ...<Widget>[
                  const SizedBox(height: 8),
                  Text(
                    strings.segmentProvisionalBadge,
                    style: VxType.small(tokens, color: tokens.warn),
                  ),
                ],
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class _RevisionPanel extends StatefulWidget {
  const _RevisionPanel({
    super.key,
    required this.icon,
    required this.text,
    required this.emptyCopy,
    required this.actionLabel,
    this.actionKey,
    required this.busyLabel,
    required this.busy,
    required this.onRun,
    this.onCancel,
    required this.onSave,
    required this.onCopy,
  });

  final VoxIconData icon;
  final String text;
  final String emptyCopy;
  final String actionLabel;
  final Key? actionKey;
  final String busyLabel;
  final bool busy;
  final Future<void> Function() onRun;
  final Future<void> Function()? onCancel;
  final Future<void> Function(String text) onSave;
  final Future<void> Function(String text) onCopy;

  @override
  State<_RevisionPanel> createState() => _RevisionPanelState();
}

class _RevisionPanelState extends State<_RevisionPanel> {
  late final TextEditingController _editor;

  @override
  void initState() {
    super.initState();
    _editor = TextEditingController(text: widget.text);
  }

  @override
  void dispose() {
    _editor.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    if (widget.busy) {
      return Container(
        padding: const EdgeInsets.all(24),
        decoration: BoxDecoration(
          color: tokens.surface2,
          borderRadius: BorderRadius.circular(14),
          border: Border.all(color: tokens.border),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            Text(widget.busyLabel, style: VxType.title(tokens)),
            const SizedBox(height: 16),
            const VxProgressLine(),
            if (widget.onCancel != null) ...<Widget>[
              const SizedBox(height: 14),
              VxButton.quiet(
                label: strings.actionCancel,
                icon: VoxIconData.stop,
                onPressed: () => unawaited(widget.onCancel!()),
              ),
            ],
          ],
        ),
      );
    }
    if (widget.text.trim().isEmpty) {
      return Container(
        padding: const EdgeInsets.all(28),
        decoration: BoxDecoration(
          color: tokens.surface2,
          borderRadius: BorderRadius.circular(16),
          border: Border.all(color: tokens.border),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            VoxIcon(widget.icon, size: 28, color: tokens.accentText),
            const SizedBox(height: 18),
            Text(widget.emptyCopy, style: VxType.headline(tokens, size: 22)),
            const SizedBox(height: 12),
            Text(strings.consumerRefineNote, style: VxType.small(tokens)),
            const SizedBox(height: 22),
            VxButton.primary(
              key: widget.actionKey,
              label: widget.actionLabel,
              icon: widget.icon,
              onPressed: () => unawaited(widget.onRun()),
            ),
          ],
        ),
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Row(
          children: <Widget>[
            VoxIcon(widget.icon, size: 20, color: tokens.accentText),
            const SizedBox(width: 10),
            Expanded(
              child: Text(
                strings.consumerRevisionHint,
                style: VxType.small(tokens),
              ),
            ),
          ],
        ),
        const SizedBox(height: 16),
        TextField(
          key: const ValueKey<String>('revision-editor'),
          controller: _editor,
          minLines: 10,
          maxLines: 24,
          style: VxType.reading(tokens, size: 17),
        ),
        const SizedBox(height: 14),
        Wrap(
          spacing: 8,
          runSpacing: 8,
          children: <Widget>[
            VxButton.primary(
              key: const ValueKey<String>('revision-save'),
              label: strings.consumerSaveRevision,
              icon: VoxIconData.check,
              onPressed: () => unawaited(widget.onSave(_editor.text)),
            ),
            VxButton.quiet(
              key: const ValueKey<String>('revision-copy'),
              label: strings.consumerCopyRevision,
              icon: VoxIconData.copy,
              onPressed: () => unawaited(widget.onCopy(_editor.text)),
            ),
          ],
        ),
      ],
    );
  }
}

class _EmptyTranscript extends StatelessWidget {
  const _EmptyTranscript({required this.selected, required this.controller});

  final Transcription selected;
  final VoxstenController controller;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    if (selected.status.isActive) return const SizedBox.shrink();
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 36),
      decoration: BoxDecoration(
        color: tokens.surface2,
        borderRadius: BorderRadius.circular(16),
        border: Border.all(color: tokens.border),
      ),
      child: Column(
        children: <Widget>[
          VoxIcon(VoxIconData.transcript, size: 32, color: tokens.textFaint),
          const SizedBox(height: 16),
          Text(strings.consumerEmptyTranscript, style: VxType.headline(tokens)),
          const SizedBox(height: 10),
          Text(
            strings.consumerEmptyTranscriptBody,
            style: VxType.body(tokens, color: tokens.textMuted),
            textAlign: TextAlign.center,
          ),
          if (selected.status != TranscriptionStatus.queued) ...<Widget>[
            const SizedBox(height: 20),
            VxButton(
              key: const ValueKey<String>('transcript-empty-retry'),
              label: strings.actionRetry,
              icon: VoxIconData.refresh,
              onPressed: () =>
                  unawaited(controller.startOrRetryTranscription(selected.id)),
            ),
          ],
        ],
      ),
    );
  }
}
