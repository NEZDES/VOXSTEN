part of 'voxsten_controller.dart';

/// Settings-boundary controller surface for the Advanced engine section.
///
/// Kept as an extension so the panel's data contract lives in one place next
/// to the widgets that consume it, and so the ~2.8k-line controller is not
/// grown by view helpers. Every member is a pure read of controller state or a
/// thin call to an existing controller command — no second source of truth.
extension AdvancedEngineSettings on VoxstenController {
  /// Advanced/ordinary visibility only changes layout: it never alters
  /// backend state, profile fields or active jobs.
  bool get settingsShowAdvanced {
    final section = requestedSettingsSection;
    if (section == null) {
      return false;
    }
    return section != SettingsSection.appearance &&
        section != SettingsSection.models;
  }

  WorkstationProfile? get settingsActiveProfile => activeProfile;

  bool get settingsProfileModified => isProfileModified;

  /// True only when the backend report proves a usable CUDA provider. Auto
  /// already falls back to CPU; a strict GPU request without this proof must
  /// not be persisted.
  bool get settingsGpuModeAvailable => gpuStatus?.cudaAvailableNow ?? false;

  ({bool cuda, bool directMl}) gpuProviderAvailability() {
    final report = gpuStatus;
    return (
      cuda: report?.cudaAvailableNow ?? false,
      directMl: report?.directmlAvailableNow ?? false,
    );
  }

  /// Effective-value lines for the current device configuration. Empty when no
  /// backend report has been loaded, so the panel shows nothing rather than a
  /// guess.
  List<String> gpuCommentLines() {
    final report = gpuStatus;
    if (report == null) {
      return const <String>[];
    }
    final lines = <String>[
      tr(
        'Активный вычислитель: ${report.activeProvider ?? 'CPU'}',
        'Active execution provider: ${report.activeProvider ?? 'CPU'}',
      ),
      tr(
        'CUDA: ${_yesNo(report.cudaAvailableNow)} · '
            'DirectML: ${_yesNo(report.directmlAvailableNow)} · '
            'CUDA Runtime: ${_yesNo(report.cudaRuntimeInstalled)}',
        'CUDA: ${_yesNo(report.cudaAvailableNow)} · '
            'DirectML: ${_yesNo(report.directmlAvailableNow)} · '
            'CUDA runtime: ${_yesNo(report.cudaRuntimeInstalled)}',
      ),
    ];
    if (report.fallbackReason != null && report.fallbackReason!.isNotEmpty) {
      lines.add(
        tr(
          'Причина отката: ${report.fallbackReason}',
          'Fallback: ${report.fallbackReason}',
        ),
      );
    }
    if (report.warning != null && report.warning!.isNotEmpty) {
      lines.add(
        tr('Предупреждение: ${report.warning}', 'Warning: ${report.warning}'),
      );
    }
    return lines;
  }

  String _yesNo(bool value) =>
      value ? (isRu ? 'да' : 'yes') : (isRu ? 'нет' : 'no');

  // ---------------------------------------------------------------------------
  // Existing-command wrappers
  // ---------------------------------------------------------------------------

  Future<void> setEngineDeviceMode(DeviceMode mode) async {
    if (mode == deviceConfig.mode) {
      return;
    }
    if (isRecording || liveFinalizing) {
      showToast(
        tr(
          'Режим вычислителя не меняется во время записи.',
          'The device mode cannot change while recording.',
        ),
        tone: VoxBadgeTone.warn,
      );
      return;
    }
    if (mode == DeviceMode.gpuOnly && !settingsGpuModeAvailable) {
      // A strict GPU request without proven CUDA capability is refused rather
      // than silently turned into CPU or written and ignored.
      showToast(
        tr(
          'Строгий GPU-режим не включён: CUDA недоступна. Авто использует '
              'GPU, если он доступен, и откатывается на CPU.',
          'Strict GPU mode was not enabled: CUDA is unavailable. Auto uses the '
              'GPU when present and falls back to CPU.',
        ),
        tone: VoxBadgeTone.warn,
      );
      return;
    }
    await _persistDeviceConfig(deviceConfig.copyWith(mode: mode));
  }

  Future<void> setEnginePreferredGpu(PreferredGpuProvider provider) async {
    if (provider == deviceConfig.preferredGpu) {
      return;
    }
    final availability = gpuProviderAvailability();
    final unavailable =
        (provider == PreferredGpuProvider.cuda && !availability.cuda) ||
        (provider == PreferredGpuProvider.directMl && !availability.directMl);
    if (unavailable) {
      showToast(
        tr(
          'Этот провайдер GPU сейчас недоступен по отчёту backend.',
          'That GPU provider is unavailable according to the backend report.',
        ),
        tone: VoxBadgeTone.warn,
      );
      return;
    }
    await _persistDeviceConfig(deviceConfig.copyWith(preferredGpu: provider));
  }

  Future<void> _persistDeviceConfig(DeviceConfig next) async {
    try {
      clearError();
      deviceConfig = await backend.setDeviceConfig(next);
      gpuStatus = await backend.gpuStatus();
    } catch (e) {
      setError(
        e,
        actionLabel: tr('Настроить движок', 'Configure Engine'),
        actionSection: SettingsSection.hardware,
      );
    }
    _notify();
  }

  /// Explicit, user-pressed sidecar install/repair. Never called on open.
  Future<void> installAsrSidecar() async {
    try {
      clearError();
      sidecarStatus = await backend.installAsrSidecar();
      final installed = sidecarStatus?.installed ?? false;
      showToast(
        installed
            ? tr('ASR Sidecar установлен', 'ASR sidecar installed')
            : tr(
                'ASR Sidecar не установлен — см. статус ниже.',
                'ASR sidecar is not installed — see status below.',
              ),
        tone: installed ? VoxBadgeTone.ok : VoxBadgeTone.warn,
      );
    } catch (e) {
      setError(
        e,
        actionLabel: tr('Настроить движок', 'Configure Engine'),
        actionSection: SettingsSection.hardware,
      );
    }
    _notify();
  }

  /// Explicit CUDA runtime install request from settings. Reuses the backend
  /// command behind the GPU pill, then refreshes the report.
  Future<void> installCudaRuntimeFromSettings() async {
    try {
      clearError();
      await backend.installCudaRuntime();
      gpuStatus = await backend.gpuStatus();
      final installed = gpuStatus?.cudaRuntimeInstalled ?? false;
      showToast(
        installed
            ? tr('CUDA Runtime установлен', 'CUDA runtime installed')
            : tr(
                'CUDA Runtime не установлен — см. отчёт ниже.',
                'CUDA runtime is not installed — see the report below.',
              ),
        tone: installed ? VoxBadgeTone.ok : VoxBadgeTone.warn,
      );
    } catch (e) {
      setError(
        e,
        actionLabel: tr('Настроить движок', 'Configure Engine'),
        actionSection: SettingsSection.hardware,
      );
    }
    _notify();
  }
}
