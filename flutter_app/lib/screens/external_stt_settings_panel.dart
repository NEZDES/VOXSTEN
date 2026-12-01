import 'package:flutter/material.dart';

import '../bridge/voxsten_models.dart';
import '../l10n/strings.dart';
import '../state/voxsten_controller.dart';
import '../theme/voxsten_tokens.dart';
import '../widgets/vox_controls.dart';
import '../widgets/vox_primitives.dart';

/// External STT (OpenAI Audio API) section of the native settings panel.
///
/// The panel is a thin view over the existing [VoxstenController] contract:
///
/// * it reads the config the controller already loaded via
///   `getExternalSttConfig` ([VoxstenController.externalSttConfig]);
/// * every edit is held in local widget state and written only when the user
///   presses **Save** ([VoxstenController.saveExternalSttConfig]);
/// * the API key is never read back from the backend — only the `hasApiKey`
///   boolean is shown — and a blank key field is passed through as `null` so
///   the backend keeps the existing key (see `save_external_stt_config`);
/// * **Test** calls [VoxstenController.testExternalStt] which honours the
///   `PrivateOffline` profile on the backend.
///
/// Nothing here contacts a live service on open: opening the panel only reads
/// state the controller already holds. The key value is never logged, echoed,
/// or persisted into any other setting.
class ExternalSttSettingsPanel extends StatefulWidget {
  const ExternalSttSettingsPanel({super.key, required this.controller});

  final VoxstenController controller;

  @override
  State<ExternalSttSettingsPanel> createState() =>
      _ExternalSttSettingsPanelState();
}

class _ExternalSttSettingsPanelState extends State<ExternalSttSettingsPanel> {
  late final TextEditingController _baseUrl;
  late final TextEditingController _model;
  late final TextEditingController _language;
  late final TextEditingController _timeout;
  late final TextEditingController _apiKey;

  bool _enabled = false;
  bool _allowInsecureHttp = false;
  bool _consent = false;

  /// The last config the backend reported. Used to detect unsaved edits and to
  /// seed the form without ever touching the secret.
  late ExternalSttConfig _loaded;

  bool _saving = false;
  bool _testing = false;

  @override
  void initState() {
    super.initState();
    _loaded = widget.controller.externalSttConfig;
    _baseUrl = TextEditingController(text: _loaded.baseUrl);
    _model = TextEditingController(text: _loaded.model);
    _language = TextEditingController(text: _loaded.language ?? '');
    _timeout = TextEditingController(text: _loaded.timeoutSecs.toString());
    // The key is write-only: the field always starts empty.
    _apiKey = TextEditingController();
    _enabled = _loaded.enabled;
    _allowInsecureHttp = _loaded.allowInsecureRemoteHttp;
    _consent = _loaded.remoteConsentGiven;
    for (final field in [_baseUrl, _model, _language, _timeout, _apiKey]) {
      field.addListener(_refreshDraft);
    }
  }

  void _refreshDraft() {
    if (mounted) setState(() {});
  }

  @override
  void dispose() {
    _baseUrl.dispose();
    _model.dispose();
    _language.dispose();
    _timeout.dispose();
    _apiKey.dispose();
    super.dispose();
  }

  bool get _dirty {
    final timeout = int.tryParse(_timeout.text.trim()) ?? _loaded.timeoutSecs;
    final language = _language.text.trim();
    return _enabled != _loaded.enabled ||
        _baseUrl.text.trim() != _loaded.baseUrl ||
        _model.text.trim() != _loaded.model ||
        language != (_loaded.language ?? '') ||
        timeout != _loaded.timeoutSecs ||
        _allowInsecureHttp != _loaded.allowInsecureRemoteHttp ||
        _consent != _loaded.remoteConsentGiven ||
        _apiKey.text.isNotEmpty;
  }

  ExternalSttConfig _buildConfig() {
    final timeout = int.tryParse(_timeout.text.trim());
    final language = _language.text.trim();
    return _loaded.copyWith(
      enabled: _enabled,
      baseUrl: _baseUrl.text.trim(),
      model: _model.text.trim(),
      language: language.isEmpty ? null : language,
      timeoutSecs: (timeout == null || timeout <= 0)
          ? _loaded.timeoutSecs
          : timeout,
      allowInsecureRemoteHttp: _allowInsecureHttp,
      remoteConsentGiven: _consent,
    );
  }

  Future<void> _save() async {
    if (_saving) {
      return;
    }
    setState(() => _saving = true);
    final config = _buildConfig();
    // Blank key => null => backend keeps the existing key untouched.
    final rawKey = _apiKey.text;
    final apiKey = rawKey.isEmpty ? null : rawKey;
    try {
      final saved = await widget.controller.saveExternalSttConfig(
        config: config,
        apiKey: apiKey,
      );
      if (!mounted) {
        return;
      }
      setState(() {
        _loaded = saved;
        // Clear the write-only field so the secret is not retained in the UI.
        _apiKey.clear();
      });
    } finally {
      if (mounted) {
        setState(() => _saving = false);
      }
    }
  }

  Future<void> _test() async {
    if (_testing) {
      return;
    }
    setState(() => _testing = true);
    try {
      await widget.controller.testExternalStt(config: _buildConfig());
    } finally {
      if (mounted) {
        setState(() => _testing = false);
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final controller = widget.controller;
    final privateMode = controller.settingsPrivateOffline;
    final hasKey = _loaded.hasApiKey;

    return Column(
      key: const ValueKey<String>('external-stt-panel'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        if (privateMode)
          _PrivateModeNotice(controller: controller),
        if (privateMode) const SizedBox(height: VoxstenTokens.space12),
        // Enable toggle.
        _SttRow(
          label: strings.externalSttEnabledLabel,
          child: VoxSegmented<bool>(
            key: const ValueKey<String>('external-stt-enabled'),
            value: _enabled,
            onChanged: (v) => setState(() => _enabled = v),
            options: <VoxSegmentOption<bool>>[
              VoxSegmentOption<bool>(
                value: false,
                label: controller.tr('Выключено', 'Off'),
              ),
              VoxSegmentOption<bool>(
                value: true,
                label: controller.tr('Включено', 'On'),
              ),
            ],
          ),
        ),
        const SizedBox(height: VoxstenTokens.space16),
        _SttField(
          key: const ValueKey<String>('external-stt-base-url'),
          label: strings.externalSttBaseUrlLabel,
          controller: _baseUrl,
          hint: 'http://127.0.0.1:8787/v1',
        ),
        const SizedBox(height: VoxstenTokens.space12),
        _SttField(
          key: const ValueKey<String>('external-stt-model'),
          label: strings.externalSttModelLabel,
          controller: _model,
          hint: 'gigaam-v3-e2e-rnnt',
        ),
        const SizedBox(height: VoxstenTokens.space12),
        _SttField(
          key: const ValueKey<String>('external-stt-language'),
          label: strings.externalSttLanguageLabel,
          controller: _language,
          hint: 'ru',
        ),
        const SizedBox(height: VoxstenTokens.space12),
        _SttField(
          key: const ValueKey<String>('external-stt-timeout'),
          label: strings.externalSttTimeoutLabel,
          controller: _timeout,
          hint: '180',
          numeric: true,
        ),
        const SizedBox(height: VoxstenTokens.space16),
        // Write-only API key field. Never seeded from the backend.
        _SttField(
          key: const ValueKey<String>('external-stt-api-key'),
          label: controller.tr('API-ключ', 'API Key'),
          controller: _apiKey,
          hint: hasKey
              ? controller.tr(
                  'Ключ сохранён — оставьте пустым, чтобы не менять',
                  'Key saved — leave blank to keep it',
                )
              : controller.tr('Не задан', 'Not set'),
          obscure: true,
        ),
        const SizedBox(height: VoxstenTokens.space4),
        VoxBadge(
          key: const ValueKey<String>('external-stt-key-status'),
          label: hasKey
              ? controller.tr('Ключ сохранён', 'Key stored')
              : controller.tr('Ключ не задан', 'No key'),
          tone: hasKey ? VoxBadgeTone.ok : VoxBadgeTone.neutral,
        ),
        const SizedBox(height: VoxstenTokens.space16),
        _SttToggleRow(
          key: const ValueKey<String>('external-stt-allow-http'),
          label: strings.externalSttAllowHttpLabel,
          value: _allowInsecureHttp,
          onChanged: (v) => setState(() => _allowInsecureHttp = v),
        ),
        const SizedBox(height: VoxstenTokens.space8),
        _SttToggleRow(
          key: const ValueKey<String>('external-stt-consent'),
          label: strings.externalSttConsentLabel,
          value: _consent,
          onChanged: (v) => setState(() => _consent = v),
        ),
        if (controller.toastMessage != null) ...<Widget>[
          const SizedBox(height: VoxstenTokens.space12),
          Text(
            controller.toastMessage!,
            key: const ValueKey<String>('external-stt-toast'),
            style: TextStyle(
              fontSize: 12.0,
              color: controller.toastTone == VoxBadgeTone.danger
                  ? tokens.danger
                  : tokens.textMuted,
            ),
          ),
        ],
        const SizedBox(height: VoxstenTokens.space16),
        Wrap(
          spacing: VoxstenTokens.space8,
          runSpacing: VoxstenTokens.space8,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: <Widget>[
            VoxButton.primary(
              key: const ValueKey<String>('external-stt-save'),
              label: controller.tr('Сохранить STT', 'Save STT'),
              loading: _saving,
              onPressed: _saving ? null : _save,
            ),
            VoxButton.secondary(
              key: const ValueKey<String>('external-stt-test'),
              label: strings.externalSttTestAction,
              loading: _testing,
              onPressed: _testing ? null : _test,
            ),
            if (_dirty)
              VoxBadge(
                key: const ValueKey<String>('external-stt-dirty'),
                label: controller.tr(
                  'Есть несохранённые изменения',
                  'Unsaved changes',
                ),
                tone: VoxBadgeTone.warn,
              ),
          ],
        ),
      ],
    );
  }
}

class _PrivateModeNotice extends StatelessWidget {
  const _PrivateModeNotice({required this.controller});

  final VoxstenController controller;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    return Container(
      key: const ValueKey<String>('external-stt-private-notice'),
      padding: const EdgeInsets.all(VoxstenTokens.space12),
      decoration: BoxDecoration(
        color: tokens.warn.withValues(alpha: 0.12),
        borderRadius: BorderRadius.circular(tokens.radiusSm),
        border: Border.all(color: tokens.warn.withValues(alpha: 0.45)),
      ),
      child: Text(
        controller.tr(
          'Активен профиль «Приватный (только локально)»: отправка аудио и '
              'текста на внешние серверы заблокирована. Проверка соединения '
              'разрешена только для локального адреса.',
          'The "Private (local only)" profile is active: sending audio and '
              'text to external servers is blocked. Connection tests are only '
              'allowed against a local address.',
        ),
        style: TextStyle(fontSize: 12.0, height: 1.35, color: tokens.warn),
      ),
    );
  }
}

class _SttField extends StatelessWidget {
  const _SttField({
    super.key,
    required this.label,
    required this.controller,
    this.hint,
    this.numeric = false,
    this.obscure = false,
  });

  final String label;
  final TextEditingController controller;
  final String? hint;
  final bool numeric;
  final bool obscure;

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
        const SizedBox(height: VoxstenTokens.space4),
        TextField(
          controller: controller,
          obscureText: obscure,
          keyboardType: numeric ? TextInputType.number : TextInputType.text,
          style: TextStyle(fontSize: 13.0, color: tokens.text),
          decoration: InputDecoration(
            isDense: true,
            hintText: hint,
            hintStyle: TextStyle(fontSize: 12.5, color: tokens.textMuted),
            filled: true,
            fillColor: tokens.surface2,
            contentPadding: const EdgeInsets.symmetric(
              horizontal: VoxstenTokens.space12,
              vertical: VoxstenTokens.space8,
            ),
            border: OutlineInputBorder(
              borderRadius: BorderRadius.circular(tokens.radiusSm),
              borderSide: BorderSide(color: tokens.border),
            ),
            enabledBorder: OutlineInputBorder(
              borderRadius: BorderRadius.circular(tokens.radiusSm),
              borderSide: BorderSide(color: tokens.border),
            ),
          ),
        ),
      ],
    );
  }
}

class _SttToggleRow extends StatelessWidget {
  const _SttToggleRow({
    super.key,
    required this.label,
    required this.value,
    required this.onChanged,
  });

  final String label;
  final bool value;
  final ValueChanged<bool> onChanged;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    return InkWell(
      onTap: () => onChanged(!value),
      borderRadius: BorderRadius.circular(tokens.radiusSm),
      child: Padding(
        padding: const EdgeInsets.symmetric(vertical: VoxstenTokens.space4),
        child: Row(
          children: <Widget>[
            Checkbox(
              value: value,
              onChanged: (v) => onChanged(v ?? false),
            ),
            const SizedBox(width: VoxstenTokens.space8),
            Expanded(
              child: Text(
                label,
                style: TextStyle(fontSize: 12.5, color: tokens.text),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _SttRow extends StatelessWidget {
  const _SttRow({required this.label, required this.child});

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
