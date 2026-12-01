import 'dart:async';

import 'package:flutter/material.dart';

import '../bridge/voxsten_models.dart';
import '../state/voxsten_controller.dart';
import '../theme/voxsten_tokens.dart';
import '../theme/vx_type.dart';
import '../widgets/vox_icons.dart';
import '../widgets/vox_primitives.dart';
import '../widgets/vx_kit.dart';
import 'product_workspace.dart';

class ModelBrowserScreen extends StatelessWidget {
  const ModelBrowserScreen({super.key, required this.controller});

  final VoxstenController controller;

  @override
  Widget build(BuildContext context) {
    return ProductPage(
      key: const ValueKey<String>('model-browser-screen'),
      title: controller.tr('Модели распознавания', 'Recognition models'),
      subtitle: controller.tr(
        'Назначение, размер, память и реальное состояние установки — без выбора вслепую по техническому идентификатору.',
        'Purpose, size, memory and real installation state — no blind selection by technical identifier.',
      ),
      action: VxIconAction(
        key: const ValueKey<String>('models-refresh'),
        icon: VoxIconData.refresh,
        tooltip: controller.tr('Обновить каталог', 'Refresh catalog'),
        onPressed: () => unawaited(controller.refreshModelCatalog()),
      ),
      child: ModelCatalogPanel(controller: controller),
    );
  }
}

/// Shared by the full model browser and Settings → Models. Every operation is
/// backed by the existing native catalog/download/selection commands.
class ModelCatalogPanel extends StatelessWidget {
  const ModelCatalogPanel({
    super.key,
    required this.controller,
    this.embedded = false,
  });

  final VoxstenController controller;
  final bool embedded;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final catalog = controller.asrCatalog;
    final status = controller.modelStatus;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        _ActiveModelStatus(controller: controller),
        const SizedBox(height: 14),
        ProductSection(
          title: controller.tr('Совместимость и ограничения данных', 'Compatibility and data limits'),
          subtitle: controller.tr(
            'Каталог backend пока передаёт не все характеристики. Неизвестные значения отмечены честно, а не выдуманы.',
            'The backend catalog does not expose every fact yet. Unknown values are marked rather than invented.',
          ),
          children: <Widget>[
            LayoutBuilder(
              builder: (context, constraints) {
                final wide = constraints.maxWidth >= 720;
                final facts = <Widget>[
                  _ContractFact(
                    key: const ValueKey<String>('model-language-support'),
                    icon: VoxIconData.transcript,
                    label: controller.tr('Языки', 'Languages'),
                    value: controller.tr(
                      'Не переданы каталогом моделей',
                      'Not exposed by the model catalog',
                    ),
                  ),
                  _ContractFact(
                    key: const ValueKey<String>('model-platform-support'),
                    icon: VoxIconData.appWindow,
                    label: controller.tr('Платформы', 'Platforms'),
                    value: controller.tr(
                      'Совместимость платформы не передана',
                      'Platform compatibility not exposed',
                    ),
                  ),
                  _ContractFact(
                    key: const ValueKey<String>('model-diarization-support'),
                    icon: VoxIconData.diarize,
                    label: controller.tr('Диаризация', 'Diarization'),
                    value: controller.tr(
                      'Отдельная модель WeSpeaker; связь с вариантом ASR не передана',
                      'Separate WeSpeaker model; per-ASR-variant compatibility not exposed',
                    ),
                  ),
                ];
                if (wide) {
                  return Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: <Widget>[
                      for (var i = 0; i < facts.length; i++) ...<Widget>[
                        Expanded(child: facts[i]),
                        if (i < facts.length - 1) const SizedBox(width: 16),
                      ],
                    ],
                  );
                }
                return Column(
                  children: <Widget>[
                    for (final fact in facts) ...<Widget>[
                      fact,
                      const SizedBox(height: 12),
                    ],
                  ],
                );
              },
            ),
          ],
        ),
        const SizedBox(height: 20),
        Row(
          children: <Widget>[
            Expanded(
              child: Text(
                controller.tr('Доступные варианты', 'Available variants'),
                style: VxType.headline(tokens, size: 21),
              ),
            ),
            if (catalog != null)
              Text(
                controller.tr(
                  '${catalog.variants.length} в каталоге',
                  '${catalog.variants.length} in catalog',
                ),
                style: VxType.small(tokens),
              ),
          ],
        ),
        const SizedBox(height: 12),
        if (catalog == null)
          ProductSection(
            title: controller.tr('Каталог не загружен', 'Catalog unavailable'),
            children: <Widget>[
              Text(
                controller.tr(
                  'Не удалось получить список моделей. Обновите каталог; текущая установка не изменяется автоматически.',
                  'The model list could not be loaded. Refresh it; the current installation is never changed automatically.',
                ),
                style: VxType.body(tokens),
              ),
              const SizedBox(height: 12),
              VxButton(
                label: controller.tr('Повторить загрузку каталога', 'Retry catalog load'),
                icon: VoxIconData.refresh,
                onPressed: () => unawaited(controller.refreshModelCatalog()),
              ),
            ],
          )
        else if (catalog.variants.isEmpty)
          Text(
            controller.tr('Backend вернул пустой каталог.', 'The backend returned an empty catalog.'),
            style: VxType.body(tokens),
          )
        else
          for (final variant in catalog.variants) ...<Widget>[
            ModelVariantCard(
              controller: controller,
              variant: variant,
              active: variant.id == catalog.selected,
              hardwareRecommended:
                  controller.gpuStatus?.recommendedVariant == variant.id,
              embedded: embedded,
            ),
            const SizedBox(height: 10),
          ],
        if (status.error != null && !status.downloading) ...<Widget>[
          const SizedBox(height: 12),
          VxNotice(tone: VxTone.danger, message: status.error!),
        ],
      ],
    );
  }
}

class _ActiveModelStatus extends StatelessWidget {
  const _ActiveModelStatus({required this.controller});

  final VoxstenController controller;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final status = controller.modelStatus;
    final progress = status.totalBytes > 0
        ? (status.downloadedBytes / status.totalBytes).clamp(0.0, 1.0).toDouble()
        : null;
    return ProductSection(
      title: controller.tr('Текущее состояние', 'Current state'),
      children: <Widget>[
        Wrap(
          spacing: 8,
          runSpacing: 8,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: <Widget>[
            VoxBadge(
              key: const ValueKey<String>('models-base-status'),
              label: status.downloading
                  ? controller.tr('Загрузка…', 'Downloading…')
                  : status.installed
                  ? controller.tr('Полностью установлен', 'Fully installed')
                  : controller.tr('Не установлен', 'Not installed'),
              tone: status.downloading
                  ? VoxBadgeTone.warn
                  : status.installed
                  ? VoxBadgeTone.ok
                  : VoxBadgeTone.danger,
            ),
            if (controller.asrCatalog != null)
              Text(
                controller.asrCatalog!.selected,
                style: VxType.mono(tokens, size: 11),
              ),
          ],
        ),
        if (status.downloading) ...<Widget>[
          const SizedBox(height: 14),
          VxProgressLine(
            key: const ValueKey<String>('model-download-progress'),
            value: progress,
          ),
          const SizedBox(height: 8),
          Text(
            status.totalBytes > 0
                ? '${(status.downloadedBytes / 1048576).toStringAsFixed(1)} / '
                      '${(status.totalBytes / 1048576).toStringAsFixed(1)} MB'
                : controller.tr('Подготовка загрузки…', 'Preparing download…'),
            style: VxType.mono(tokens, size: 11),
          ),
          const SizedBox(height: 12),
          VxButton(
            key: const ValueKey<String>('models-cancel-download'),
            label: controller.tr('Отменить загрузку', 'Cancel download'),
            icon: VoxIconData.close,
            kind: VxButtonKind.danger,
            onPressed: () => unawaited(controller.cancelBaseModelDownload()),
          ),
        ],
        if ((controller.modelDirectoryPath ?? controller.appPaths?.modelsDir ?? '')
            .isNotEmpty) ...<Widget>[
          const SizedBox(height: 12),
          SelectableText(
            controller.modelDirectoryPath ?? controller.appPaths!.modelsDir,
            style: VxType.small(tokens),
          ),
        ],
      ],
    );
  }
}

class ModelVariantCard extends StatelessWidget {
  const ModelVariantCard({
    super.key,
    required this.controller,
    required this.variant,
    required this.active,
    required this.hardwareRecommended,
    this.embedded = false,
  });

  final VoxstenController controller;
  final VariantInfo variant;
  final bool active;
  final bool hardwareRecommended;
  final bool embedded;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final busy = controller.asrVariantBusy ||
        controller.modelStatus.downloading ||
        controller.isRecording ||
        controller.liveFinalizing;
    final sizeMb = variant.totalBytes / 1048576.0;
    return Container(
      key: ValueKey<String>('model-row-${variant.id}'),
      padding: const EdgeInsets.all(16),
      decoration: BoxDecoration(
        color: active ? tokens.accentWash : tokens.surface2,
        border: Border.all(
          color: active ? tokens.accentFill : tokens.border,
        ),
        borderRadius: BorderRadius.circular(tokens.radiusMd),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(variant.displayName, style: VxType.title(tokens, size: 16)),
                    if (variant.recommendedUse.isNotEmpty) ...<Widget>[
                      const SizedBox(height: 5),
                      Text(
                        variant.recommendedUse,
                        style: VxType.body(tokens, size: 13, color: tokens.textMuted),
                      ),
                    ],
                  ],
                ),
              ),
              const SizedBox(width: 12),
              VoxBadge(
                label: active
                    ? controller.tr('Активна', 'In use')
                    : variant.installed
                    ? controller.tr('Установлена', 'Installed')
                    : controller.tr('Не установлена', 'Not installed'),
                tone: active
                    ? VoxBadgeTone.accent
                    : variant.installed
                    ? VoxBadgeTone.ok
                    : VoxBadgeTone.neutral,
              ),
            ],
          ),
          if (hardwareRecommended) ...<Widget>[
            const SizedBox(height: 10),
            VoxBadge(
              label: controller.tr(
                'Рекомендована для этого оборудования',
                'Recommended for this hardware',
              ),
              tone: VoxBadgeTone.ok,
              icon: VoxIconData.gpu,
            ),
          ],
          const SizedBox(height: 16),
          LayoutBuilder(
            builder: (context, constraints) {
              final columns = constraints.maxWidth >= 620 ? 3 : 2;
              final width = (constraints.maxWidth - (columns - 1) * 16) / columns;
              return Wrap(
                spacing: 16,
                runSpacing: 14,
                children: <Widget>[
                  _ModelFact(
                    width: width,
                    label: controller.tr('Размер загрузки', 'Download size'),
                    value: '${sizeMb.toStringAsFixed(sizeMb >= 100 ? 0 : 1)} MB',
                  ),
                  _ModelFact(
                    width: width,
                    label: controller.tr('Память GPU', 'GPU memory'),
                    value: variant.vramHintMb > 0
                        ? controller.tr(
                            '≈ ${variant.vramHintMb} МБ VRAM',
                            '≈ ${variant.vramHintMb} MB VRAM',
                          )
                        : controller.tr('Не указано', 'Not reported'),
                  ),
                  _ModelFact(
                    width: width,
                    label: controller.tr('Среда выполнения', 'Runtime'),
                    value: variant.backend.isEmpty
                        ? controller.tr('Не указана', 'Not reported')
                        : variant.backend,
                  ),
                  _ModelFact(
                    width: width,
                    label: controller.tr('Точность', 'Precision'),
                    value: variant.precision.isEmpty
                        ? controller.tr('Не указана', 'Not reported')
                        : variant.precision.toUpperCase(),
                  ),
                  _ModelFact(
                    width: width,
                    label: controller.tr('Активация', 'Activation'),
                    value: active
                        ? controller.tr('Выбрана backend', 'Selected by backend')
                        : variant.installed
                        ? controller.tr('Готова к выбору', 'Ready to select')
                        : controller.tr('Требуется загрузка', 'Download required'),
                  ),
                ],
              );
            },
          ),
          const SizedBox(height: 16),
          if (!(active && variant.installed))
            VxButton(
              key: ValueKey<String>(
                '${variant.installed ? 'model-select' : 'model-download'}-${variant.id}',
              ),
              label: variant.installed
                  ? controller.tr('Использовать модель', 'Use this model')
                  : controller.tr('Скачать и использовать', 'Download and use'),
              icon: variant.installed ? VoxIconData.check : VoxIconData.download,
              kind: VxButtonKind.primary,
              onPressed: busy
                  ? null
                  : () => unawaited(
                      controller.selectOrDownloadAsrVariant(variant),
                    ),
            ),
          if (controller.asrVariantBusy && !active) ...<Widget>[
            const SizedBox(height: 10),
            const VxProgressLine(),
          ],
        ],
      ),
    );
  }
}

class _ModelFact extends StatelessWidget {
  const _ModelFact({
    required this.width,
    required this.label,
    required this.value,
  });

  final double width;
  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    return SizedBox(
      width: width,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Text(label, style: VxType.small(tokens, size: 10.5)),
          const SizedBox(height: 3),
          Text(value, style: VxType.control(tokens, size: 12)),
        ],
      ),
    );
  }
}

class _ContractFact extends StatelessWidget {
  const _ContractFact({
    super.key,
    required this.icon,
    required this.label,
    required this.value,
  });

  final VoxIconData icon;
  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    return Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        VoxIcon(icon, size: 18, color: tokens.accentText),
        const SizedBox(width: 10),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Text(label, style: VxType.control(tokens, size: 12)),
              const SizedBox(height: 4),
              Text(value, style: VxType.small(tokens, size: 11)),
            ],
          ),
        ),
      ],
    );
  }
}
