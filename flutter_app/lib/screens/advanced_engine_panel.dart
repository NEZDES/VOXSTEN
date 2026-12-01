import 'package:flutter/material.dart';

import '../bridge/voxsten_models.dart';
import '../l10n/strings.dart';
import '../state/voxsten_controller.dart';
import '../theme/voxsten_tokens.dart';
import '../widgets/vox_controls.dart';
import '../widgets/vox_primitives.dart';

/// Advanced engine + workstation-profile section of the native settings panel.
///
/// Three groups, all reading facts the controller already loaded from the
/// native service and writing only through existing controller commands:
///
/// * workstation profile — [VoxstenController.activeProfile] /
///   [VoxstenController.isProfileModified], applied with
///   [VoxstenController.applyProfile];
/// * device configuration — [VoxstenController.deviceConfig] and the real
///   GPU report ([VoxstenController.gpuStatus]); changes go through
///   [VoxstenController.setEngineDeviceMode] which persists via
///   `setDeviceConfig` and refuses a strict GPU request that the backend has
///   not proven it can honour;
/// * ASR sidecar — [VoxstenController.sidecarStatus], installed on explicit
///   request with [VoxstenController.installAsrSidecar].
///
/// Nothing here downloads, installs or applies on open. Every effect is
/// behind an explicit control the user presses.
class AdvancedEnginePanel extends StatelessWidget {
  const AdvancedEnginePanel({super.key, required this.controller});

  final VoxstenController controller;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final recording = controller.isRecording || controller.liveFinalizing;

    return Column(
      key: const ValueKey<String>('advanced-engine-headless'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        _AdvancedSection(
          label: strings.settingsSectionModels,
          color: tokens.textMuted,
          children: <Widget>[_profileBlock(context, strings, recording)],
        ),
        const SizedBox(height: VoxstenTokens.space8),
        Divider(height: 1.0, color: tokens.border),
        const SizedBox(height: VoxstenTokens.space16),
        _AdvancedSection(
          label: strings.settingsSectionHardware,
          color: tokens.textMuted,
          children: <Widget>[
            _deviceModeRow(strings),
            const SizedBox(height: VoxstenTokens.space16),
            _preferredGpuRow(strings),
            const SizedBox(height: VoxstenTokens.space16),
            _comments(controller.gpuCommentLines()),
          ],
        ),
        const SizedBox(height: VoxstenTokens.space16),
        Divider(height: 1.0, color: tokens.border),
        const SizedBox(height: VoxstenTokens.space16),
        _AdvancedSection(
          label: strings.sidecarStatusLabel,
          color: tokens.textMuted,
          children: <Widget>[_sidecarRow(context, strings)],
        ),
      ],
    );
  }

  // ---------------------------------------------------------------------------
  // Workstation profile
  // ---------------------------------------------------------------------------
  Widget _profileBlock(
    BuildContext context,
    VoxStrings strings,
    bool recording,
  ) {
    final tokens = context.voxTokens;
    final profile = controller.settingsActiveProfile;
    final profiles = controller.profiles;
    final modified = controller.settingsProfileModified;
    final activeId = controller.workstationSettings.activeProfile;

    if (profile == null) {
      return Text(
        controller.tr(
          'Профиль рабочей станции не загружен.',
          'The workstation profile is not loaded.',
        ),
        style: TextStyle(fontSize: 12.0, color: tokens.textMuted),
      );
    }

    final facts = <String>[
      profile.modelVariant,
      _punctuationLabel(strings, profile.punctuation),
      if (profile.diarize) controller.tr('диаризация', 'diarization'),
      if (profile.autoSummarize) controller.tr('сводка', 'summary'),
      if (profile.allowExternalNetwork)
        controller.tr('сеть разрешена', 'network allowed')
      else
        controller.tr('только локально', 'local only'),
    ];

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        // Profile identity comes from backend.listProfiles, never a UI guess.
        Text(
          profile.name,
          style: TextStyle(
            fontSize: 13.0,
            fontWeight: FontWeight.w600,
            color: tokens.text,
          ),
        ),
        if (profile.description.isNotEmpty)
          Text(
            profile.description,
            style: TextStyle(
              fontSize: 12.0,
              height: 1.35,
              color: tokens.textMuted,
            ),
          ),
        const SizedBox(height: VoxstenTokens.space4),
        Text(
          facts.join(' · '),
          style: TextStyle(fontSize: 11.5, color: tokens.textMuted),
        ),
        const SizedBox(height: VoxstenTokens.space8),
        Wrap(
          spacing: VoxstenTokens.space8,
          runSpacing: VoxstenTokens.space4,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: <Widget>[
            VoxBadge(
              key: const ValueKey<String>('advanced-profile-modified'),
              label: modified
                  ? controller.tr(
                      'Изменён относительно профиля',
                      'Modified from profile',
                    )
                  : controller.tr('Соответствует профилю', 'Matches profile'),
              tone: modified ? VoxBadgeTone.warn : VoxBadgeTone.ok,
            ),
            // Naming the current profile also explains a custom profile.
            for (final p in profiles)
              if (p.id != activeId && p.id != 'custom')
                VoxButton.secondary(
                  key: ValueKey<String>('advanced-apply-profile-${p.id}'),
                  label: recording
                      ? strings.settingsApplyProfileAction
                      : '${strings.settingsApplyProfileAction}: ${p.name}',
                  tooltip: p.description.isEmpty ? p.name : p.description,
                  onPressed: recording
                      ? null
                      : () => controller.applyProfile(p.id),
                ),
          ],
        ),
        if (recording) const SizedBox(height: VoxstenTokens.space4),
        if (recording)
          Text(
            controller.tr(
              'Профиль нельзя применить во время записи.',
              'A profile cannot be applied while recording.',
            ),
            style: TextStyle(fontSize: 11.5, color: tokens.textMuted),
          ),
        if (!modified && profile.id != 'custom')
          const SizedBox(height: VoxstenTokens.space4),
        if (!modified && profile.id != 'custom')
          Text(
            controller.tr(
              'Смена модели или параметров постобработки в обычных настройках '
                  'сделает профиль изменённым; набор профиля при сохранении не '
                  'перезаписывается.',
              'Changing the model or post-processing options in regular '
                  'settings marks the profile modified; saving never overwrites '
                  'the profile set.',
            ),
            style: TextStyle(
              fontSize: 11.5,
              height: 1.3,
              color: tokens.textMuted,
            ),
          ),
        const SizedBox(height: VoxstenTokens.space8),
        VoxButton.ghost(
          height: 28.0,
          label: controller.tr(
            'Обновить сведения с backend',
            'Reload facts from backend',
          ),
          onPressed: () => controller.refreshHardwareAndProfiles(),
        ),
      ],
    );
  }

  // ---------------------------------------------------------------------------
  // Device configuration
  // ---------------------------------------------------------------------------
  Widget _deviceModeRow(VoxStrings strings) {
    final gpuReady = controller.settingsGpuModeAvailable;
    return _AdvancedRow(
      label: strings.deviceModeLabel,
      child: VoxSegmented<DeviceMode>(
        key: const ValueKey<String>('advanced-device-mode'),
        value: controller.deviceConfig.mode,
        onChanged: (mode) => controller.setEngineDeviceMode(mode),
        options: <VoxSegmentOption<DeviceMode>>[
          VoxSegmentOption<DeviceMode>(
            value: DeviceMode.auto,
            label: strings.deviceModeAuto,
          ),
          VoxSegmentOption<DeviceMode>(
            value: DeviceMode.gpuOnly,
            label: strings.deviceModeGpuOnly,
            // Selecting it is still allowed so the user gets an explicit
            // explanation instead of a dead control; it just is not written.
            enabled: gpuReady,
            tooltip: gpuReady
                ? null
                : controller.tr(
                    'CUDA недоступна — сначала установите CUDA Runtime.',
                    'CUDA is unavailable — install the CUDA runtime first.',
                  ),
          ),
          VoxSegmentOption<DeviceMode>(
            value: DeviceMode.cpuOnly,
            label: strings.deviceModeCpuOnly,
          ),
        ],
      ),
    );
  }

  Widget _preferredGpuRow(VoxStrings strings) {
    final report = controller.gpuStatus;
    final providers = controller.gpuProviderAvailability();
    return _AdvancedRow(
      label: strings.preferredGpuLabel,
      child: Wrap(
        spacing: VoxstenTokens.space8,
        runSpacing: VoxstenTokens.space4,
        crossAxisAlignment: WrapCrossAlignment.center,
        children: <Widget>[
          VoxSegmented<PreferredGpuProvider>(
            key: const ValueKey<String>('advanced-preferred-gpu'),
            value: controller.deviceConfig.preferredGpu,
            onChanged: (provider) => controller.setEnginePreferredGpu(provider),
            options: <VoxSegmentOption<PreferredGpuProvider>>[
              VoxSegmentOption<PreferredGpuProvider>(
                value: PreferredGpuProvider.auto,
                label: strings.gpuProviderAuto,
              ),
              VoxSegmentOption<PreferredGpuProvider>(
                value: PreferredGpuProvider.cuda,
                label: strings.gpuProviderCuda,
                enabled: providers.cuda,
              ),
              VoxSegmentOption<PreferredGpuProvider>(
                value: PreferredGpuProvider.directMl,
                label: strings.gpuProviderDirectMl,
                enabled: providers.directMl,
              ),
            ],
          ),
          if (report != null && !report.cudaRuntimeInstalled)
            VoxButton.ghost(
              key: const ValueKey<String>('advanced-install-cuda'),
              height: 28.0,
              label: strings.cudaInstallAction,
              onPressed: () => controller.installCudaRuntimeFromSettings(),
            ),
        ],
      ),
    );
  }

  // ---------------------------------------------------------------------------
  // ASR sidecar
  // ---------------------------------------------------------------------------
  Widget _sidecarRow(BuildContext context, VoxStrings strings) {
    final tokens = context.voxTokens;
    final sidecar = controller.sidecarStatus;
    if (sidecar == null) {
      return Text(
        controller.tr(
          'Состояние sidecar неизвестно.',
          'The sidecar state is unknown.',
        ),
        style: TextStyle(fontSize: 12.0, color: tokens.textMuted),
      );
    }
    final details = <String>[
      if (sidecar.sidecarDir.isNotEmpty) sidecar.sidecarDir,
      if (sidecar.pythonPath != null && sidecar.pythonPath!.isNotEmpty)
        sidecar.pythonPath!,
      if (sidecar.providers.isNotEmpty) sidecar.providers.join(', '),
    ];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        Wrap(
          spacing: VoxstenTokens.space8,
          runSpacing: VoxstenTokens.space4,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: <Widget>[
            VoxBadge(
              key: const ValueKey<String>('advanced-sidecar-badge'),
              label: sidecar.running
                  ? strings.sidecarRunningBadge
                  : strings.sidecarStoppedBadge,
              tone: sidecar.running ? VoxBadgeTone.ok : VoxBadgeTone.neutral,
            ),
            VoxBadge(
              label: sidecar.installed
                  ? strings.modelInstalledBadge
                  : strings.modelNotReadyBadge,
              tone: sidecar.installed ? VoxBadgeTone.ok : VoxBadgeTone.neutral,
            ),
            VoxButton.secondary(
              key: const ValueKey<String>('advanced-sidecar-install'),
              label: strings.sidecarInstallAction,
              tooltip: sidecar.error,
              onPressed: () => controller.installAsrSidecar(),
            ),
          ],
        ),
        if (details.isNotEmpty) const SizedBox(height: VoxstenTokens.space4),
        if (details.isNotEmpty)
          Text(
            details.join(' · '),
            style: TextStyle(
              fontSize: 11.5,
              fontFamily: 'monospace',
              color: tokens.textMuted,
            ),
          ),
        if (sidecar.error != null && sidecar.error!.isNotEmpty)
          const SizedBox(height: VoxstenTokens.space4),
        if (sidecar.error != null && sidecar.error!.isNotEmpty)
          Text(
            sidecar.error!,
            style: TextStyle(fontSize: 11.5, color: tokens.danger),
          ),
      ],
    );
  }

  String _punctuationLabel(VoxStrings strings, PunctuationMode mode) =>
      switch (mode) {
        PunctuationMode.native => strings.punctuationOptionNative,
        PunctuationMode.localRules => strings.punctuationOptionLocalRules,
        PunctuationMode.off => strings.punctuationOptionOff,
      };

  Widget _comments(List<String> lines) {
    if (lines.isEmpty) {
      return const SizedBox.shrink();
    }
    return _AdvancedComments(lines: lines);
  }
}

class _AdvancedComments extends StatelessWidget {
  const _AdvancedComments({required this.lines});

  final List<String> lines;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        for (final line in lines)
          Text(
            line,
            style: TextStyle(
              fontSize: 11.5,
              height: 1.3,
              color: tokens.textMuted,
            ),
          ),
      ],
    );
  }
}

class _AdvancedSection extends StatelessWidget {
  const _AdvancedSection({
    required this.label,
    required this.color,
    required this.children,
  });

  final String label;
  final Color color;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        Text(
          label,
          style: TextStyle(
            fontSize: 12.0,
            fontWeight: FontWeight.w600,
            letterSpacing: 0.4,
            color: color,
          ),
        ),
        const SizedBox(height: VoxstenTokens.space12),
        ...children,
      ],
    );
  }
}

class _AdvancedRow extends StatelessWidget {
  const _AdvancedRow({required this.label, required this.child});

  final String label;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        Text(
          label,
          style: TextStyle(
            fontSize: 13.0,
            fontWeight: FontWeight.w600,
            color: tokens.text,
          ),
        ),
        const SizedBox(height: VoxstenTokens.space8),
        Align(
          alignment: Alignment.centerLeft,
          child: SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            child: child,
          ),
        ),
      ],
    );
  }
}
