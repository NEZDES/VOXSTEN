import 'package:flutter/material.dart';

import '../bridge/voxsten_models.dart';
import '../l10n/strings.dart';
import '../state/voxsten_controller.dart';
import '../theme/voxsten_tokens.dart';
import '../widgets/vox_controls.dart';
import '../widgets/vox_dialogs.dart';
import '../widgets/vox_icons.dart';
import '../widgets/vox_primitives.dart';
import '../widgets/vx_kit.dart';
import 'advanced_engine_panel.dart';
import 'external_stt_settings_panel.dart';
import 'summary_settings_panel.dart';

/// Outcomes-first preferences over the existing [VoxstenController] state.
///
/// The basic view answers what happens after a recording and which recognition
/// model is used. Engine, provider, external-service and LLM configuration stay
/// together in a distinct advanced view. Every action uses an existing
/// controller command; opening settings never installs or selects anything.
class SettingsScreen extends StatelessWidget {
  const SettingsScreen({super.key, required this.controller});

  final VoxstenController controller;

  static const double _bodyMaxHeight = 560.0;

  @override
  Widget build(BuildContext context) {
    final strings = VoxStrings.of(context);
    final section = controller.requestedSettingsSection;
    final showAdvanced = controller.settingsShowAdvanced;
    final showAppearance = !showAdvanced && section != SettingsSection.models;

    return VoxDialog(
      title: strings.settingsTitle,
      subtitle: showAdvanced
          ? controller.tr(
              'Профили, устройства обработки и внешние сервисы.',
              'Profiles, processing devices and external services.',
            )
          : controller.tr(
              'Внешний вид, язык, действия после расшифровки и модель распознавания.',
              'Appearance, language, what happens after transcription, and the recognition model.',
            ),
      icon: VoxIconData.settings,
      maxWidth: 680.0,
      onClose: controller.closeSettings,
      actions: <Widget>[
        if (controller.modelStatus.downloading)
          VoxButton.destructive(
            key: const ValueKey<String>('models-cancel-download'),
            label: strings.modelCancelDownloadAction,
            onPressed: controller.cancelBaseModelDownload,
          ),
        VoxButton.secondary(
          label: showAdvanced
              ? controller.tr('Основные', 'Basic')
              : controller.tr('Дополнительно', 'Advanced'),
          onPressed: () => controller.openSettings(
            showAdvanced
                ? SettingsSection.appearance
                : SettingsSection.hardware,
          ),
        ),
        VoxButton.secondary(
          label: strings.actionClose,
          onPressed: controller.closeSettings,
        ),
      ],
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxHeight: _bodyMaxHeight),
        child: SingleChildScrollView(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              VxChoice<String>(
                key: const ValueKey<String>('settings-level'),
                keyPrefix: 'settings-level',
                value: showAdvanced ? 'advanced' : 'basic',
                options: <VxOption<String>>[
                  VxOption<String>('basic', controller.tr('Основные', 'Basic')),
                  VxOption<String>(
                    'advanced',
                    controller.tr('Дополнительно', 'Advanced'),
                  ),
                ],
                onChanged: (level) => controller.openSettings(
                  level == 'advanced'
                      ? SettingsSection.hardware
                      : SettingsSection.appearance,
                ),
              ),
              const SizedBox(height: VoxstenTokens.space16),
              if (showAdvanced)
                _buildAdvanced(context, section)
              else ...<Widget>[
                if (showAppearance) ...<Widget>[
                  _buildAppearance(context),
                  const SizedBox(height: VoxstenTokens.space24),
                  _buildWorkflow(context),
                  const SizedBox(height: VoxstenTokens.space24),
                ],
                _buildModels(context),
              ],
            ],
          ),
        ),
      ),
    );
  }

  Widget _buildAppearance(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final prefs = controller.uiPrefs;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        _SectionHeader(
          label: strings.settingsSectionAppearance,
          color: tokens.textMuted,
        ),
        _PreferenceRow(
          label: strings.settingsThemeLabel,
          description: strings.settingsThemeDescription,
          child: VoxSegmented<String>(
            value: prefs.theme,
            onChanged: controller.setThemePreference,
            options: <VoxSegmentOption<String>>[
              VoxSegmentOption<String>(
                value: 'system',
                label: strings.themeOptionSystem,
              ),
              VoxSegmentOption<String>(
                value: 'light',
                label: strings.themeOptionLight,
              ),
              VoxSegmentOption<String>(
                value: 'dark',
                label: strings.themeOptionDark,
              ),
            ],
          ),
        ),
        const SizedBox(height: VoxstenTokens.space16),
        _PreferenceRow(
          label: strings.settingsLanguageLabel,
          description: strings.settingsLanguageDescription,
          child: VoxSegmented<String>(
            value: prefs.locale,
            onChanged: controller.setLocalePreference,
            options: <VoxSegmentOption<String>>[
              VoxSegmentOption<String>(
                value: 'ru',
                label: strings.languageOptionRu,
              ),
              VoxSegmentOption<String>(
                value: 'en',
                label: strings.languageOptionEn,
              ),
            ],
          ),
        ),
      ],
    );
  }

  Widget _buildAdvanced(BuildContext context, SettingsSection? section) {
    final active = switch (section) {
      SettingsSection.externalStt => SettingsSection.externalStt,
      SettingsSection.summary => SettingsSection.summary,
      _ => SettingsSection.hardware,
    };
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        _SectionHeader(
          label: controller.tr('Дополнительные настройки', 'Advanced settings'),
          color: context.voxTokens.textMuted,
        ),
        Text(
          controller.tr(
            'Профили, вычислители и внешние сервисы. Эти параметры не нужны для обычной расшифровки.',
            'Profiles, processing devices and external services. These controls are not needed for everyday transcription.',
          ),
          style: TextStyle(
            fontSize: 12.5,
            height: 1.4,
            color: context.voxTokens.textMuted,
          ),
        ),
        const SizedBox(height: VoxstenTokens.space12),
        VxChoice<SettingsSection>(
          key: const ValueKey<String>('settings-advanced-section'),
          keyPrefix: 'settings-advanced-section',
          value: active,
          options: <VxOption<SettingsSection>>[
            VxOption<SettingsSection>(
              SettingsSection.hardware,
              controller.tr('Движок и профили', 'Engine & profiles'),
            ),
            VxOption<SettingsSection>(
              SettingsSection.externalStt,
              controller.tr('Внешнее STT', 'External STT'),
            ),
            VxOption<SettingsSection>(
              SettingsSection.summary,
              controller.tr('Сводка и LLM', 'Summary & LLM'),
            ),
          ],
          onChanged: controller.openSettings,
        ),
        const SizedBox(height: VoxstenTokens.space16),
        switch (active) {
          SettingsSection.externalStt => ExternalSttSettingsPanel(
            controller: controller,
          ),
          SettingsSection.summary => SummarySettingsPanel(
            controller: controller,
          ),
          _ => AdvancedEnginePanel(controller: controller),
        },
      ],
    );
  }

  Widget _buildWorkflow(BuildContext context) {
    final tokens = context.voxTokens;
    final settings = controller.workstationSettings;
    return Column(
      key: const ValueKey<String>('settings-workflow'),
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        _SectionHeader(
          label: controller.tr('После расшифровки', 'After transcription'),
          color: tokens.textMuted,
        ),
        Text(
          controller.tr(
            'Выберите, какой результат должен быть готов без лишних действий.',
            'Choose which result should be ready without extra steps.',
          ),
          style: TextStyle(fontSize: 12.5, color: tokens.textMuted),
        ),
        const SizedBox(height: VoxstenTokens.space8),
        VxSwitchRow(
          key: const ValueKey<String>('settings-auto-diarize'),
          title: controller.tr(
            'Разделять спикеров автоматически',
            'Identify speakers automatically',
          ),
          subtitle: controller.tr(
            'Новые записи получают разметку спикеров по умолчанию.',
            'New recordings use speaker separation by default.',
          ),
          value: settings.defaultDiarize,
          onChanged: (value) {
            controller.updateWorkstationSettings(
              settings.copyWith(defaultDiarize: value),
            );
          },
        ),
        const VxRule(),
        VxSwitchRow(
          key: const ValueKey<String>('settings-auto-summarize'),
          title: controller.tr(
            'Создавать сводку автоматически',
            'Create a summary automatically',
          ),
          subtitle: controller.tr(
            'Сводка готовится после завершения новой расшифровки.',
            'A summary is prepared when a new transcript finishes.',
          ),
          value: settings.autoSummarize,
          onChanged: (value) {
            controller.updateWorkstationSettings(
              settings.copyWith(autoSummarize: value),
            );
          },
        ),
        const SizedBox(height: VoxstenTokens.space12),
        Text(
          controller.tr('Автоматическое копирование', 'Automatic copying'),
          style: TextStyle(
            fontSize: 13.0,
            fontWeight: FontWeight.w600,
            color: tokens.text,
          ),
        ),
        const SizedBox(height: VoxstenTokens.space4),
        Text(
          controller.tr(
            'Что помещать в буфер обмена, когда результат готов.',
            'What to place on the clipboard when the result is ready.',
          ),
          style: TextStyle(fontSize: 12.0, color: tokens.textMuted),
        ),
        const SizedBox(height: VoxstenTokens.space4),
        VxChoice<AutoCopyMode>(
          key: const ValueKey<String>('settings-auto-copy'),
          keyPrefix: 'settings-auto-copy',
          value: settings.autoCopy,
          options: <VxOption<AutoCopyMode>>[
            VxOption<AutoCopyMode>(
              AutoCopyMode.off,
              controller.tr('Ничего', 'Off'),
            ),
            VxOption<AutoCopyMode>(
              AutoCopyMode.transcript,
              controller.tr('Текст', 'Transcript'),
            ),
            VxOption<AutoCopyMode>(
              AutoCopyMode.summary,
              controller.tr('Сводку', 'Summary'),
            ),
          ],
          onChanged: (mode) {
            controller.updateWorkstationSettings(
              settings.copyWith(autoCopy: mode),
            );
          },
        ),
      ],
    );
  }

  Widget _buildModels(BuildContext context) {
    final tokens = context.voxTokens;
    final catalog = controller.asrCatalog;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        _SectionHeader(
          label: controller.tr(
            'Модель распознавания речи',
            'Speech recognition model',
          ),
          color: tokens.textMuted,
        ),
        Text(
          controller.tr(
            'Выберите качество и скорость для новых записей. Модель скачивается один раз и работает на этом устройстве.',
            'Choose the quality and speed for new recordings. Download a model once, then use it on this device.',
          ),
          style: TextStyle(
            fontSize: 12.5,
            height: 1.4,
            color: tokens.textMuted,
          ),
        ),
        const SizedBox(height: VoxstenTokens.space12),
        _ModelStatusRow(controller: controller),
        if (catalog != null && catalog.variants.isNotEmpty) ...<Widget>[
          const SizedBox(height: VoxstenTokens.space12),
          for (final variant in catalog.variants)
            _VariantRow(
              controller: controller,
              variant: variant,
              activeId: catalog.selected,
            ),
        ] else ...<Widget>[
          const SizedBox(height: VoxstenTokens.space12),
          Text(
            controller.modelStatus.installed
                ? controller.tr(
                    'Другие модели сейчас недоступны. Распознавание готово к работе.',
                    'Other models cannot be listed right now. Transcription is ready.',
                  )
                : controller.tr(
                    'Не удалось загрузить список моделей. Откройте настройки ещё раз.',
                    'The model list could not be loaded. Reopen Settings to try again.',
                  ),
            style: TextStyle(fontSize: 12.0, color: tokens.textMuted),
          ),
        ],
      ],
    );
  }
}

class _SectionHeader extends StatelessWidget {
  const _SectionHeader({required this.label, required this.color});

  final String label;
  final Color color;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.only(bottom: VoxstenTokens.space8),
      child: Text(
        label,
        style: TextStyle(
          fontSize: 12.0,
          fontWeight: FontWeight.w600,
          letterSpacing: 0.4,
          color: color,
        ),
      ),
    );
  }
}

/// Base model facts from [ModelStatus], phrased around the user's next action.
class _ModelStatusRow extends StatelessWidget {
  const _ModelStatusRow({required this.controller});

  final VoxstenController controller;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final status = controller.modelStatus;
    final VoxBadgeTone tone;
    final String label;
    if (status.downloading) {
      tone = VoxBadgeTone.warn;
      label = controller.tr('Загрузка…', 'Downloading…');
    } else if (status.installed) {
      tone = VoxBadgeTone.ok;
      label = controller.tr('Полностью установлен', 'Fully installed');
    } else {
      tone = VoxBadgeTone.danger;
      label = controller.tr('Не установлен', 'Not installed');
    }

    final detailParts = <String>[];
    if (status.downloading && status.totalBytes > 0) {
      detailParts.add(
        '${status.downloadedBytes ~/ 1048576} / ${status.totalBytes ~/ 1048576} MB',
      );
    } else if (!status.installed && status.totalBytes > 0) {
      detailParts.add(
        controller.tr(
          'Ожидаемый размер ${status.totalBytes ~/ 1048576} МБ',
          'Expected size ${status.totalBytes ~/ 1048576} MB',
        ),
      );
    }
    if (status.error != null && status.error!.isNotEmpty) {
      detailParts.add(
        controller.tr(
          'Операция с моделью не завершена. Попробуйте ещё раз.',
          'The model operation did not complete. Try again.',
        ),
      );
    }

    return Container(
      padding: const EdgeInsets.all(VoxstenTokens.space12),
      decoration: BoxDecoration(
        color: tokens.surface2,
        borderRadius: BorderRadius.circular(tokens.radiusMd),
        border: Border.all(color: tokens.border),
      ),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          VoxBadge(
            key: const ValueKey<String>('models-base-status'),
            label: label,
            tone: tone,
          ),
          const SizedBox(width: VoxstenTokens.space12),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: <Widget>[
                Text(
                  status.installed
                      ? controller.tr(
                          'Можно расшифровывать',
                          'Ready to transcribe',
                        )
                      : controller.tr(
                          'Базовая модель распознавания',
                          'Base recognition model',
                        ),
                  style: TextStyle(
                    fontSize: 13.0,
                    fontWeight: FontWeight.w600,
                    color: tokens.text,
                  ),
                ),
                if (detailParts.isNotEmpty)
                  Text(
                    detailParts.join(' · '),
                    style: TextStyle(fontSize: 12.0, color: tokens.textMuted),
                  ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

/// One real catalogue entry. Installed variants are selected; missing variants
/// are downloaded only after their explicit button is pressed.
class _VariantRow extends StatelessWidget {
  const _VariantRow({
    required this.controller,
    required this.variant,
    required this.activeId,
  });

  final VoxstenController controller;
  final VariantInfo variant;
  final String activeId;

  bool get _isActive => variant.id == activeId;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final busy =
        controller.asrVariantBusy ||
        controller.modelStatus.downloading ||
        controller.isRecording ||
        controller.liveFinalizing;
    final sizeMb = (variant.totalBytes / 1048576.0).round();
    final facts = <String>[
      if (variant.precision.isNotEmpty) variant.precision,
      if (variant.backend.isNotEmpty) variant.backend,
      '$sizeMb MB',
    ];

    final action = _isActive && variant.installed
        ? Text(
            controller.tr('Используется', 'In use'),
            style: TextStyle(fontSize: 12.0, color: tokens.textMuted),
          )
        : VoxButton.secondary(
            key: ValueKey<String>(
              '${variant.installed ? 'model-select' : 'model-download'}-'
              '${variant.id}',
            ),
            label: variant.installed
                ? strings.modelSelectAction
                : strings.modelDownloadAction,
            icon: variant.installed ? VoxIconData.check : VoxIconData.download,
            onPressed: busy
                ? null
                : () => controller.selectOrDownloadAsrVariant(variant),
          );

    return Container(
      key: ValueKey<String>('model-row-${variant.id}'),
      margin: const EdgeInsets.only(bottom: VoxstenTokens.space8),
      padding: const EdgeInsets.all(VoxstenTokens.space12),
      decoration: BoxDecoration(
        color: _isActive
            ? tokens.accentFill.withValues(alpha: tokens.isDark ? 0.08 : 0.04)
            : Colors.transparent,
        borderRadius: BorderRadius.circular(tokens.radiusMd),
        border: Border.all(
          color: _isActive ? tokens.accentFill : tokens.border,
        ),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          if (variant.recommendedUse.isNotEmpty)
            Text(
              variant.recommendedUse,
              style: TextStyle(fontSize: 12.5, color: tokens.accentText),
            ),
          Text(
            variant.displayName,
            style: TextStyle(fontWeight: FontWeight.w600, color: tokens.text),
          ),
          Text(
            facts.join(' · '),
            style: TextStyle(fontSize: 12, color: tokens.textMuted),
          ),
          const SizedBox(height: VoxstenTokens.space8),
          Wrap(
            spacing: VoxstenTokens.space8,
            runSpacing: VoxstenTokens.space4,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: <Widget>[_buildBadge(strings), action],
          ),
        ],
      ),
    );
  }

  Widget _buildBadge(VoxStrings strings) {
    if (!variant.installed) {
      return VoxBadge(
        label: strings.modelNotReadyBadge,
        tone: VoxBadgeTone.neutral,
      );
    }
    return VoxBadge(
      label: _isActive
          ? strings.modelSelectedBadge
          : strings.modelInstalledBadge,
      tone: _isActive ? VoxBadgeTone.accent : VoxBadgeTone.ok,
    );
  }
}

class _PreferenceRow extends StatelessWidget {
  const _PreferenceRow({
    required this.label,
    required this.description,
    required this.child,
  });

  final String label;
  final String description;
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
        const SizedBox(height: VoxstenTokens.space4),
        Text(
          description,
          style: TextStyle(
            fontSize: 12.0,
            height: 1.35,
            color: tokens.textMuted,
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
