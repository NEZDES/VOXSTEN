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

/// Choice-led capture surface used by the consumer home workspace.
///
/// Advanced routing remains available, but the primary path is deliberately
/// small: choose a valid source, optionally name the session, and listen.
class CaptureConsole extends StatefulWidget {
  const CaptureConsole({
    super.key,
    required this.controller,
    this.onOpenSettings,
  });

  final VoxstenController controller;
  final void Function(SettingsSection? section)? onOpenSettings;

  @override
  State<CaptureConsole> createState() => _CaptureConsoleState();
}

class _CaptureConsoleState extends State<CaptureConsole> {
  late final TextEditingController _nameController;
  bool _optionsOpen = false;

  VoxstenController get _controller => widget.controller;

  @override
  void initState() {
    super.initState();
    _nameController = TextEditingController(text: _controller.liveSessionName);
  }

  @override
  void dispose() {
    _nameController.dispose();
    super.dispose();
  }

  void _openSettings([SettingsSection? section]) {
    final callback = widget.onOpenSettings;
    if (callback != null) {
      callback(section);
    } else {
      _controller.openSettings(section);
    }
  }

  void _selectSource(String source) {
    if (_controller.isRecording ||
        _controller.liveFinalizing ||
        (source == 'application' && !_controller.appCaptureSupported)) {
      return;
    }
    _controller.setHomeSource(source);
    if (source != 'microphone') {
      _controller.setHomeMixMic(false);
    }
    if (source == 'application') {
      unawaited(_controller.refreshCaptureApps());
    }
  }

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final live = _controller.isRecording || _controller.liveFinalizing;

    return Container(
      key: const ValueKey<String>('capture-console'),
      decoration: BoxDecoration(
        color: tokens.surface2,
        border: Border.all(color: tokens.border),
        borderRadius: BorderRadius.circular(20),
      ),
      clipBehavior: Clip.antiAlias,
      child: AnimatedSwitcher(
        duration: tokens.motionDuration(context),
        child: _controller.androidRecordingSupported
            ? _controller.androidCaptureOpen
                  ? _buildAndroidCapture(context, tokens, strings)
                  : _buildAndroidCaptureSetup(context, tokens, strings)
            : !_controller.liveCaptureSupported
            ? _buildImportOnlyCapture(context, tokens, strings)
            : live
            ? _buildLiveCapture(context, tokens, strings)
            : _buildCaptureSetup(context, tokens, strings),
      ),
    );
  }

  Widget _buildAndroidCaptureSetup(
    BuildContext context,
    VoxstenTokens tokens,
    VoxStrings strings,
  ) {
    final error = _controller.androidCaptureError;
    final primary = VxButton(
      key: const ValueKey<String>('capture-primary'),
      label: _controller.androidCapturePermissionDenied
          ? strings.tr('Разрешить микрофон', 'Allow microphone')
          : strings.recordStart,
      icon: VoxIconData.mic,
      kind: VxButtonKind.primary,
      expand: true,
      onPressed: () => unawaited(_controller.startAndroidRecording()),
    );
    final import = VxButton(
      key: const ValueKey<String>('home-import'),
      label: strings.consumerImport,
      icon: VoxIconData.upload,
      tooltip: strings.consumerImportHint,
      expand: true,
      onPressed: () => unawaited(_controller.pickAndEnqueueMediaFiles()),
    );

    return Padding(
      key: const ValueKey<String>('capture-setup'),
      padding: const EdgeInsets.all(20),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Text(
            strings.tr('ЗАПИСЬ ИЛИ ИМПОРТ', 'RECORD OR IMPORT'),
            style: VxType.eyebrow(tokens, color: tokens.accentText),
          ),
          const SizedBox(height: 12),
          LayoutBuilder(
            builder: (context, constraints) {
              if (constraints.maxWidth < 300) {
                return Column(
                  children: <Widget>[
                    primary,
                    const SizedBox(height: 8),
                    import,
                  ],
                );
              }
              return Row(
                children: <Widget>[
                  Expanded(child: primary),
                  const SizedBox(width: 10),
                  Expanded(child: import),
                ],
              );
            },
          ),
          if (_controller.canImportSharedAudio) ...<Widget>[
            const SizedBox(height: 8),
            VxButton(
              key: const ValueKey<String>('home-import-shared'),
              label: strings.tr(
                'Импортировать переданное аудио',
                'Import shared audio',
              ),
              icon: VoxIconData.upload,
              expand: true,
              onPressed: () => unawaited(_controller.importSharedAudio()),
            ),
          ],
          if (error != null) ...<Widget>[
            const SizedBox(height: 12),
            VxNotice(tone: VxTone.danger, message: error),
          ],
          const SizedBox(height: 12),
          Text(
            strings.tr(
              'Запись ведётся только на видимом экране в WAV 16 кГц, моно.',
              'Records only while visible to a 16 kHz mono WAV.',
            ),
            style: VxType.small(tokens),
          ),
        ],
      ),
    );
  }

  Widget _buildAndroidCapture(
    BuildContext context,
    VoxstenTokens tokens,
    VoxStrings strings,
  ) {
    final starting = _controller.androidCaptureStarting;
    final stopping = _controller.androidCaptureStopping;
    final backgrounded = _controller.androidCaptureBackgrounded;
    final retry = _controller.androidCaptureCommitRetry;
    final queueRetry = _controller.androidCaptureQueueRetry;
    final durationLimitReached = _controller.androidCaptureDurationLimitReached;
    final stopped = queueRetry || retry || backgrounded || durationLimitReached;
    final error = _controller.androidCaptureError;
    final status = starting
        ? strings.tr('ПОДГОТОВКА МИКРОФОНА', 'PREPARING MICROPHONE')
        : queueRetry
        ? strings.tr('WAV СОХРАНЁН · НЕТ В ОЧЕРЕДИ', 'WAV SAVED · NOT QUEUED')
        : retry
        ? strings.tr('СОХРАНЕНИЕ НЕ УДАЛОСЬ', 'SAVE FAILED')
        : durationLimitReached
        ? strings.tr('ДОСТИГНУТ ПРЕДЕЛ ДЛИТЕЛЬНОСТИ', 'DURATION LIMIT REACHED')
        : backgrounded
        ? strings.tr('ЗАПИСЬ ОСТАНОВЛЕНА', 'RECORDING STOPPED')
        : stopping
        ? strings.tr('ЗАВЕРШЕНИЕ ЗАПИСИ', 'FINISHING RECORDING')
        : strings.consumerRecordingLive;

    return Padding(
      key: const ValueKey<String>('capture-live'),
      padding: const EdgeInsets.all(24),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          VoxBadge(
            label: status,
            tone: stopped ? VoxBadgeTone.warn : VoxBadgeTone.accent,
            icon: starting || (stopping && !stopped)
                ? VoxIconData.clock
                : stopped
                ? VoxIconData.warning
                : VoxIconData.record,
          ),
          const SizedBox(height: 28),
          Text(
            VoxStrings.formatTimecode(_controller.androidCaptureElapsedSeconds),
            key: const ValueKey<String>('capture-live-timer'),
            style: VxType.numeral(tokens, size: 64),
          ),
          const SizedBox(height: 12),
          Text(
            strings.tr(
              'Микрофон · WAV, 16 кГц, моно',
              'Microphone · 16 kHz mono WAV',
            ),
            style: VxType.body(tokens),
          ),
          if (starting) ...<Widget>[
            const SizedBox(height: 18),
            Text(
              strings.tr(
                'Разрешите доступ к микрофону, если Android покажет запрос.',
                'Allow microphone access if Android shows a permission request.',
              ),
              style: VxType.body(tokens),
            ),
          ],
          if (backgrounded && !retry && !queueRetry && !stopping) ...<Widget>[
            const SizedBox(height: 18),
            Text(
              strings.tr(
                'Запись остановлена, когда VØXSTEN покинул экран. Нажмите «Завершить», чтобы сохранить WAV, или отмените запись.',
                'Recording stopped when VØXSTEN left the screen. Finish to save the WAV, or cancel the take.',
              ),
              style: VxType.body(tokens),
            ),
          ],
          if (error != null) ...<Widget>[
            const SizedBox(height: 18),
            VxNotice(tone: VxTone.danger, message: error),
          ],
          if (stopping) ...<Widget>[
            const SizedBox(height: 18),
            const VxProgressLine(),
          ],
          const SizedBox(height: 28),
          Wrap(
            spacing: 10,
            runSpacing: 10,
            children: <Widget>[
              if (!starting)
                queueRetry
                    ? VxButton.primary(
                        key: const ValueKey<String>('capture-retry-queue'),
                        label: strings.tr(
                          'Повторить добавление WAV',
                          'Retry adding WAV',
                        ),
                        icon: VoxIconData.refresh,
                        onPressed: stopping
                            ? null
                            : () =>
                                  unawaited(_controller.stopAndroidRecording()),
                      )
                    : retry
                    ? VxButton.primary(
                        key: const ValueKey<String>('capture-retry-stop'),
                        label: strings.tr(
                          'Повторить сохранение',
                          'Retry saving',
                        ),
                        icon: VoxIconData.refresh,
                        onPressed: stopping
                            ? null
                            : () =>
                                  unawaited(_controller.stopAndroidRecording()),
                      )
                    : VxButton.primary(
                        key: const ValueKey<String>('capture-finish'),
                        label: strings.consumerFinishRecording,
                        icon: VoxIconData.stop,
                        onPressed: stopping
                            ? null
                            : () =>
                                  unawaited(_controller.stopAndroidRecording()),
                      ),
              if (!queueRetry)
                VxButton(
                  key: const ValueKey<String>('capture-cancel'),
                  label: strings.tr('Отменить запись', 'Cancel take'),
                  icon: VoxIconData.close,
                  kind: VxButtonKind.quiet,
                  onPressed: stopping
                      ? null
                      : () => unawaited(_controller.cancelAndroidRecording()),
                ),
            ],
          ),
        ],
      ),
    );
  }

  Widget _buildImportOnlyCapture(
    BuildContext context,
    VoxstenTokens tokens,
    VoxStrings strings,
  ) {
    return Padding(
      key: const ValueKey<String>('capture-setup'),
      padding: const EdgeInsets.all(20),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Text(
            strings.tr('ИМПОРТ АУДИО', 'IMPORT AUDIO'),
            style: VxType.eyebrow(tokens, color: tokens.accentText),
          ),
          const SizedBox(height: 12),
          VxButton(
            key: const ValueKey<String>('home-import'),
            label: strings.consumerImport,
            icon: VoxIconData.upload,
            tooltip: strings.consumerImportHint,
            expand: true,
            onPressed: () => unawaited(_controller.pickAndEnqueueMediaFiles()),
          ),
          if (_controller.canImportSharedAudio) ...<Widget>[
            const SizedBox(height: 8),
            VxButton(
              key: const ValueKey<String>('home-import-shared'),
              label: strings.tr(
                'Импортировать переданное аудио',
                'Import shared audio',
              ),
              icon: VoxIconData.upload,
              tooltip: strings.tr(
                'Добавить аудио, переданное из другого приложения',
                'Add audio shared from another app',
              ),
              expand: true,
              onPressed: () => unawaited(_controller.importSharedAudio()),
            ),
          ],
          const SizedBox(height: 12),
          Text(
            strings.tr(
              'Запись на этом устройстве пока недоступна. Импортируйте аудиофайл для расшифровки.',
              'Live recording is not available on this device yet. Import an audio file to transcribe it.',
            ),
            style: VxType.small(tokens),
          ),
        ],
      ),
    );
  }

  Widget _buildCaptureSetup(
    BuildContext context,
    VoxstenTokens tokens,
    VoxStrings strings,
  ) {
    final source =
        _controller.homeSource == 'system' ||
            (_controller.homeSource == 'application' &&
                _controller.appCaptureSupported)
        ? _controller.homeSource
        : 'microphone';
    final needsApplication =
        _controller.appCaptureSupported &&
        _controller.liveSource.needsApplication;
    final usesMicrophone = _controller.liveSource.usesMicrophone;
    final applicationValid =
        !needsApplication || _controller.selectedCaptureApp != null;
    final microphoneValid =
        !usesMicrophone || _controller.selectedMicrophone.isNotEmpty;
    final model = _controller.modelStatus;
    final modelReady = model.installed && !model.downloading;
    final canStart =
        modelReady &&
        applicationValid &&
        microphoneValid &&
        (!needsApplication || !_controller.appsLoading);
    final primaryLabel = model.downloading
        ? strings.modelCancelDownloadAction
        : !model.installed
        ? strings.tr(
            model.error == null ? 'Скачать модель' : 'Повторить загрузку',
            model.error == null ? 'Download model' : 'Retry download',
          )
        : strings.recordStart;
    final VoidCallback? primaryAction = model.downloading
        ? () => unawaited(_controller.cancelBaseModelDownload())
        : !model.installed
        ? () => unawaited(_controller.startBaseModelDownload())
        : canStart
        ? () => unawaited(_controller.startLiveCapture())
        : null;
    final primary = VxButton(
      key: const ValueKey<String>('capture-primary'),
      label: primaryLabel,
      icon: model.downloading
          ? VoxIconData.close
          : model.installed
          ? VoxIconData.record
          : VoxIconData.download,
      kind: model.downloading ? VxButtonKind.danger : VxButtonKind.primary,
      expand: true,
      onPressed: primaryAction,
    );
    final import = VxButton(
      key: const ValueKey<String>('home-import'),
      label: strings.consumerImport,
      icon: VoxIconData.upload,
      tooltip: strings.consumerImportHint,
      expand: true,
      onPressed: () => unawaited(_controller.pickAndEnqueueMediaFiles()),
    );

    return Padding(
      key: const ValueKey<String>('capture-setup'),
      padding: const EdgeInsets.all(20),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Text(
            strings.tr('ЗАПИСЬ ИЛИ ИМПОРТ', 'RECORD OR IMPORT'),
            style: VxType.eyebrow(tokens, color: tokens.accentText),
          ),
          const SizedBox(height: 12),
          LayoutBuilder(
            builder: (context, constraints) {
              if (constraints.maxWidth < 300) {
                return Column(
                  children: <Widget>[
                    primary,
                    const SizedBox(height: 8),
                    import,
                  ],
                );
              }
              return Row(
                children: <Widget>[
                  Expanded(child: primary),
                  const SizedBox(width: 10),
                  Expanded(child: import),
                ],
              );
            },
          ),
          if (!modelReady) ...<Widget>[
            const SizedBox(height: 14),
            Container(
              key: const ValueKey<String>('capture-model-download'),
              padding: const EdgeInsets.all(12),
              decoration: BoxDecoration(
                color: tokens.surface,
                border: Border.all(color: tokens.border),
                borderRadius: BorderRadius.circular(10),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  Text(
                    model.downloading
                        ? strings.tr(
                            'Загрузка модели по умолчанию…',
                            'Downloading the default model…',
                          )
                        : model.error != null
                        ? strings.tr(
                            'Загрузка не завершена. Повторите или выберите другую модель.',
                            'The download did not finish. Retry or choose another model.',
                          )
                        : strings.consumerModelNeeded,
                    style: VxType.small(tokens),
                  ),
                  if (model.downloading) ...<Widget>[
                    const SizedBox(height: 10),
                    VxProgressLine(
                      value: model.totalBytes > 0
                          ? (model.downloadedBytes / model.totalBytes)
                                .clamp(0.0, 1.0)
                                .toDouble()
                          : null,
                    ),
                    const SizedBox(height: 8),
                    Text(
                      model.totalBytes > 0
                          ? '${(model.downloadedBytes / 1048576).round()} / ${(model.totalBytes / 1048576).round()} MB'
                          : strings.tr(
                              'Подготовка загрузки…',
                              'Preparing download…',
                            ),
                      style: VxType.mono(tokens, size: 11),
                    ),
                  ],
                  if (model.error != null && !model.downloading) ...<Widget>[
                    const SizedBox(height: 8),
                    Text(
                      model.error!,
                      style: VxType.small(tokens, color: tokens.danger),
                    ),
                  ],
                  if (!model.downloading) ...<Widget>[
                    const SizedBox(height: 6),
                    VxButton.quiet(
                      dense: true,
                      label: strings.consumerChooseModel,
                      onPressed: () => _openSettings(SettingsSection.models),
                    ),
                  ],
                ],
              ),
            ),
          ],
          const SizedBox(height: 20),
          const VxRule(),
          const SizedBox(height: 18),
          LayoutBuilder(
            builder: (context, constraints) => Text(
              strings.consumerCaptureTitle,
              // Stays below the page hero so one heading leads per screen.
              style: VxType.headline(
                tokens,
                size: constraints.maxWidth < 400 ? 19 : 20,
              ),
            ),
          ),
          const SizedBox(height: 6),
          Text(strings.consumerCaptureSubtitle, style: VxType.small(tokens)),
          const SizedBox(height: 16),
          LayoutBuilder(
            builder: (context, constraints) {
              final compact = constraints.maxWidth < 580;
              final choices = <Widget>[
                _SourceChoice(
                  key: const ValueKey<String>('source-microphone'),
                  compact: compact,
                  icon: VoxIconData.mic,
                  label: strings.sourceMicrophone,
                  hint: strings.consumerSourceMicHint,
                  selected: source == 'microphone',
                  onTap: () => _selectSource('microphone'),
                ),
                _SourceChoice(
                  key: const ValueKey<String>('source-system'),
                  compact: compact,
                  icon: VoxIconData.systemAudio,
                  label: strings.sourceSystem,
                  hint: strings.consumerSourceSystemHint,
                  selected: source == 'system',
                  onTap: () => _selectSource('system'),
                ),
                if (_controller.appCaptureSupported)
                  _SourceChoice(
                    key: const ValueKey<String>('source-application'),
                    compact: compact,
                    icon: VoxIconData.appWindow,
                    label: strings.sourceApplication,
                    hint: strings.consumerSourceApplicationHint,
                    selected: source == 'application',
                    onTap: () => _selectSource('application'),
                  ),
              ];
              if (compact) {
                return Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    for (var i = 0; i < choices.length; i++) ...<Widget>[
                      Expanded(child: choices[i]),
                      if (i < choices.length - 1) const SizedBox(width: 8),
                    ],
                  ],
                );
              }
              return Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  for (var i = 0; i < choices.length; i++) ...<Widget>[
                    Expanded(child: choices[i]),
                    if (i < choices.length - 1) const SizedBox(width: 10),
                  ],
                ],
              );
            },
          ),
          if (source != 'microphone') ...<Widget>[
            const SizedBox(height: 10),
            VxSwitchRow(
              key: const ValueKey<String>('capture-mix-microphone'),
              title: strings.consumerAddMicrophone,
              value: _controller.homeMixMic,
              onChanged: _controller.setHomeMixMic,
            ),
          ],
          const SizedBox(height: 16),
          if (needsApplication) ...<Widget>[
            _ApplicationPicker(controller: _controller),
            if (!applicationValid && !_controller.appsLoading) ...<Widget>[
              const SizedBox(height: 8),
              Text(
                strings.consumerApplicationRequired,
                key: const ValueKey<String>('application-required'),
                style: VxType.small(tokens, color: tokens.warn),
              ),
            ] else ...<Widget>[
              const SizedBox(height: 8),
              Text(
                strings.consumerApplicationHelp,
                style: VxType.small(tokens),
              ),
            ],
            const SizedBox(height: 18),
          ],
          if (usesMicrophone && _controller.microphones.isNotEmpty) ...<Widget>[
            Text(strings.micDeviceLabel, style: VxType.eyebrow(tokens)),
            const SizedBox(height: 8),
            Align(
              alignment: Alignment.centerLeft,
              child: VxMenu(
                key: const ValueKey<String>('capture-microphone-menu'),
                icon: VoxIconData.mic,
                tooltip: strings.micDeviceLabel,
                label: _controller.selectedMicrophone,
                items: _controller.microphones
                    .map(
                      (microphone) => VxMenuItem(
                        label: microphone,
                        onTap: () =>
                            _controller.setSelectedMicrophone(microphone),
                      ),
                    )
                    .toList(),
              ),
            ),
            const SizedBox(height: 18),
          ],
          VxTextField(
            key: const ValueKey<String>('capture-session-name'),
            controller: _nameController,
            label: strings.liveSessionNameLabel,
            hint: strings.liveSessionNamePlaceholder,
            onChanged: _controller.setLiveSessionName,
          ),
          const SizedBox(height: 12),
          VxPressable(
            key: const ValueKey<String>('capture-options-toggle'),
            onTap: () => setState(() => _optionsOpen = !_optionsOpen),
            builder: (context, state) => Padding(
              padding: const EdgeInsets.symmetric(vertical: 8),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[
                  VoxIcon(
                    _optionsOpen ? VoxIconData.chevronDown : VoxIconData.tune,
                    size: 16,
                    color: tokens.textMuted,
                  ),
                  const SizedBox(width: 8),
                  Text(
                    _optionsOpen
                        ? strings.consumerHideOptions
                        : strings.consumerRecordingOptions,
                    style: VxType.control(tokens, color: tokens.textMuted),
                  ),
                ],
              ),
            ),
          ),
          AnimatedSize(
            duration: tokens.motionDuration(context),
            alignment: Alignment.topLeft,
            child: _optionsOpen
                ? Padding(
                    padding: const EdgeInsets.only(top: 8),
                    child: _RecordingOptions(controller: _controller),
                  )
                : const SizedBox(width: double.infinity),
          ),
          if (_controller.appsError != null) ...<Widget>[
            const SizedBox(height: 12),
            VxNotice(tone: VxTone.danger, message: _controller.appsError!),
          ],
        ],
      ),
    );
  }

  Widget _buildLiveCapture(
    BuildContext context,
    VoxstenTokens tokens,
    VoxStrings strings,
  ) {
    final paused = _controller.isPaused;
    final finalizing = _controller.liveFinalizing;
    final source = _controller.liveStatus?.source ?? _controller.liveSource;

    return Padding(
      key: const ValueKey<String>('capture-live'),
      padding: const EdgeInsets.all(24),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              VoxBadge(
                label: finalizing
                    ? strings.recordFinalizing
                    : paused
                    ? strings.consumerRecordingPaused
                    : strings.consumerRecordingLive,
                tone: finalizing || paused
                    ? VoxBadgeTone.warn
                    : VoxBadgeTone.accent,
                icon: finalizing ? VoxIconData.clock : VoxIconData.record,
              ),
              const Spacer(),
              Text(
                capturePrivacyLabel(
                  strings,
                  _controller.externalSttConfig.enabled,
                ),
                style: VxType.small(tokens),
              ),
            ],
          ),
          const SizedBox(height: 28),
          Text(
            VoxStrings.formatTimecode(_controller.liveElapsedSeconds),
            key: const ValueKey<String>('capture-live-timer'),
            style: VxType.numeral(tokens, size: 64),
          ),
          const SizedBox(height: 12),
          Text(
            source.needsApplication
                ? _controller.selectedCaptureApp?.windowTitle ??
                      _controller.selectedCaptureApp?.name ??
                      strings.sourceApplication
                : source == LiveSource.microphone
                ? _controller.selectedMicrophone
                : strings.sourceSystem,
            style: VxType.body(tokens),
            overflow: TextOverflow.ellipsis,
          ),
          const SizedBox(height: 24),
          if (source.usesMicrophone) ...<Widget>[
            _LiveLevel(
              label: strings.micDeviceLabel,
              value: _controller.micLevel,
            ),
            const SizedBox(height: 12),
          ],
          if (source.usesSystemOrApp)
            _LiveLevel(
              label: source.needsApplication
                  ? strings.sourceApplication
                  : strings.sourceSystem,
              value: _controller.systemLevel,
            ),
          if (_controller.captureHealthWarning != null) ...<Widget>[
            const SizedBox(height: 18),
            VxNotice(
              tone: VxTone.warn,
              message: _controller.captureHealthWarning!,
            ),
          ],
          if (finalizing) ...<Widget>[
            const SizedBox(height: 24),
            Text(strings.consumerFinalizingBody, style: VxType.body(tokens)),
            const SizedBox(height: 12),
            const VxProgressLine(),
          ] else ...<Widget>[
            const SizedBox(height: 28),
            Wrap(
              spacing: 10,
              runSpacing: 10,
              crossAxisAlignment: WrapCrossAlignment.center,
              children: <Widget>[
                VxButton(
                  key: const ValueKey<String>('capture-pause'),
                  label: paused ? strings.recordResume : strings.recordPause,
                  icon: paused ? VoxIconData.play : VoxIconData.pause,
                  kind: VxButtonKind.quiet,
                  onPressed: () =>
                      unawaited(_controller.togglePauseLiveCapture()),
                ),
                VxButton.primary(
                  key: const ValueKey<String>('capture-finish'),
                  label: strings.consumerFinishRecording,
                  icon: VoxIconData.stop,
                  onPressed: () => unawaited(_controller.stopLiveCapture()),
                ),
              ],
            ),
          ],
        ],
      ),
    );
  }
}

String capturePrivacyLabel(VoxStrings strings, bool externalSttEnabled) {
  return externalSttEnabled
      ? strings.tr('Внешняя расшифровка', 'External transcription')
      : strings.consumerLocalOnly;
}

String capturePrivacyDetail(VoxStrings strings, bool externalSttEnabled) {
  return externalSttEnabled
      ? strings.tr(
          'Внешняя расшифровка включена: аудио записей и импортированных файлов отправляется в настроенный сервис STT. Отключите его в настройках для локальной расшифровки.',
          'External STT is on: audio from recordings and imports is sent to your configured transcription service. Turn it off in Settings for local-only transcription.',
        )
      : strings.consumerLocalOnlyDetail;
}

class _SourceChoice extends StatelessWidget {
  const _SourceChoice({
    super.key,
    required this.compact,
    required this.icon,
    required this.label,
    required this.hint,
    required this.selected,
    required this.onTap,
  });

  final bool compact;
  final VoxIconData icon;
  final String label;
  final String hint;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    return VxPressable(
      onTap: onTap,
      selected: selected,
      builder: (context, state) => AnimatedContainer(
        duration: tokens.motionDuration(context),
        constraints: BoxConstraints(minHeight: compact ? 88 : 112),
        padding: EdgeInsets.all(compact ? 10 : 14),
        decoration: BoxDecoration(
          color: selected ? tokens.accentWash : tokens.surface,
          border: Border.all(
            color: state.focused
                ? tokens.focusRing
                : (selected ? tokens.accentFill : tokens.border),
            width: selected ? 1.4 : 1,
          ),
          borderRadius: BorderRadius.circular(12),
        ),
        child: compact
            ? Column(
                mainAxisAlignment: MainAxisAlignment.center,
                children: <Widget>[
                  Row(
                    mainAxisAlignment: MainAxisAlignment.center,
                    children: <Widget>[
                      VoxIcon(
                        icon,
                        size: 19,
                        color: selected ? tokens.accentText : tokens.textMuted,
                      ),
                      if (selected) ...<Widget>[
                        const SizedBox(width: 5),
                        VoxIcon(
                          VoxIconData.check,
                          size: 14,
                          color: tokens.accentText,
                        ),
                      ],
                    ],
                  ),
                  const SizedBox(height: 10),
                  Text(
                    label,
                    style: VxType.title(tokens, size: 12),
                    textAlign: TextAlign.center,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                  ),
                ],
              )
            : Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  Row(
                    children: <Widget>[
                      VoxIcon(
                        icon,
                        size: 20,
                        color: selected ? tokens.accentText : tokens.textMuted,
                      ),
                      const Spacer(),
                      if (selected)
                        VoxIcon(
                          VoxIconData.check,
                          size: 16,
                          color: tokens.accentText,
                        ),
                    ],
                  ),
                  const SizedBox(height: 14),
                  Text(label, style: VxType.title(tokens, size: 14)),
                  const SizedBox(height: 5),
                  Text(hint, style: VxType.small(tokens, size: 11.5)),
                ],
              ),
      ),
    );
  }
}

class _ApplicationPicker extends StatelessWidget {
  const _ApplicationPicker({required this.controller});

  final VoxstenController controller;

  @override
  Widget build(BuildContext context) {
    final strings = VoxStrings.of(context);
    final selected = controller.selectedCaptureApp;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Text(
          strings.consumerApplicationLabel,
          style: VxType.eyebrow(context.voxTokens),
        ),
        const SizedBox(height: 8),
        TextFormField(
          key: const ValueKey<String>('capture-application-search'),
          initialValue: controller.appSearch,
          onChanged: controller.setAppSearch,
          decoration: InputDecoration(
            hintText: strings.tr('Поиск приложений', 'Search applications'),
            // Same 16px/36px prefix slot as VxTextField instead of the
            // 48px Material default that dwarfed the icon.
            prefixIcon: const Padding(
              padding: EdgeInsets.only(left: 12, right: 8),
              child: VoxIcon(VoxIconData.search, size: 16),
            ),
            prefixIconConstraints: const BoxConstraints(minWidth: 36),
          ),
        ),
        const SizedBox(height: 8),
        Row(
          children: <Widget>[
            Expanded(
              child: Align(
                alignment: Alignment.centerLeft,
                child: VxMenu(
                  key: const ValueKey<String>('capture-application-menu'),
                  icon: VoxIconData.appWindow,
                  tooltip: strings.consumerApplicationLabel,
                  label: controller.appsLoading
                      ? strings.loadingLabel
                      : selected?.windowTitle ??
                            selected?.name ??
                            strings.consumerApplicationPlaceholder,
                  items: controller.filteredCaptureApps
                      .map(
                        (app) => VxMenuItem(
                          key: ValueKey<String>('capture-app-${app.pid}'),
                          label: app.windowTitle ?? app.name,
                          icon: app.audioActive ? VoxIconData.waveform : null,
                          onTap: () =>
                              controller.setSelectedCaptureAppPid(app.pid),
                        ),
                      )
                      .toList(),
                ),
              ),
            ),
            const SizedBox(width: 8),
            VxIconAction(
              key: const ValueKey<String>('capture-refresh-apps'),
              icon: VoxIconData.refresh,
              tooltip: strings.consumerRefresh,
              onPressed: controller.appsLoading
                  ? null
                  : () => unawaited(
                      controller.refreshCaptureApps(restoreLast: false),
                    ),
            ),
          ],
        ),
        const SizedBox(height: 6),
        VxSwitchRow(
          key: const ValueKey<String>('capture-show-all-apps'),
          title: strings.tr(
            'Показывать системные и фоновые приложения',
            'Show system and background applications',
          ),
          value: controller.showAllApps,
          onChanged: controller.setShowAllApps,
        ),
      ],
    );
  }
}

class _RecordingOptions extends StatelessWidget {
  const _RecordingOptions({required this.controller});

  final VoxstenController controller;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    return Container(
      padding: const EdgeInsets.all(16),
      decoration: BoxDecoration(
        color: tokens.surface,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: tokens.border),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          if (controller.liveSource.usesMicrophone) ...<Widget>[
            Row(
              children: <Widget>[
                Expanded(
                  child: Text(
                    strings.micGainLabel,
                    style: VxType.control(tokens),
                  ),
                ),
                Text(
                  '${controller.micGain.toStringAsFixed(1)}×',
                  style: VxType.mono(tokens, color: tokens.text),
                ),
              ],
            ),
            Slider(
              key: const ValueKey<String>('capture-mic-gain'),
              value: controller.micGain.clamp(0.5, 10.0).toDouble(),
              min: 0.5,
              max: 10,
              divisions: 19,
              label: '${controller.micGain.toStringAsFixed(1)}×',
              onChanged: (value) => unawaited(controller.setMicGain(value)),
            ),
            const SizedBox(height: 8),
          ],
          Text(strings.archiveFormatLabel, style: VxType.eyebrow(tokens)),
          const SizedBox(height: 8),
          Align(
            alignment: Alignment.centerLeft,
            child: VxMenu(
              key: const ValueKey<String>('capture-archive-format'),
              icon: VoxIconData.download,
              tooltip: strings.archiveFormatLabel,
              label: controller.archiveFormat.name.toUpperCase(),
              items: ArchiveFormat.values
                  .map(
                    (format) => VxMenuItem(
                      label: format.name.toUpperCase(),
                      onTap: () =>
                          unawaited(controller.setArchiveFormat(format)),
                    ),
                  )
                  .toList(),
            ),
          ),
        ],
      ),
    );
  }
}

class _LiveLevel extends StatelessWidget {
  const _LiveLevel({required this.label, required this.value});

  final String label;
  final double value;

  @override
  Widget build(BuildContext context) {
    // [VoxVuMeter] already escalates to the danger band above 88% of full scale.
    return VoxVuMeter(level: value, label: label, barHeight: 10.0);
  }
}
