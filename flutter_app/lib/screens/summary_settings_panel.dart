import 'package:flutter/material.dart';

import '../l10n/strings.dart';
import '../state/voxsten_controller.dart';
import '../theme/voxsten_tokens.dart';
import '../widgets/vox_controls.dart';
import '../widgets/vox_primitives.dart';

/// On-device inference backend for summarization. The wire values match the
/// `source` field of the existing `SummarySettings` (`ollama` | `gguf` | `api`).
enum SummarySource {
  ollama('ollama'),
  gguf('gguf'),
  api('api');

  const SummarySource(this.wire);

  final String wire;

  static SummarySource fromWire(String? value) {
    for (final source in SummarySource.values) {
      if (source.wire == value) {
        return source;
      }
    }
    return SummarySource.ollama;
  }
}

/// Summary / LLM preferences for the native settings panel.
///
/// It renders the fields of the *existing* `SummarySettings` the controller
/// already loaded from `load_summary_settings`, and writes them back through
/// the same backend action the app uses (`save_summary_settings`). Two rules
/// the panel never breaks:
///
/// * saving is pure preference storage — it never calls `summarize_*`,
///   `list_summary_*`, a download/install command, or touches the transcript;
/// * an API key is only written on an explicit, non-blank entry or an explicit
///   "remove" tick. A blank field leaves any stored key untouched.
///
/// When the active profile forbids external network (PrivateOffline) the
/// external API source is disabled and cannot be persisted.
///
/// The panel keeps its own draft state and updates `controller.summarySettings`
/// after a successful save, so a host that wants to broadcast the change to
/// other surfaces can do so from its own listener.
class SummarySettingsPanel extends StatefulWidget {
  const SummarySettingsPanel({super.key, required this.controller});

  final VoxstenController controller;

  @override
  State<SummarySettingsPanel> createState() => _SummarySettingsPanelState();
}

class _SummarySettingsPanelState extends State<SummarySettingsPanel> {
  late SummarySource _source;
  late String _preset;
  late final TextEditingController _endpoint;
  late final TextEditingController _model;
  late final TextEditingController _ollama;
  late final TextEditingController _gguf;
  late final TextEditingController _temperature;
  late final TextEditingController _maxTokens;
  late final TextEditingController _timeout;
  final TextEditingController _apiKey = TextEditingController();

  bool _removeKey = false;
  bool _saving = false;
  String? _status;
  bool _statusOk = true;

  VoxstenController get _c => widget.controller;

  @override
  void initState() {
    super.initState();
    final settings = _c.summarySettings;
    _source = SummarySource.fromWire(settings.source);
    _preset = _sanitizePreset(settings.promptPreset);
    _endpoint = TextEditingController(text: settings.endpoint);
    _model = TextEditingController(text: settings.model);
    _ollama = TextEditingController(text: settings.ollama);
    _gguf = TextEditingController(text: settings.gguf);
    _temperature = TextEditingController(text: _formatDouble(settings.temperature));
    _maxTokens = TextEditingController(text: settings.maxTokens.toString());
    _timeout = TextEditingController(text: settings.timeoutSecs.toString());
  }

  @override
  void dispose() {
    _endpoint.dispose();
    _model.dispose();
    _ollama.dispose();
    _gguf.dispose();
    _temperature.dispose();
    _maxTokens.dispose();
    _timeout.dispose();
    _apiKey.dispose();
    super.dispose();
  }

  String _formatDouble(double value) =>
      value == value.roundToDouble() ? value.toStringAsFixed(1) : value.toString();

  String _sanitizePreset(String value) =>
      kSummaryPresets.any((p) => p.id == value) ? value : 'custom';

  /// External network is forbidden for the PrivateOffline profile (and any
  /// profile with `allow_external_network == false`).
  bool get _externalBlocked => !_c.workstationSettings.allowExternalNetwork;

  bool get _apiSelected => _source == SummarySource.api;

  bool get _canSave => !_saving && !(_apiSelected && _externalBlocked);

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);

    return Column(
      key: const ValueKey<String>('summary-settings-panel'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        Text(
          strings.tr(
            'Настройки сводки и языковой модели. Сохранение только запоминает '
                'параметры: расшифровка не отправляется и сводка не создаётся.',
            'Summary and language-model preferences. Saving only stores these '
                'options: it never sends a transcript or starts a summary.',
          ),
          style: TextStyle(fontSize: 12.0, height: 1.35, color: tokens.textMuted),
        ),
        const SizedBox(height: VoxstenTokens.space16),
        _label(tokens, strings.llmSourceLabel),
        const SizedBox(height: VoxstenTokens.space8),
        Align(
          alignment: Alignment.centerLeft,
          child: SingleChildScrollView(
            scrollDirection: Axis.horizontal,
            child: VoxSegmented<SummarySource>(
              key: const ValueKey<String>('summary-source'),
              value: _source,
              onChanged: _saving ? null : _onSourceChanged,
              options: <VoxSegmentOption<SummarySource>>[
                VoxSegmentOption<SummarySource>(
                  value: SummarySource.ollama,
                  label: strings.llmSourceOllama,
                ),
                VoxSegmentOption<SummarySource>(
                  value: SummarySource.gguf,
                  label: strings.llmSourceGguf,
                ),
                VoxSegmentOption<SummarySource>(
                  value: SummarySource.api,
                  label: strings.llmSourceApi,
                  enabled: !_externalBlocked,
                  tooltip: _externalBlocked
                      ? strings.tr(
                          'Внешний API заблокирован профилем PrivateOffline.',
                          'External API is blocked by the PrivateOffline profile.',
                        )
                      : null,
                ),
              ],
            ),
          ),
        ),
        if (_externalBlocked) ...<Widget>[
          const SizedBox(height: VoxstenTokens.space8),
          Text(
            strings.tr(
              'PrivateOffline: внешние LLM-запросы заблокированы.',
              'PrivateOffline: external LLM requests are blocked.',
            ),
            key: const ValueKey<String>('summary-private-block'),
          ),
        ],
        const SizedBox(height: VoxstenTokens.space16),
        if (_source == SummarySource.ollama)
          _textField(
            context,
            label: strings.llmModelLabel,
            controller: _ollama,
            fieldKey: 'summary-ollama',
            hint: 'qwen3.5:4b',
          ),
        if (_source == SummarySource.gguf)
          _textField(
            context,
            label: strings.llmGgufPathLabel,
            controller: _gguf,
            fieldKey: 'summary-gguf',
            hint: '/path/to/model.gguf',
            monospace: true,
          ),
        if (_apiSelected) ...<Widget>[
          _textField(
            context,
            label: strings.llmEndpointLabel,
            controller: _endpoint,
            fieldKey: 'summary-endpoint',
            hint: 'https://llm.example.test/v1',
            monospace: true,
          ),
          const SizedBox(height: VoxstenTokens.space12),
          _textField(
            context,
            label: strings.llmModelLabel,
            controller: _model,
            fieldKey: 'summary-model',
            hint: 'gpt-test',
          ),
          const SizedBox(height: VoxstenTokens.space12),
          _textField(
            context,
            label: strings.llmApiKeyLabel,
            controller: _apiKey,
            fieldKey: 'summary-api-key',
            hint: strings.tr(
              'Оставьте пустым, чтобы сохранить текущий ключ',
              'Leave blank to keep the stored key',
            ),
            obscure: true,
          ),
          const SizedBox(height: VoxstenTokens.space4),
          Row(
            children: <Widget>[
              Checkbox(
                key: const ValueKey<String>('summary-remove-key'),
                value: _removeKey,
                onChanged: _saving
                    ? null
                    : (value) => setState(() => _removeKey = value ?? false),
              ),
              Expanded(
                child: Text(
                  strings.tr(
                    'Удалить сохранённый API-ключ',
                    'Remove the stored API key',
                  ),
                  style: TextStyle(fontSize: 12.0, color: tokens.textMuted),
                ),
              ),
            ],
          ),
        ],
        const SizedBox(height: VoxstenTokens.space12),
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            Expanded(
              child: _textField(
                context,
                label: strings.llmTemperatureLabel,
                controller: _temperature,
                fieldKey: 'summary-temperature',
                hint: '0.2',
                numeric: true,
              ),
            ),
            const SizedBox(width: VoxstenTokens.space8),
            Expanded(
              child: _textField(
                context,
                label: strings.llmMaxTokensLabel,
                controller: _maxTokens,
                fieldKey: 'summary-maxTokens',
                hint: '1200',
                numeric: true,
              ),
            ),
            const SizedBox(width: VoxstenTokens.space8),
            Expanded(
              child: _textField(
                context,
                label: strings.llmTimeoutLabel,
                controller: _timeout,
                fieldKey: 'summary-timeout',
                hint: '300',
                numeric: true,
              ),
            ),
          ],
        ),
        const SizedBox(height: VoxstenTokens.space16),
        _label(tokens, strings.llmPresetLabel),
        const SizedBox(height: VoxstenTokens.space8),
        Container(
          padding: const EdgeInsets.symmetric(horizontal: VoxstenTokens.space12),
          decoration: BoxDecoration(
            color: tokens.surface2,
            borderRadius: BorderRadius.circular(tokens.radiusSm),
            border: Border.all(color: tokens.border),
          ),
          child: DropdownButton<String>(
            key: const ValueKey<String>('summary-preset'),
            value: _preset,
            isExpanded: true,
            borderRadius: BorderRadius.circular(tokens.radiusSm),
            dropdownColor: tokens.surface,
            style: TextStyle(fontSize: 13.0, color: tokens.text),
            underline: const SizedBox.shrink(),
            items: <DropdownMenuItem<String>>[
              for (final preset in kSummaryPresets)
                DropdownMenuItem<String>(
                  value: preset.id,
                  child: Text(preset.label(strings.locale)),
                ),
            ],
            onChanged: _saving
                ? null
                : (value) {
                    if (value != null) {
                      setState(() => _preset = value);
                    }
                  },
          ),
        ),
        const SizedBox(height: VoxstenTokens.space16),
        Row(
          children: <Widget>[
            VoxButton.primary(
              key: const ValueKey<String>('summary-save'),
              label: strings.actionSave,
              onPressed: _canSave ? _persist : null,
            ),
            const SizedBox(width: VoxstenTokens.space12),
            if (_status != null)
              Expanded(
                child: Text(
                  _status!,
                  key: const ValueKey<String>('summary-status'),
                  style: TextStyle(
                    fontSize: 12.0,
                    color: _statusOk ? tokens.ok : tokens.danger,
                  ),
                ),
              ),
          ],
        ),
      ],
    );
  }

  Widget _label(VoxstenTokens tokens, String text) => Text(
    text,
    style: TextStyle(
      fontSize: 13.0,
      fontWeight: FontWeight.w600,
      color: tokens.text,
    ),
  );

  Widget _textField(
    BuildContext context, {
    required String label,
    required TextEditingController controller,
    required String fieldKey,
    String? hint,
    bool obscure = false,
    bool numeric = false,
    bool monospace = false,
  }) {
    final tokens = context.voxTokens;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        _label(tokens, label),
        const SizedBox(height: VoxstenTokens.space4),
        TextField(
          key: ValueKey<String>(fieldKey),
          controller: controller,
          enabled: !_saving,
          obscureText: obscure,
          keyboardType: numeric
              ? const TextInputType.numberWithOptions(decimal: true)
              : null,
          style: TextStyle(
            fontSize: 13.0,
            color: tokens.text,
            fontFamily: monospace ? 'monospace' : null,
          ),
          decoration: InputDecoration(
            isDense: true,
            hintText: hint,
            hintStyle: TextStyle(fontSize: 12.0, color: tokens.textMuted),
            filled: true,
            fillColor: tokens.surface2,
            contentPadding: const EdgeInsets.symmetric(
              horizontal: VoxstenTokens.space8,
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

  void _onSourceChanged(SummarySource next) {
    if (_saving) {
      return;
    }
    if (next == SummarySource.api && _externalBlocked) {
      setState(() {
        _statusOk = false;
        _status = VoxStrings.of(context).tr(
          'Внешний API заблокирован профилем PrivateOffline.',
          'External API is blocked by the PrivateOffline profile.',
        );
      });
      return;
    }
    setState(() {
      _source = next;
      _status = null;
    });
  }

  Future<void> _persist() async {
    if (_apiSelected && _externalBlocked) {
      setState(() {
        _statusOk = false;
        _status = VoxStrings.of(context).tr(
          'Внешний API заблокирован профилем PrivateOffline.',
          'External API is blocked by the PrivateOffline profile.',
        );
      });
      return;
    }

    final strings = VoxStrings.of(context);
    final savedMessage = strings.tr('Сохранено', 'Saved');
    final failedMessage = strings.tr(
      'Не удалось сохранить настройки.',
      'Could not save preferences.',
    );

    final current = _c.summarySettings;
    // Merge onto the settings already on disk so fields this panel does not
    // expose (notably `auto_summarize`) keep their existing values.
    final next = current.copyWith(
      source: _source.wire,
      endpoint: _endpoint.text.trim(),
      model: _model.text.trim(),
      ollama: _ollama.text.trim(),
      gguf: _gguf.text.trim(),
      temperature: double.tryParse(_temperature.text.trim()) ?? current.temperature,
      maxTokens: int.tryParse(_maxTokens.text.trim()) ?? current.maxTokens,
      timeoutSecs: int.tryParse(_timeout.text.trim()) ?? current.timeoutSecs,
      promptPreset: _sanitizePreset(_preset),
    );

    final key = _apiKey.text.trim();
    final touchesKey =
        _apiSelected && !_externalBlocked && (_removeKey || key.isNotEmpty);

    setState(() {
      _saving = true;
      _status = null;
    });

    try {
      await _c.backend.saveSummarySettings(next);
      _c.summarySettings = next;
      if (touchesKey) {
        await _c.backend.setSummaryApiKey(
          key: _removeKey ? '' : key,
          endpoint: next.endpoint,
        );
      }
      if (!mounted) {
        return;
      }
      setState(() {
        _saving = false;
        _apiKey.clear();
        _removeKey = false;
        _statusOk = true;
        _status = savedMessage;
      });
    } catch (_) {
      if (!mounted) {
        return;
      }
      setState(() {
        _saving = false;
        _statusOk = false;
        _status = failedMessage;
      });
    }
  }
}
