import 'dart:io';

import 'package:flutter/material.dart';

import '../bridge/voxsten_models.dart';
import '../l10n/strings.dart';
import '../state/transcript_helpers.dart';
import '../state/voxsten_controller.dart';
import '../theme/voxsten_tokens.dart';
import '../widgets/vox_controls.dart';
import '../widgets/vox_icons.dart';
import '../widgets/vox_primitives.dart';
import '../widgets/vx_kit.dart';

/// Multi-Model ASR Benchmark & Diff Screen (`CompareScreen`).
///
/// Features:
/// - Completed recording selector
/// - Installed model checkboxes + clear reason badges for unavailable/sidecar-
///   missing models + link to Settings
/// - Collapsible optional Reference Text (`<= 6000` chars) for WER/CER
/// - `Начать сравнение` / `Отменить` (preserving prior saved report on cancel!)
/// - `Подсветить различия` toggle (`diffWords`)
/// - Responsive multi-column (`width >= 900`) or narrow-screen column switcher
/// - Per-variant `Копировать` and `Сохранить TXT` (`saveFileDialog`)
/// - Collapsible technical metrics (`variant_id`, `provider`, `device`,
///   `load_seconds`, `process_seconds`, `RTF`, `peak_vram_mb`, `WER/CER`).
class CompareScreen extends StatefulWidget {
  const CompareScreen({
    super.key,
    required this.controller,
    this.onOpenSettings,
  });

  final VoxstenController controller;
  final void Function(SettingsSection? section)? onOpenSettings;

  @override
  State<CompareScreen> createState() => _CompareScreenState();
}

class _CompareScreenState extends State<CompareScreen> {
  final TextEditingController _referenceController = TextEditingController();
  bool _showReferenceInput = false;
  int _activeColumnIndex = 0;
  final Set<String> _expandedDetails = <String>{};
  String? _savedVariantId;

  VoxstenController get _ctrl => widget.controller;

  @override
  void initState() {
    super.initState();
    _referenceController.text = _ctrl.compareReferenceText;
  }

  @override
  void dispose() {
    _referenceController.dispose();
    super.dispose();
  }

  void _openModelsSettings() {
    if (widget.onOpenSettings != null) {
      widget.onOpenSettings!(SettingsSection.models);
    } else {
      _ctrl.openSettings(SettingsSection.models);
    }
  }

  Future<void> _saveVariantTxt(ModelRun run) async {
    if (run.transcript.trim().isEmpty) {
      return;
    }
    final rec = _ctrl.compareTranscription;
    final rawName = rec?.sourceFilename ?? 'transcript';
    final dot = rawName.lastIndexOf('.');
    final stem = (dot > 0 ? rawName.substring(0, dot) : rawName).replaceAll(
      RegExp(r'[<>:"/\\|?*]'),
      '_',
    );
    final safeVariant = run.variantId.replaceAll(
      RegExp(r'[^a-zA-Z0-9._-]'),
      '-',
    );

    try {
      final path = await _ctrl.backend.saveFileDialog(
        defaultName: '$stem-$safeVariant.txt',
        filters: const <(String, List<String>)>[
          ('Text', <String>['txt']),
        ],
      );
      if (path == null || path.isEmpty) {
        return;
      }
      await File(path).writeAsString(run.transcript);
      if (mounted) {
        setState(() => _savedVariantId = run.variantId);
      }
      _ctrl.showToast(
        _ctrl.tr('Текст сохранён', 'Text saved'),
        tone: VoxBadgeTone.ok,
      );
    } catch (e) {
      _ctrl.setError(
        '${_ctrl.tr('Не удалось сохранить текст.', 'Could not save text.')} $e',
      );
    }
  }

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final completed = _ctrl.completedTranscriptions;
    final allVariants = _ctrl.asrCatalog?.variants ?? const <VariantInfo>[];
    final installedCount = allVariants.where((v) => v.installed).length;
    final sidecarReady = _ctrl.sidecarStatus?.installed ?? true;
    final report = _ctrl.compareReport;

    return SingleChildScrollView(
      padding: const EdgeInsets.all(VoxstenTokens.space24),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 1120.0),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              // Screen Header
              Wrap(
                alignment: WrapAlignment.spaceBetween,
                crossAxisAlignment: WrapCrossAlignment.center,
                spacing: VoxstenTokens.space16,
                runSpacing: VoxstenTokens.space12,
                children: <Widget>[
                  ConstrainedBox(
                    constraints: const BoxConstraints(maxWidth: 720.0),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: <Widget>[
                        VxEyebrow(
                          _ctrl.tr(
                            'Сравнение транскриптов',
                            'Compare transcripts',
                          ),
                          color: tokens.accentText,
                        ),
                        const SizedBox(height: 6.0),
                        Text(
                          strings.compareTitle,
                          style: TextStyle(
                            fontSize: 24.0,
                            fontWeight: FontWeight.w600,
                            color: tokens.text,
                          ),
                        ),
                        const SizedBox(height: 4.0),
                        Text(
                          strings.compareSubtitle,
                          style: TextStyle(
                            fontSize: 13.0,
                            height: 1.4,
                            color: tokens.textMuted,
                          ),
                        ),
                      ],
                    ),
                  ),
                  VoxButton.secondary(
                    icon: VoxIconData.settings,
                    label: _ctrl.tr('Каталог моделей…', 'Model Catalog…'),
                    onPressed: _openModelsSettings,
                  ),
                ],
              ),
              const SizedBox(height: VoxstenTokens.space16),

              // Recording & Variant Configuration Card
              Container(
                padding: const EdgeInsets.all(VoxstenTokens.space16),
                decoration: BoxDecoration(
                  color: tokens.surface,
                  borderRadius: BorderRadius.circular(tokens.radiusMd),
                  border: Border.all(color: tokens.border),
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    Text(
                      _ctrl.tr(
                        'Одна запись — несколько вариантов текста. Сравните их рядом; исходная расшифровка не изменится.',
                        'One recording, several transcript versions. Read them side by side without changing the original.',
                      ),
                      style: TextStyle(
                        fontSize: 13.0,
                        height: 1.45,
                        color: tokens.textMuted,
                      ),
                    ),
                    const SizedBox(height: VoxstenTokens.space16),
                    // Completed Recording Picker
                    VxEyebrow(
                      _ctrl.tr(
                        '01 · Выберите запись',
                        '01 · Choose a recording',
                      ),
                    ),
                    const SizedBox(height: VoxstenTokens.space8),
                    Text(
                      _ctrl.tr('Запись для сравнения', 'Recording to compare'),
                      style: TextStyle(
                        fontSize: 12.5,
                        fontWeight: FontWeight.w600,
                        color: tokens.textMuted,
                      ),
                    ),
                    const SizedBox(height: VoxstenTokens.space4),
                    if (completed.isEmpty)
                      Text(
                        _ctrl.tr(
                          'Сначала завершите распознавание хотя бы одной записи — сравнение работает на готовых записях и не меняет исходный текст.',
                          'Complete at least one recording transcription first. Comparison benchmarks existing recordings without altering their original transcript.',
                        ),
                        style: TextStyle(
                          fontSize: 13.0,
                          color: tokens.textMuted,
                        ),
                      )
                    else
                      VoxCombo<String>(
                        width: double.infinity,
                        value: completed.any((c) => c.id == _ctrl.compareId)
                            ? _ctrl.compareId
                            : null,
                        placeholder: _ctrl.tr(
                          'Выберите готовую запись…',
                          'Choose a completed recording…',
                        ),
                        enabled: !_ctrl.compareBusy,
                        onChanged: _ctrl.selectCompareRecording,
                        items: completed
                            .map(
                              (c) => VoxComboItem<String>(
                                value: c.id,
                                label: c.sourceFilename,
                                subtitle: formatDurationShort(
                                  c.durationSeconds,
                                ),
                                icon: c.kind == TranscriptionKind.live
                                    ? VoxIconData.mic
                                    : VoxIconData.fileAudio,
                              ),
                            )
                            .toList(),
                      ),

                    const SizedBox(height: VoxstenTokens.space16),

                    // Model Variants Checklist with Reason Badges
                    VxEyebrow(
                      _ctrl.tr(
                        '02 · Выберите два или больше вариантов',
                        '02 · Choose two or more versions',
                      ),
                    ),
                    const SizedBox(height: VoxstenTokens.space8),
                    Row(
                      mainAxisAlignment: MainAxisAlignment.spaceBetween,
                      children: <Widget>[
                        Text(
                          strings.compareSelectVariantsLabel,
                          style: TextStyle(
                            fontSize: 12.5,
                            fontWeight: FontWeight.w600,
                            color: tokens.textMuted,
                          ),
                        ),
                        if (installedCount < 2)
                          VoxButton.ghost(
                            height: 26.0,
                            icon: VoxIconData.download,
                            label: _ctrl.tr(
                              'Установить модели в Настройках →',
                              'Install models in Settings →',
                            ),
                            onPressed: _openModelsSettings,
                          ),
                      ],
                    ),
                    const SizedBox(height: VoxstenTokens.space8),
                    if (installedCount < 2)
                      Padding(
                        padding: const EdgeInsets.only(
                          bottom: VoxstenTokens.space8,
                        ),
                        child: Text(
                          _ctrl.tr(
                            'Установите минимум две модели (например INT8 и FP32) в настройках. Уже сохранённый отчёт сравнения остаётся доступен.',
                            'Install at least two models (e.g. INT8 and FP32) in Settings. Any previously saved comparison report remains available below.',
                          ),
                          style: TextStyle(fontSize: 12.5, color: tokens.warn),
                        ),
                      ),
                    Wrap(
                      spacing: VoxstenTokens.space12,
                      runSpacing: VoxstenTokens.space8,
                      children: <Widget>[
                        for (final variant in allVariants)
                          _buildVariantCheckTile(
                            variant: variant,
                            sidecarReady: sidecarReady,
                            tokens: tokens,
                          ),
                      ],
                    ),

                    const SizedBox(height: VoxstenTokens.space12),

                    // Collapsible Optional Reference Text (<= 6000 chars)
                    VxEyebrow(
                      _ctrl.tr(
                        '03 · Сравните результат',
                        '03 · Review the result',
                      ),
                    ),
                    const SizedBox(height: VoxstenTokens.space4),
                    Align(
                      alignment: Alignment.centerLeft,
                      child: VoxButton.ghost(
                        height: 28.0,
                        padding: const EdgeInsets.symmetric(
                          horizontal: VoxstenTokens.space8,
                        ),
                        icon: _showReferenceInput
                            ? VoxIconData.chevronUp
                            : VoxIconData.chevronDown,
                        label: strings.compareReferenceLabel,
                        onPressed: () => setState(
                          () => _showReferenceInput = !_showReferenceInput,
                        ),
                      ),
                    ),
                    if (_showReferenceInput) ...<Widget>[
                      const SizedBox(height: VoxstenTokens.space8),
                      TextField(
                        controller: _referenceController,
                        enabled: !_ctrl.compareBusy,
                        maxLength: 6000,
                        minLines: 2,
                        maxLines: 5,
                        onChanged: _ctrl.setCompareReferenceText,
                        style: TextStyle(fontSize: 13.0, color: tokens.text),
                        decoration: InputDecoration(
                          hintText: strings.compareReferencePlaceholder,
                          hintStyle: TextStyle(
                            fontSize: 12.0,
                            color: tokens.textMuted,
                          ),
                          filled: true,
                          fillColor: tokens.surface2,
                          contentPadding: const EdgeInsets.all(
                            VoxstenTokens.space12,
                          ),
                          enabledBorder: OutlineInputBorder(
                            borderRadius: BorderRadius.circular(
                              tokens.radiusSm,
                            ),
                            borderSide: BorderSide(color: tokens.border),
                          ),
                          focusedBorder: OutlineInputBorder(
                            borderRadius: BorderRadius.circular(
                              tokens.radiusSm,
                            ),
                            borderSide: BorderSide(
                              color: tokens.focusRing,
                              width: 2.0,
                            ),
                          ),
                        ),
                      ),
                    ],

                    const SizedBox(height: VoxstenTokens.space12),

                    // Run / Cancel / Highlight Diff Controls
                    Wrap(
                      spacing: VoxstenTokens.space12,
                      runSpacing: VoxstenTokens.space8,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      children: <Widget>[
                        VoxButton.primary(
                          icon: VoxIconData.compare,
                          loading: _ctrl.compareBusy,
                          label: _ctrl.tr(
                            'Начать сравнение',
                            'Start Comparison',
                          ),
                          onPressed:
                              (_ctrl.compareBusy ||
                                  _ctrl.compareId.isEmpty ||
                                  _ctrl.compareSelectedVariants.length < 2 ||
                                  _ctrl.isRecording ||
                                  _ctrl.liveFinalizing ||
                                  _ctrl.modelStatus.downloading)
                              ? null
                              : _ctrl.runAsrComparison,
                        ),
                        if (_ctrl.compareBusy) ...<Widget>[
                          VoxButton.destructive(
                            icon: VoxIconData.close,
                            label: _ctrl.tr('Отменить', 'Cancel'),
                            onPressed: _ctrl.compareCancelling
                                ? null
                                : _ctrl.cancelAsrComparison,
                          ),
                          Text(
                            _ctrl.compareCancelling
                                ? _ctrl.tr('Отмена…', 'Cancelling…')
                                : _ctrl.tr(
                                    'Модели работают по очереди…',
                                    'Running models sequentially…',
                                  ),
                            style: TextStyle(
                              fontSize: 12.5,
                              color: tokens.textMuted,
                            ),
                          ),
                        ],
                        if (report != null && report.runs.length >= 2)
                          VoxCheckbox(
                            value: _ctrl.compareShowDiff,
                            onChanged: _ctrl.setCompareShowDiff,
                            label: _ctrl.tr(
                              'Подсветить различия',
                              'Highlight differences',
                            ),
                          ),
                      ],
                    ),
                  ],
                ),
              ),

              if (_ctrl.compareError != null &&
                  _ctrl.compareError!.isNotEmpty) ...<Widget>[
                const SizedBox(height: VoxstenTokens.space12),
                VoxErrorBanner(
                  message: _ctrl.compareError!,
                  onDismiss: () => setState(() => _ctrl.compareError = null),
                ),
              ],

              const SizedBox(height: VoxstenTokens.space16),

              // Comparison Results Matrix / Columns
              if (report == null || report.runs.isEmpty)
                VoxEmptyState(
                  icon: VoxIconData.compare,
                  title: strings.compareEmptyTitle,
                  subtitle: strings.compareEmptySubtitle,
                )
              else
                _buildReportSection(report, allVariants, tokens, strings),
            ],
          ),
        ),
      ),
    );
  }

  Widget _buildVariantCheckTile({
    required VariantInfo variant,
    required bool sidecarReady,
    required VoxstenTokens tokens,
  }) {
    final requiresSidecar = variant.backend.toLowerCase().contains('sidecar');
    final missingSidecar = requiresSidecar && !sidecarReady;
    final available = variant.installed && !missingSidecar;
    final checked = _ctrl.compareSelectedVariants.contains(variant.id);
    final sizeMb = (variant.totalBytes / 1048576.0).round();

    return Container(
      padding: const EdgeInsets.symmetric(
        horizontal: VoxstenTokens.space12,
        vertical: VoxstenTokens.space8,
      ),
      decoration: BoxDecoration(
        color: checked
            ? tokens.accentFill.withValues(alpha: tokens.isDark ? 0.18 : 0.08)
            : tokens.surface2,
        borderRadius: BorderRadius.circular(tokens.radiusSm),
        border: Border.all(color: checked ? tokens.accentFill : tokens.border),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          VoxCheckbox(
            value: checked,
            enabled: available && !_ctrl.compareBusy,
            onChanged: (_) => _ctrl.toggleCompareVariant(variant.id),
            label: variant.displayName.isNotEmpty
                ? variant.displayName
                : variant.precision.toUpperCase(),
          ),
          const SizedBox(width: VoxstenTokens.space8),
          if (!variant.installed)
            VoxBadge(
              label: _ctrl.tr(
                'Не установлена · $sizeMb МБ',
                'Not installed · $sizeMb MB',
              ),
              tone: VoxBadgeTone.warn,
              icon: VoxIconData.download,
            )
          else if (missingSidecar)
            VoxBadge(
              label: _ctrl.tr('Требуется Sidecar', 'Sidecar required'),
              tone: VoxBadgeTone.warn,
              icon: VoxIconData.warning,
            )
          else
            VoxBadge(
              label: variant.precision.toUpperCase(),
              tone: VoxBadgeTone.neutral,
              monospace: true,
            ),
        ],
      ),
    );
  }

  Widget _buildReportSection(
    CompareReport report,
    List<VariantInfo> allVariants,
    VoxstenTokens tokens,
    VoxStrings strings,
  ) {
    final baselineTranscript = report.runs.first.transcript;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        VxEyebrow(_ctrl.tr('Результаты рядом', 'Results side by side')),
        Text(
          _ctrl.tr(
            'Первый вариант используется как основа при подсветке различий. Технические показатели скрыты в сведениях об обработке.',
            'The first version is the baseline for highlighted differences. Technical metrics stay inside processing details.',
          ),
          style: TextStyle(
            fontSize: 12.5,
            height: 1.4,
            color: tokens.textMuted,
          ),
        ),
        const SizedBox(height: VoxstenTokens.space12),

        // Summary Timing Bar
        Padding(
          padding: const EdgeInsets.only(bottom: VoxstenTokens.space12),
          child: Wrap(
            spacing: VoxstenTokens.space8,
            runSpacing: VoxstenTokens.space8,
            children: <Widget>[
              VoxBadge(
                label:
                    '${_ctrl.tr('Аудио', 'Audio')}: ${report.audioSeconds.toStringAsFixed(2)} s',
                tone: VoxBadgeTone.neutral,
                icon: VoxIconData.clock,
                monospace: true,
              ),
              VoxBadge(
                label:
                    '${_ctrl.tr('Весь прогон', 'Total wall time')}: ${report.elapsedSeconds.toStringAsFixed(2)} s',
                tone: VoxBadgeTone.accent,
                icon: VoxIconData.waveform,
                monospace: true,
              ),
            ],
          ),
        ),

        // Responsive Multi-Column vs Narrow Column Switcher
        LayoutBuilder(
          builder: (context, constraints) {
            final isWide = constraints.maxWidth >= 780.0;
            if (isWide) {
              return Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  for (
                    var idx = 0;
                    idx < report.runs.length;
                    idx++
                  ) ...<Widget>[
                    if (idx > 0) const SizedBox(width: VoxstenTokens.space12),
                    Expanded(
                      child: _buildRunColumnCard(
                        run: report.runs[idx],
                        index: idx,
                        baselineTranscript: baselineTranscript,
                        allVariants: allVariants,
                        tokens: tokens,
                        strings: strings,
                      ),
                    ),
                  ],
                ],
              );
            }

            final safeIdx = _activeColumnIndex.clamp(0, report.runs.length - 1);
            return Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: <Widget>[
                VoxSegmented<int>(
                  value: safeIdx,
                  onChanged: (idx) => setState(() => _activeColumnIndex = idx),
                  options: <VoxSegmentOption<int>>[
                    for (var idx = 0; idx < report.runs.length; idx++)
                      VoxSegmentOption<int>(
                        value: idx,
                        label: _displayNameForVariant(
                          report.runs[idx].variantId,
                          allVariants,
                        ),
                      ),
                  ],
                ),
                const SizedBox(height: VoxstenTokens.space12),
                _buildRunColumnCard(
                  run: report.runs[safeIdx],
                  index: safeIdx,
                  baselineTranscript: baselineTranscript,
                  allVariants: allVariants,
                  tokens: tokens,
                  strings: strings,
                ),
              ],
            );
          },
        ),
      ],
    );
  }

  String _displayNameForVariant(
    String variantId,
    List<VariantInfo> allVariants,
  ) {
    final found = allVariants.where((v) => v.id == variantId).firstOrNull;
    if (found != null && found.displayName.isNotEmpty) {
      return found.displayName;
    }
    return variantId;
  }

  Widget _buildRunColumnCard({
    required ModelRun run,
    required int index,
    required String baselineTranscript,
    required List<VariantInfo> allVariants,
    required VoxstenTokens tokens,
    required VoxStrings strings,
  }) {
    final title = _displayNameForVariant(run.variantId, allVariants);
    final showDiffHere =
        _ctrl.compareShowDiff &&
        index > 0 &&
        baselineTranscript.trim().isNotEmpty &&
        run.transcript.trim().isNotEmpty;
    final detailsOpen = _expandedDetails.contains(run.variantId);

    return Container(
      padding: const EdgeInsets.all(VoxstenTokens.space16),
      decoration: BoxDecoration(
        color: tokens.surface,
        borderRadius: BorderRadius.circular(tokens.radiusMd),
        border: Border.all(color: tokens.border),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          // Column Header
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceBetween,
            children: <Widget>[
              Expanded(
                child: Text(
                  title,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(
                    fontSize: 14.5,
                    fontWeight: FontWeight.w600,
                    color: tokens.text,
                  ),
                ),
              ),
              const SizedBox(width: VoxstenTokens.space8),
              Text(
                '${_ctrl.tr('Обработка', 'Process')}: ${run.processSeconds.toStringAsFixed(2)} s',
                style: tokens.tabularMonoStyle(
                  fontSize: 11.5,
                  color: tokens.textMuted,
                ),
              ),
            ],
          ),
          const SizedBox(height: VoxstenTokens.space12),

          // Transcript / Word-Diff Prose Container
          Container(
            constraints: const BoxConstraints(
              minHeight: 140.0,
              maxHeight: 340.0,
            ),
            padding: const EdgeInsets.all(VoxstenTokens.space12),
            decoration: BoxDecoration(
              color: tokens.surface2,
              borderRadius: BorderRadius.circular(tokens.radiusSm),
              border: Border.all(color: tokens.border),
            ),
            child: SingleChildScrollView(
              child: showDiffHere
                  ? _buildWordDiffRichText(
                      baselineTranscript,
                      run.transcript,
                      tokens,
                    )
                  : SelectableText(
                      run.transcript.trim().isNotEmpty
                          ? run.transcript
                          : _ctrl.tr(
                              'Речь не распознана.',
                              'No speech recognized.',
                            ),
                      style: TextStyle(
                        fontSize: 13.5,
                        color: run.transcript.trim().isNotEmpty
                            ? tokens.text
                            : tokens.textMuted,
                        height: 1.48,
                      ),
                    ),
            ),
          ),
          const SizedBox(height: VoxstenTokens.space12),

          // Per-variant Copy & Save TXT actions
          Wrap(
            spacing: VoxstenTokens.space8,
            runSpacing: VoxstenTokens.space8,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: <Widget>[
              VoxButton.secondary(
                height: 30.0,
                icon: VoxIconData.copy,
                label: _ctrl.tr('Копировать', 'Copy'),
                onPressed: run.transcript.trim().isEmpty
                    ? null
                    : () => _ctrl.copyText(run.transcript),
              ),
              VoxButton.secondary(
                height: 30.0,
                icon: VoxIconData.download,
                label: _ctrl.tr('Сохранить TXT', 'Save TXT'),
                onPressed: run.transcript.trim().isEmpty
                    ? null
                    : () => _saveVariantTxt(run),
              ),
              if (_savedVariantId == run.variantId)
                VoxBadge(
                  label: _ctrl.tr('Сохранено', 'Saved'),
                  tone: VoxBadgeTone.ok,
                  icon: VoxIconData.ok,
                ),
            ],
          ),
          const SizedBox(height: VoxstenTokens.space8),

          // Collapsible Technical Details
          Align(
            alignment: Alignment.centerLeft,
            child: VoxButton.ghost(
              height: 26.0,
              padding: const EdgeInsets.symmetric(
                horizontal: VoxstenTokens.space4,
              ),
              icon: detailsOpen
                  ? VoxIconData.chevronUp
                  : VoxIconData.chevronDown,
              label: _ctrl.tr('Сведения об обработке', 'Processing details'),
              onPressed: () {
                setState(() {
                  if (detailsOpen) {
                    _expandedDetails.remove(run.variantId);
                  } else {
                    _expandedDetails.add(run.variantId);
                  }
                });
              },
            ),
          ),
          if (detailsOpen) ...<Widget>[
            const SizedBox(height: VoxstenTokens.space8),
            Container(
              padding: const EdgeInsets.all(VoxstenTokens.space8),
              decoration: BoxDecoration(
                color: tokens.surface2,
                borderRadius: BorderRadius.circular(tokens.radiusSm),
                border: Border.all(color: tokens.border),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  Text(
                    '${run.variantId}${run.provider.isNotEmpty ? ' · ${run.provider}' : ''}${run.deviceName.isNotEmpty ? ' · ${run.deviceName}' : ''}',
                    style: tokens.tabularMonoStyle(
                      fontSize: 11.5,
                      fontWeight: FontWeight.w600,
                      color: tokens.text,
                    ),
                  ),
                  const SizedBox(height: 4.0),
                  Text(
                    '${strings.compareMetricLoad}: ${run.loadSeconds.toStringAsFixed(2)} s · ${strings.compareMetricProcess}: ${run.processSeconds.toStringAsFixed(2)} s · RTF ${run.realTimeFactor?.toStringAsFixed(2) ?? '—'}',
                    style: tokens.tabularMonoStyle(
                      fontSize: 11.5,
                      color: tokens.textMuted,
                    ),
                  ),
                  if (run.peakVramMb != null || run.gpuNodes > 0) ...<Widget>[
                    const SizedBox(height: 2.0),
                    Text(
                      '${run.peakVramMb != null ? 'VRAM ${run.peakVramMb} MB · ' : ''}GPU/CPU ${run.gpuNodes}/${run.cpuNodes}',
                      style: tokens.tabularMonoStyle(
                        fontSize: 11.5,
                        color: tokens.textMuted,
                      ),
                    ),
                  ],
                  if (run.fallbackReason != null &&
                      run.fallbackReason!.isNotEmpty) ...<Widget>[
                    const SizedBox(height: 4.0),
                    Text(
                      run.fallbackReason!,
                      style: TextStyle(fontSize: 11.5, color: tokens.warn),
                    ),
                  ],
                  if (run.wordErrorRate != null &&
                      run.characterErrorRate != null) ...<Widget>[
                    const SizedBox(height: 4.0),
                    Text(
                      'WER ${(run.wordErrorRate! * 100.0).toStringAsFixed(1)}% · CER ${(run.characterErrorRate! * 100.0).toStringAsFixed(1)}%',
                      style: tokens.tabularMonoStyle(
                        fontSize: 11.5,
                        fontWeight: FontWeight.w600,
                        color: tokens.accentText,
                      ),
                    ),
                  ] else if (run.scoringSkipped) ...<Widget>[
                    const SizedBox(height: 4.0),
                    Text(
                      _ctrl.tr(
                        'WER/CER не рассчитаны: эталон пуст после нормализации или слишком длинный.',
                        'WER/CER were not computed: normalized reference is empty or too long.',
                      ),
                      style: TextStyle(fontSize: 11.5, color: tokens.textMuted),
                    ),
                  ],
                ],
              ),
            ),
          ],
        ],
      ),
    );
  }

  Widget _buildWordDiffRichText(
    String baseText,
    String candidateText,
    VoxstenTokens tokens,
  ) {
    final diffTokens = diffWords(baseText, candidateText);
    return SelectableText.rich(
      TextSpan(
        children: <InlineSpan>[
          for (final tok in diffTokens) ...<InlineSpan>[
            TextSpan(
              text: tok.word,
              style: switch (tok.kind) {
                DiffKind.same => TextStyle(
                  fontSize: 13.5,
                  color: tokens.text,
                  height: 1.48,
                ),
                DiffKind.added => TextStyle(
                  fontSize: 13.5,
                  color: tokens.ok,
                  backgroundColor: tokens.ok.withValues(alpha: 0.16),
                  fontWeight: FontWeight.w600,
                  height: 1.48,
                ),
                DiffKind.removed => TextStyle(
                  fontSize: 13.5,
                  color: tokens.danger,
                  backgroundColor: tokens.danger.withValues(alpha: 0.14),
                  decoration: TextDecoration.lineThrough,
                  height: 1.48,
                ),
              },
            ),
            const TextSpan(text: ' '),
          ],
        ],
      ),
    );
  }
}
