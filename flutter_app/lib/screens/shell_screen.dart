import 'dart:async';

import 'package:flutter/material.dart';

import '../l10n/strings.dart';
import '../state/voxsten_controller.dart';
import '../theme/voxsten_logo.dart';
import '../theme/voxsten_tokens.dart';
import '../theme/vx_type.dart';
import '../widgets/vox_icons.dart';
import '../widgets/vox_primitives.dart';
import '../widgets/vx_kit.dart';
import 'compare_screen.dart';
import 'diagnostics_screen.dart';
import 'home_screen.dart';
import 'model_browser_screen.dart';
import 'product_workspace.dart';
import 'settings_screen.dart';
import 'speakers_screen.dart';
import 'transcript_workspace.dart';

/// Desktop breakpoint for the side navigation spine.
const double _kShellDesktopBreakpoint = 960.0;

/// Adaptive consumer shell. The production route keeps settings and compare
/// available while capture and reading share one focused vertical slice.
class ShellScreen extends StatefulWidget {
  const ShellScreen({super.key, required this.controller});

  final VoxstenController controller;

  @override
  State<ShellScreen> createState() => _ShellScreenState();
}

class _ShellScreenState extends State<ShellScreen> with WidgetsBindingObserver {
  VoxstenController get _controller => widget.controller;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (!_controller.androidRecordingSupported) return;
    switch (state) {
      case AppLifecycleState.resumed:
        _controller.noteAndroidRecordingResumed();
      case AppLifecycleState.paused:
      case AppLifecycleState.hidden:
      case AppLifecycleState.detached:
        _controller.noteAndroidRecordingBackgrounded();
      case AppLifecycleState.inactive:
        break;
    }
  }

  void _openSettings([SettingsSection? section]) {
    _controller.openSettings(section);
  }

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: _controller,
      builder: (context, _) {
        final tokens = context.voxTokens;
        final strings = VoxStrings.fromLocale(_controller.uiPrefs.locale);
        return VoxStringsScope(
          strings: strings,
          child: Scaffold(
            backgroundColor: tokens.bg,
            body: SafeArea(
              child: LayoutBuilder(
                builder: (context, constraints) {
                  final desktop =
                      constraints.maxWidth >= _kShellDesktopBreakpoint;
                  if (desktop) {
                    return Row(
                      children: <Widget>[
                        SizedBox(
                          width: 232,
                          child: _DesktopNavigation(
                            controller: _controller,
                            onOpenSettings: _openSettings,
                          ),
                        ),
                        const VxRule(vertical: true),
                        Expanded(child: _buildContent(desktop: true)),
                      ],
                    );
                  }
                  return Column(
                    children: <Widget>[
                      _CompactHeader(
                        controller: _controller,
                        onOpenSettings: _openSettings,
                      ),
                      Expanded(child: _buildContent(desktop: false)),
                      _CompactNavigation(controller: _controller),
                    ],
                  );
                },
              ),
            ),
          ),
        );
      },
    );
  }

  Widget _buildContent({required bool desktop}) {
    final strings = VoxStrings.of(context);
    final actionSection = _controller.errorActionSection;
    return Column(
      children: <Widget>[
        if (_controller.errorBanner != null)
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 12, 16, 0),
            child: VoxErrorBanner(
              key: const ValueKey<String>('shell-error-banner'),
              message: _controller.errorBanner!,
              onRetry: actionSection == null
                  ? null
                  : () {
                      _controller.clearError();
                      _openSettings(actionSection);
                    },
              onDismiss: _controller.clearError,
            ),
          ),
        if (_controller.primaryView != PrimaryView.home &&
            _controller.primaryView != PrimaryView.record &&
            (_controller.isRecording || _controller.liveFinalizing))
          _LiveActivityStrip(controller: _controller),
        Expanded(
          child: Stack(
            children: <Widget>[
              Positioned.fill(child: _buildPrimaryView(desktop: desktop)),
              if (_controller.settingsOpen)
                Positioned.fill(
                  child: GestureDetector(
                    // Mirrors VoxDialog.show(): dim, block, and dismiss on an
                    // outside tap so background controls cannot be hit blindly.
                    key: const ValueKey<String>('settings-barrier'),
                    behavior: HitTestBehavior.opaque,
                    onTap: _controller.closeSettings,
                    child: Semantics(
                      label: strings.a11yCloseDialog,
                      button: true,
                      child: const ColoredBox(color: Color(0x99000000)),
                    ),
                  ),
                ),
              if (_controller.settingsOpen)
                Positioned.fill(child: SettingsScreen(controller: _controller)),
              if (_controller.toastMessage != null && !_controller.settingsOpen)
                Positioned(
                  left: 20,
                  right: 20,
                  bottom: 20,
                  child: Center(
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: 620),
                      child: VxNotice(
                        key: const ValueKey<String>('shell-toast'),
                        message: _controller.toastMessage!,
                        tone: switch (_controller.toastTone) {
                          VoxBadgeTone.ok => VxTone.ok,
                          VoxBadgeTone.warn => VxTone.warn,
                          VoxBadgeTone.danger => VxTone.danger,
                          VoxBadgeTone.accent => VxTone.accent,
                          VoxBadgeTone.neutral => VxTone.neutral,
                        },
                        dismissLabel: strings.actionDismiss,
                        onDismiss: _controller.dismissToast,
                      ),
                    ),
                  ),
                ),
            ],
          ),
        ),
      ],
    );
  }

  Widget _buildPrimaryView({required bool desktop}) {
    return switch (_controller.primaryView) {
      PrimaryView.home => HomeScreen(
        controller: _controller,
        onOpenSettings: _openSettings,
      ),
      PrimaryView.record => RecordingScreen(
        controller: _controller,
        onOpenSettings: _openSettings,
      ),
      PrimaryView.importMedia => ImportScreen(controller: _controller),
      PrimaryView.queue => QueueScreen(controller: _controller),
      PrimaryView.models => ModelBrowserScreen(controller: _controller),
      PrimaryView.speakers => SpeakersScreen(controller: _controller),
      PrimaryView.diagnostics => DiagnosticsScreen(controller: _controller),
      PrimaryView.compare => CompareScreen(
        controller: _controller,
        onOpenSettings: _openSettings,
      ),
      PrimaryView.history => _buildLibraryWorkspace(desktop: desktop),
    };
  }

  Widget _buildLibraryWorkspace({required bool desktop}) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final hasDocument = _controller.selectedTranscription != null;
    return LayoutBuilder(
      builder: (context, constraints) {
        final split = constraints.maxWidth >= 860;
        if (!hasDocument) {
          if (!split) return LibraryPane(controller: _controller);
          return Row(
            children: <Widget>[
              SizedBox(width: 320, child: LibraryPane(controller: _controller)),
              const VxRule(vertical: true),
              Expanded(child: _LibraryWelcome(controller: _controller)),
            ],
          );
        }
        if (split) {
          return Row(
            children: <Widget>[
              SizedBox(
                width: constraints.maxWidth >= 1180 ? 304 : 272,
                child: LibraryPane(controller: _controller),
              ),
              const VxRule(vertical: true),
              Expanded(
                child: TranscriptWorkspace(
                  controller: _controller,
                  onOpenSettings: _openSettings,
                ),
              ),
            ],
          );
        }
        return Column(
          children: <Widget>[
            Container(
              height: 52,
              padding: const EdgeInsets.symmetric(horizontal: 8),
              decoration: BoxDecoration(
                color: tokens.surface2,
                border: Border(bottom: BorderSide(color: tokens.border)),
              ),
              child: Row(
                children: <Widget>[
                  VxIconAction(
                    key: const ValueKey<String>('transcript-back'),
                    icon: VoxIconData.chevronLeft,
                    tooltip: strings.consumerBackToLibrary,
                    onPressed: () => unawaited(_controller.selectRecording('')),
                  ),
                  const SizedBox(width: 6),
                  Expanded(
                    child: Text(
                      strings.consumerBackToLibrary,
                      style: VxType.control(tokens, color: tokens.textMuted),
                    ),
                  ),
                ],
              ),
            ),
            Expanded(
              child: TranscriptWorkspace(
                controller: _controller,
                onOpenSettings: _openSettings,
              ),
            ),
          ],
        );
      },
    );
  }
}

class _DesktopNavigation extends StatelessWidget {
  const _DesktopNavigation({
    required this.controller,
    required this.onOpenSettings,
  });

  final VoxstenController controller;
  final void Function(SettingsSection? section) onOpenSettings;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    return Container(
      color: tokens.surface2,
      padding: const EdgeInsets.fromLTRB(16, 24, 16, 18),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          const Padding(
            padding: EdgeInsets.symmetric(horizontal: 8),
            child: _Brand(),
          ),
          const SizedBox(height: 34),
          _DesktopNavItem(
            key: const ValueKey<String>('nav-create'),
            icon: VoxIconData.plus,
            label: strings.consumerNavCreate,
            selected: controller.primaryView == PrimaryView.home,
            onTap: () => controller.navigateTo(PrimaryView.home),
          ),
          const SizedBox(height: 4),
          _DesktopNavItem(
            key: const ValueKey<String>('nav-record'),
            icon: VoxIconData.mic,
            label: controller.tr('Запись', 'Record'),
            selected: controller.primaryView == PrimaryView.record,
            onTap: () => controller.navigateTo(PrimaryView.record),
          ),
          const SizedBox(height: 4),
          _DesktopNavItem(
            key: const ValueKey<String>('nav-import'),
            icon: VoxIconData.upload,
            label: controller.tr('Импорт', 'Import'),
            selected: controller.primaryView == PrimaryView.importMedia,
            onTap: () => controller.navigateTo(PrimaryView.importMedia),
          ),
          const SizedBox(height: 4),
          _DesktopNavItem(
            key: const ValueKey<String>('nav-queue'),
            icon: VoxIconData.waveform,
            label: strings.navQueue,
            selected: controller.primaryView == PrimaryView.queue,
            onTap: () => controller.navigateTo(PrimaryView.queue),
          ),
          const SizedBox(height: 4),
          _DesktopNavItem(
            key: const ValueKey<String>('nav-library'),
            icon: VoxIconData.history,
            label: strings.consumerNavLibrary,
            selected: controller.primaryView == PrimaryView.history,
            onTap: () => controller.navigateTo(PrimaryView.history),
          ),
          const SizedBox(height: 4),
          _DesktopNavItem(
            key: const ValueKey<String>('nav-speakers'),
            icon: VoxIconData.diarize,
            label: controller.tr('Спикеры', 'Speakers'),
            selected: controller.primaryView == PrimaryView.speakers,
            onTap: () => controller.navigateTo(PrimaryView.speakers),
          ),
          const SizedBox(height: 4),
          _DesktopNavItem(
            key: const ValueKey<String>('nav-models'),
            icon: VoxIconData.gpu,
            label: controller.tr('Модели', 'Models'),
            selected: controller.primaryView == PrimaryView.models,
            onTap: () => controller.navigateTo(PrimaryView.models),
          ),
          const SizedBox(height: 4),
          _DesktopNavItem(
            key: const ValueKey<String>('nav-compare'),
            icon: VoxIconData.compare,
            label: strings.consumerNavCompare,
            selected: controller.primaryView == PrimaryView.compare,
            onTap: () => controller.navigateTo(PrimaryView.compare),
          ),
          const SizedBox(height: 4),
          _DesktopNavItem(
            key: const ValueKey<String>('nav-diagnostics'),
            icon: VoxIconData.diagnostics,
            label: controller.tr('Диагностика', 'Diagnostics'),
            selected: controller.primaryView == PrimaryView.diagnostics,
            onTap: () => controller.navigateTo(PrimaryView.diagnostics),
          ),
          const Spacer(),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 8),
            child: Row(
              children: <Widget>[
                VoxIcon(
                  controller.externalSttConfig.enabled
                      ? VoxIconData.warning
                      : VoxIconData.ok,
                  size: 16,
                  color: controller.externalSttConfig.enabled
                      ? tokens.warn
                      : tokens.ok,
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(
                    controller.externalSttConfig.enabled
                        ? strings.tr(
                            'Внешнее распознавание',
                            'External transcription',
                          )
                        : strings.consumerLocalOnly,
                    style: VxType.small(tokens, size: 10.5),
                  ),
                ),
              ],
            ),
          ),
          const SizedBox(height: 16),
          const VxRule(),
          const SizedBox(height: 10),
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceAround,
            children: <Widget>[
              VxIconAction(
                key: const ValueKey<String>('shell-theme'),
                icon: VoxIconData.tune,
                tooltip: strings.consumerTheme,
                onPressed: () => unawaited(
                  controller.setThemePreference(
                    controller.uiPrefs.theme == 'light' ? 'dark' : 'light',
                  ),
                ),
              ),
              VxMenu(
                key: const ValueKey<String>('shell-language'),
                label: strings.locale.toUpperCase(),
                tooltip: strings.consumerLanguage,
                items: <VxMenuItem>[
                  VxMenuItem(
                    key: const ValueKey<String>('language-ru'),
                    label: strings.languageOptionRu,
                    onTap: () =>
                        unawaited(controller.setLocalePreference('ru')),
                  ),
                  VxMenuItem(
                    key: const ValueKey<String>('language-en'),
                    label: strings.languageOptionEn,
                    onTap: () =>
                        unawaited(controller.setLocalePreference('en')),
                  ),
                ],
              ),
              VxIconAction(
                key: const ValueKey<String>('shell-settings'),
                icon: VoxIconData.settings,
                tooltip: strings.navSettings,
                onPressed: () => onOpenSettings(null),
              ),
            ],
          ),
        ],
      ),
    );
  }
}

class _DesktopNavItem extends StatelessWidget {
  const _DesktopNavItem({
    super.key,
    required this.icon,
    required this.label,
    required this.selected,
    required this.onTap,
  });

  final VoxIconData icon;
  final String label;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    return VxPressable(
      onTap: onTap,
      selected: selected,
      semanticLabel: label,
      builder: (context, state) {
        final lit = state.hovered || selected;
        return AnimatedContainer(
          duration: tokens.motionDuration(context),
          height: 48,
          padding: const EdgeInsets.symmetric(horizontal: 12),
          decoration: BoxDecoration(
            color: selected ? tokens.accentWash : Colors.transparent,
            borderRadius: BorderRadius.circular(VoxstenTokens.radiusSmall),
          ),
          child: Row(
            children: <Widget>[
              VoxIcon(
                icon,
                size: 18,
                color: lit ? tokens.accentText : tokens.textMuted,
              ),
              const SizedBox(width: 11),
              Expanded(
                child: Text(
                  label,
                  style: VxType.control(
                    tokens,
                    size: 12.5,
                    color: lit ? tokens.text : tokens.textMuted,
                  ),
                  maxLines: 2,
                ),
              ),
            ],
          ),
        );
      },
    );
  }
}

class _CompactHeader extends StatelessWidget {
  const _CompactHeader({
    required this.controller,
    required this.onOpenSettings,
  });

  final VoxstenController controller;
  final void Function(SettingsSection? section) onOpenSettings;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    return Container(
      height: 62,
      padding: const EdgeInsets.fromLTRB(18, 8, 10, 8),
      decoration: BoxDecoration(
        color: tokens.surface2,
        border: Border(bottom: BorderSide(color: tokens.border)),
      ),
      child: Row(
        children: <Widget>[
          const Expanded(child: _Brand(compact: true)),
          if (controller.isRecording) ...<Widget>[
            Container(
              width: 8,
              height: 8,
              decoration: BoxDecoration(
                color: tokens.accentText,
                shape: BoxShape.circle,
              ),
            ),
            const SizedBox(width: 8),
          ],
          VxIconAction(
            key: const ValueKey<String>('shell-settings'),
            icon: VoxIconData.settings,
            tooltip: strings.navSettings,
            onPressed: () => onOpenSettings(null),
          ),
        ],
      ),
    );
  }
}

class _CompactNavigation extends StatelessWidget {
  const _CompactNavigation({required this.controller});

  final VoxstenController controller;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    return Container(
      key: const ValueKey<String>('consumer-compact-nav'),
      height: 68,
      decoration: BoxDecoration(
        color: tokens.surface2,
        border: Border(top: BorderSide(color: tokens.border)),
      ),
      child: Row(
        children: <Widget>[
          _CompactNavItem(
            key: const ValueKey<String>('nav-create'),
            icon: VoxIconData.plus,
            label: strings.consumerNavCreate,
            selected: controller.primaryView == PrimaryView.home,
            onTap: () => controller.navigateTo(PrimaryView.home),
          ),
          _CompactNavItem(
            key: const ValueKey<String>('nav-queue'),
            icon: VoxIconData.waveform,
            label: strings.navQueue,
            selected: controller.primaryView == PrimaryView.queue,
            onTap: () => controller.navigateTo(PrimaryView.queue),
          ),
          _CompactNavItem(
            key: const ValueKey<String>('nav-library'),
            icon: VoxIconData.history,
            label: strings.consumerNavLibrary,
            selected: controller.primaryView == PrimaryView.history,
            onTap: () => controller.navigateTo(PrimaryView.history),
          ),
          _CompactNavItem(
            key: const ValueKey<String>('nav-more'),
            icon: VoxIconData.tune,
            label: controller.tr('Ещё', 'More'),
            selected: controller.primaryView != PrimaryView.home &&
                controller.primaryView != PrimaryView.queue &&
                controller.primaryView != PrimaryView.history,
            onTap: () => _showMobileDestinations(context, controller),
          ),
        ],
      ),
    );
  }
}

class _CompactNavItem extends StatelessWidget {
  const _CompactNavItem({
    super.key,
    required this.icon,
    required this.label,
    required this.selected,
    required this.onTap,
  });

  final VoxIconData icon;
  final String label;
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
        builder: (context, state) {
          final lit = state.hovered || selected;
          return ColoredBox(
            color: selected ? tokens.accentWash : Colors.transparent,
            child: Column(
              mainAxisAlignment: MainAxisAlignment.center,
              children: <Widget>[
                VoxIcon(
                  icon,
                  size: 20,
                  color: lit ? tokens.accentText : tokens.textMuted,
                ),
                const SizedBox(height: 5),
                Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 3),
                  child: Text(
                    label,
                    style: VxType.control(
                      tokens,
                      size: 10,
                      color: lit ? tokens.text : tokens.textMuted,
                    ),
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
              ],
            ),
          );
        },
      ),
    );
  }
}

class _LiveActivityStrip extends StatelessWidget {
  const _LiveActivityStrip({required this.controller});

  final VoxstenController controller;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final finalizing = controller.liveFinalizing;
    return VxPressable(
      key: const ValueKey<String>('shell-live-activity'),
      onTap: () => controller.navigateTo(PrimaryView.home),
      semanticLabel: finalizing
          ? strings.recordFinalizing
          : strings.consumerRecordingLive,
      builder: (context, state) {
        return Container(
          height: 42,
          padding: const EdgeInsets.symmetric(horizontal: 16),
          color: tokens.accentWash,
          child: Row(
            children: <Widget>[
              VoxIcon(VoxIconData.record, size: 15, color: tokens.accentText),
              const SizedBox(width: 9),
              Expanded(
                child: Text(
                  finalizing
                      ? strings.recordFinalizing
                      : '${strings.consumerRecordingLive} · '
                            '${VoxStrings.formatTimecode(controller.liveElapsedSeconds)}',
                  style: VxType.control(tokens, size: 12),
                  overflow: TextOverflow.ellipsis,
                ),
              ),
              Text(
                strings.consumerOpenCapture,
                style: VxType.small(tokens, color: tokens.accentText),
              ),
            ],
          ),
        );
      },
    );
  }
}

class _LibraryWelcome extends StatelessWidget {
  const _LibraryWelcome({required this.controller});

  final VoxstenController controller;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    return Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 460),
        child: Padding(
          padding: const EdgeInsets.all(36),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              VoxIcon(VoxIconData.waveform, size: 38, color: tokens.accentText),
              const SizedBox(height: 22),
              Text(
                strings.consumerEmptyLibraryTitle,
                style: VxType.headline(tokens, size: 28),
                textAlign: TextAlign.center,
              ),
              const SizedBox(height: 12),
              Text(
                strings.consumerEmptyLibraryBody,
                style: VxType.body(tokens, color: tokens.textMuted),
                textAlign: TextAlign.center,
              ),
              const SizedBox(height: 24),
              Wrap(
                spacing: 10,
                runSpacing: 10,
                alignment: WrapAlignment.center,
                children: <Widget>[
                  VxButton.primary(
                    label: strings.consumerNewRecording,
                    icon: VoxIconData.plus,
                    onPressed: () => controller.navigateTo(PrimaryView.home),
                  ),
                  VxButton(
                    label: strings.consumerImport,
                    icon: VoxIconData.upload,
                    onPressed: () =>
                        unawaited(controller.pickAndEnqueueMediaFiles()),
                  ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _Brand extends StatelessWidget {
  const _Brand({this.compact = false});

  final bool compact;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        VoxstenLogo(size: compact ? 32 : 38),
        const SizedBox(width: 11),
        Flexible(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              Text(
                strings.brandName,
                style: VxType.eyebrow(
                  tokens,
                  size: compact ? 12 : 13,
                  color: tokens.text,
                ).copyWith(letterSpacing: 2.4),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              ),
              if (!compact) ...<Widget>[
                const SizedBox(height: 4),
                Text(
                  strings.brandVendor,
                  style: VxType.small(tokens, size: 9.5),
                ),
              ],
            ],
          ),
        ),
      ],
    );
  }
}

void _showMobileDestinations(BuildContext context, VoxstenController controller) {
  final tokens = context.voxTokens;
  final destinations = <(String, String, VoxIconData, PrimaryView)>[
    ('mobile-nav-record', controller.tr('Запись аудио', 'Audio recording'), VoxIconData.mic, PrimaryView.record),
    ('mobile-nav-import', controller.tr('Импорт аудио и видео', 'Import audio and video'), VoxIconData.upload, PrimaryView.importMedia),
    ('mobile-nav-models', controller.tr('Модели распознавания', 'Recognition models'), VoxIconData.gpu, PrimaryView.models),
    ('mobile-nav-speakers', controller.tr('Спикеры', 'Speakers'), VoxIconData.diarize, PrimaryView.speakers),
    ('mobile-nav-compare', controller.tr('Сравнение моделей', 'Compare models'), VoxIconData.compare, PrimaryView.compare),
    ('mobile-nav-diagnostics', controller.tr('Диагностика', 'Diagnostics'), VoxIconData.diagnostics, PrimaryView.diagnostics),
  ];
  showModalBottomSheet<void>(
    context: context,
    backgroundColor: tokens.surface,
    builder: (sheetContext) => SafeArea(
      child: ListView(
        shrinkWrap: true,
        children: <Widget>[
          for (final destination in destinations)
            ListTile(
              key: ValueKey<String>(destination.$1),
              leading: VoxIcon(destination.$3, size: 20, color: tokens.accentText),
              title: Text(destination.$2),
              onTap: () {
                Navigator.of(sheetContext).pop();
                controller.navigateTo(destination.$4);
              },
            ),
        ],
      ),
    ),
  );
}
