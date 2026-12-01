import 'dart:async';

import 'package:flutter/material.dart';

import '../state/voxsten_controller.dart';
import '../theme/vx_type.dart';
import '../widgets/vox_icons.dart';
import '../widgets/vox_primitives.dart';
import '../widgets/vx_kit.dart';
import 'product_workspace.dart';

class DiagnosticsScreen extends StatelessWidget {
  const DiagnosticsScreen({super.key, required this.controller});

  final VoxstenController controller;

  @override
  Widget build(BuildContext context) {
    return ProductPage(
      key: const ValueKey<String>('diagnostics-screen'),
      title: controller.tr('Диагностика', 'Diagnostics'),
      subtitle: controller.tr(
        'Фактические сведения backend о вычислителе, захвате, sidecar, хранилище и последних ошибках.',
        'Actual backend facts about execution, capture, sidecar, storage and recent errors.',
      ),
      action: VxButton.quiet(
        key: const ValueKey<String>('diagnostics-refresh'),
        label: controller.tr('Обновить', 'Refresh'),
        icon: VoxIconData.refresh,
        onPressed: () => unawaited(controller.refreshHardwareAndProfiles()),
      ),
      child: DiagnosticsPanel(controller: controller),
    );
  }
}

class DiagnosticsPanel extends StatelessWidget {
  const DiagnosticsPanel({super.key, required this.controller});

  final VoxstenController controller;

  @override
  Widget build(BuildContext context) {
    final gpu = controller.gpuStatus;
    final sidecar = controller.sidecarStatus;
    final paths = controller.appPaths;
    final telemetry = controller.selectedTelemetry;
    return Column(
      children: <Widget>[
        ProductSection(
          title: controller.tr('Среда распознавания', 'Recognition runtime'),
          children: <Widget>[
            _FactGrid(
              facts: <(String, String)>[
                (
                  controller.tr('Backend', 'Backend'),
                  gpu?.activeBackend ?? controller.tr('Не сообщён', 'Not reported'),
                ),
                (
                  controller.tr('Провайдер', 'Provider'),
                  gpu?.activeProvider ?? 'CPU',
                ),
                (
                  controller.tr('Устройство', 'Device'),
                  gpu?.activeDevice ?? controller.tr('Не сообщено', 'Not reported'),
                ),
                (
                  controller.tr('Рекомендуемая модель', 'Recommended model'),
                  gpu?.recommendedVariant ?? controller.tr('Не сообщена', 'Not reported'),
                ),
              ],
            ),
            if (gpu?.fallbackReason != null && gpu!.fallbackReason!.isNotEmpty) ...<Widget>[
              const SizedBox(height: 12),
              VxNotice(tone: VxTone.warn, message: gpu.fallbackReason!),
            ],
            if (gpu?.warning != null && gpu!.warning!.isNotEmpty) ...<Widget>[
              const SizedBox(height: 12),
              VxNotice(tone: VxTone.warn, message: gpu.warning!),
            ],
          ],
        ),
        const SizedBox(height: 12),
        ProductSection(
          title: controller.tr('Аппаратное ускорение', 'Hardware acceleration'),
          children: <Widget>[
            _FactGrid(
              facts: <(String, String)>[
                ('CUDA', _yesNo(controller, gpu?.cudaAvailableNow ?? false)),
                ('DirectML', _yesNo(controller, gpu?.directmlAvailableNow ?? false)),
                (
                  controller.tr('CUDA Runtime', 'CUDA runtime'),
                  _yesNo(controller, gpu?.cudaRuntimeInstalled ?? false),
                ),
              ],
            ),
            if (gpu != null)
              for (final device in gpu.gpus) ...<Widget>[
                const SizedBox(height: 14),
                Text(device.name, style: VxType.title(context.voxTokens)),
                const SizedBox(height: 5),
                Text(
                  '${device.totalVramMb ?? 0} MB VRAM · '
                  '${device.freeVramMb ?? 0} MB ${controller.tr('свободно', 'free')} · '
                  '${device.driverVersion ?? controller.tr('драйвер не сообщён', 'driver not reported')}',
                  style: VxType.small(context.voxTokens),
                ),
              ],
          ],
        ),
        const SizedBox(height: 12),
        ProductSection(
          title: controller.tr('Захват аудио', 'Audio capture'),
          children: <Widget>[
            _FactGrid(
              facts: <(String, String)>[
                (
                  controller.tr('Живая запись', 'Live recording'),
                  _yesNo(controller, controller.liveCaptureSupported || controller.androidRecordingSupported),
                ),
                (
                  controller.tr('Захват приложений', 'Application capture'),
                  _yesNo(controller, controller.appCaptureSupported),
                ),
                (
                  controller.tr('Микрофоны', 'Microphones'),
                  '${controller.microphones.length}',
                ),
                (
                  controller.tr('Android host', 'Android host'),
                  _yesNo(controller, controller.androidRecordingSupported),
                ),
              ],
            ),
          ],
        ),
        const SizedBox(height: 12),
        ProductSection(
          title: 'ASR Sidecar',
          children: <Widget>[
            _FactGrid(
              facts: <(String, String)>[
                (
                  controller.tr('Установлен', 'Installed'),
                  _yesNo(controller, sidecar?.installed ?? false),
                ),
                (
                  controller.tr('Запущен', 'Running'),
                  _yesNo(controller, sidecar?.running ?? false),
                ),
                (
                  controller.tr('Провайдеры', 'Providers'),
                  sidecar?.providers.join(', ') ?? controller.tr('Не сообщены', 'Not reported'),
                ),
              ],
            ),
            if (sidecar?.error != null && sidecar!.error!.isNotEmpty) ...<Widget>[
              const SizedBox(height: 12),
              VxNotice(tone: VxTone.danger, message: sidecar.error!),
            ],
          ],
        ),
        if (paths != null) ...<Widget>[
          const SizedBox(height: 12),
          ProductSection(
            title: controller.tr('Профиль и хранилище', 'Profile and storage'),
            children: <Widget>[
              for (final fact in <(String, String)>[
                (controller.tr('Профиль', 'Profile'), paths.profileId),
                (controller.tr('Данные', 'Data'), paths.dataDir),
                (controller.tr('Локальные данные', 'Local data'), paths.localDataDir),
                (controller.tr('Модели', 'Models'), paths.modelsDir),
                (controller.tr('Журналы', 'Logs'), paths.logsDir),
              ]) ...<Widget>[
                Text(fact.$1, style: VxType.small(context.voxTokens)),
                const SizedBox(height: 3),
                SelectableText(fact.$2, style: VxType.mono(context.voxTokens, size: 11)),
                const SizedBox(height: 10),
              ],
            ],
          ),
        ],
        if (telemetry != null) ...<Widget>[
          const SizedBox(height: 12),
          ProductSection(
            title: controller.tr('Последний запуск выбранной записи', 'Selected recording telemetry'),
            children: <Widget>[
              _FactGrid(
                facts: <(String, String)>[
                  (controller.tr('Модель', 'Model'), telemetry.variantId),
                  (controller.tr('Провайдер', 'Provider'), telemetry.provider),
                  (
                    controller.tr('Обработка', 'Processing'),
                    '${telemetry.processMs} ms · RTF ${telemetry.rtf.toStringAsFixed(3)}',
                  ),
                  (
                    controller.tr('Пиковая память', 'Peak memory'),
                    '${telemetry.peakRamMb ?? 0} MB RAM · ${telemetry.peakVramMb ?? 0} MB VRAM',
                  ),
                ],
              ),
            ],
          ),
        ],
        if (controller.errorBanner != null || controller.errorDiagnostics != null) ...<Widget>[
          const SizedBox(height: 12),
          ProductSection(
            title: controller.tr('Последняя ошибка', 'Most recent error'),
            children: <Widget>[
              if (controller.errorBanner != null)
                SelectableText(
                  controller.errorBanner!,
                  style: VxType.body(context.voxTokens, color: context.voxTokens.danger),
                ),
              if (controller.errorDiagnostics != null) ...<Widget>[
                const SizedBox(height: 8),
                SelectableText(
                  controller.errorDiagnostics!,
                  style: VxType.mono(context.voxTokens, size: 11),
                ),
              ],
            ],
          ),
        ],
      ],
    );
  }

  static String _yesNo(VoxstenController controller, bool value) =>
      value ? controller.tr('Да', 'Yes') : controller.tr('Нет', 'No');
}

class _FactGrid extends StatelessWidget {
  const _FactGrid({required this.facts});

  final List<(String, String)> facts;

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        final columns = constraints.maxWidth >= 650 ? 2 : 1;
        final width = columns == 2 ? (constraints.maxWidth - 18) / 2 : constraints.maxWidth;
        return Wrap(
          spacing: 18,
          runSpacing: 14,
          children: <Widget>[
            for (final fact in facts)
              SizedBox(
                width: width,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(fact.$1, style: VxType.small(context.voxTokens)),
                    const SizedBox(height: 3),
                    Text(fact.$2, style: VxType.control(context.voxTokens)),
                  ],
                ),
              ),
          ],
        );
      },
    );
  }
}
