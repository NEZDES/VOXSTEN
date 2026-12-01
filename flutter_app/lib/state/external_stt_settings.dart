part of 'voxsten_controller.dart';

/// Settings-boundary controller surface for the External STT section.
///
/// Kept as an extension (same pattern as `AdvancedEngineSettings`) so the
/// panel's data contract lives in one place and the ~2.8k-line controller is
/// not grown by view helpers. Every member is a pure read of controller state
/// or a thin call to an existing backend command — no second source of truth.
///
/// The API key is write-only across this boundary: it is accepted as a
/// parameter and handed straight to the backend, never stored on the
/// controller, never returned, never logged.
extension ExternalSttSettings on VoxstenController {
  /// True when the active workstation profile forbids external network use
  /// (the built-in `PrivateOffline` profile sets `allow_external_network`
  /// false). The backend enforces this for `test_external_stt`; the panel
  /// mirrors it for honest UI.
  bool get settingsPrivateOffline => !workstationSettings.allowExternalNetwork;

  /// Persist the external STT config through the existing backend command.
  ///
  /// A blank/`null` [apiKey] is passed through unchanged so the backend keeps
  /// the existing key (see `save_external_stt_config`: it only calls
  /// `set_api_key` when a key is supplied). The returned config carries only
  /// `hasApiKey`, never the secret.
  Future<ExternalSttConfig> saveExternalSttConfig({
    required ExternalSttConfig config,
    String? apiKey,
  }) async {
    try {
      clearError();
      final saved = await backend.saveExternalSttConfig(
        config: config,
        apiKey: apiKey,
      );
      externalSttConfig = saved;
      showToast(
        tr('Настройки внешнего STT сохранены', 'External STT settings saved'),
        tone: VoxBadgeTone.ok,
      );
      _notify();
      return saved;
    } catch (e) {
      setError(
        e,
        actionLabel: tr('Настроить STT', 'Configure STT'),
        actionSection: SettingsSection.externalStt,
      );
      _notify();
      rethrow;
    }
  }

  /// Probe the configured endpoint. The backend honours `PrivateOffline` and
  /// refuses a remote target in that mode; the panel surfaces the outcome as a
  /// toast and never performs the network call itself.
  Future<List<String>> testExternalStt({ExternalSttConfig? config}) async {
    try {
      clearError();
      final models = await backend.testExternalStt(config: config);
      showToast(
        tr(
          'Соединение установлено: моделей ${models.length}',
          'Connected: ${models.length} model(s)',
        ),
        tone: VoxBadgeTone.ok,
      );
      _notify();
      return models;
    } catch (e) {
      setError(
        e,
        actionLabel: tr('Настроить STT', 'Configure STT'),
        actionSection: SettingsSection.externalStt,
      );
      _notify();
      rethrow;
    }
  }
}
