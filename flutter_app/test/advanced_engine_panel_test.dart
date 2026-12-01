import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:voxsten_flutter/bridge/mock_voxsten_backend.dart';
import 'package:voxsten_flutter/bridge/voxsten_models.dart';
import 'package:voxsten_flutter/screens/advanced_engine_panel.dart';
import 'package:voxsten_flutter/screens/settings_screen.dart';
import 'package:voxsten_flutter/state/voxsten_controller.dart';
import 'package:voxsten_flutter/theme/voxsten_theme.dart';
import 'package:voxsten_flutter/widgets/vox_primitives.dart';

/// Behavior of the Advanced engine/profile settings surface, exercised through
/// the real [VoxstenController] over [MockVoxstenBackend] — the same path a
/// user takes. Each test names the production change that would break it.
void main() {
  Future<VoxstenController> boot(WidgetTester tester) async {
    final backend = MockVoxstenBackend();
    final controller = VoxstenController(backend: backend, autoInit: false);
    addTearDown(controller.dispose);
    await controller.initialize();
    await tester.binding.setSurfaceSize(const Size(1600, 1200));
    addTearDown(() => tester.binding.setSurfaceSize(null));
    await tester.pumpWidget(
      MaterialApp(
        theme: VoxstenTheme.dark(),
        home: Scaffold(
          body: SingleChildScrollView(
            child: SizedBox(
              width: 560,
              child: ListenableBuilder(
                listenable: controller,
                builder: (context, child) =>
                    SettingsScreen(controller: controller),
              ),
            ),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    return controller;
  }

  testWidgets('hardware deep link lands on the advanced engine panel', (
    tester,
  ) async {
    final controller = await boot(tester);
    controller.closeSettings();
    await tester.pumpAndSettle();
    controller.openSettings(SettingsSection.hardware);
    await tester.pumpAndSettle();

    // Breaks if deep links stop rendering the engine panel (e.g. a missing
    // settings-boundary controller getter or showAdvanced gating).
    expect(controller.settingsShowAdvanced, isTrue);
    expect(find.byType(AdvancedEnginePanel), findsOneWidget);
    expect(
      find.byKey(const ValueKey<String>('advanced-engine-headless')),
      findsOneWidget,
    );
    // The ordinary theme section is hidden on an advanced deep link.
    expect(find.text('Тема оформления'), findsNothing);
  });

  testWidgets('engine boundary shows the profile the backend reports', (
    tester,
  ) async {
    final controller = await boot(tester);
    controller.openSettings(SettingsSection.workflow);
    await tester.pumpAndSettle();

    // Profile facts come from backend.listProfiles + getWorkstationSettings.
    expect(controller.settingsActiveProfile, isNotNull);
    expect(controller.settingsActiveProfile?.id, 'russian_fast');
    expect(controller.settingsActiveProfile?.name, 'Быстрый русский');
    expect(controller.settingsProfileModified, isFalse);
    expect(find.text('Быстрый русский'), findsOneWidget);
  });

  testWidgets('device mode choice persists through setDeviceConfig', (
    tester,
  ) async {
    final controller = await boot(tester);
    controller.openSettings(SettingsSection.hardware);
    await tester.pumpAndSettle();

    expect(controller.deviceConfig.mode, DeviceMode.auto);
    // Real segmented control option, not a decorative slider.
    final choice = find.text('CPU Only');
    await tester.ensureVisible(choice);
    await tester.tap(choice);
    await tester.pump(const Duration(seconds: 4));

    // Breaks if the panel bypasses the controller and only caches locally.
    expect(controller.deviceConfig.mode, DeviceMode.cpuOnly);
    expect(controller.deviceConfig.preferredGpu, PreferredGpuProvider.auto);
  });

  testWidgets('GPU-only mode is refused while no CUDA provider is available', (
    tester,
  ) async {
    final controller = await boot(tester);
    controller.openSettings(SettingsSection.hardware);
    await tester.pumpAndSettle();

    final report = controller.gpuStatus;
    expect(report, isNotNull);
    expect(report!.cudaAvailableNow, isFalse);

    final choice = find.text('GPU Only');
    await tester.ensureVisible(choice);
    await tester.tap(choice);
    await tester.pumpAndSettle();

    // A strict GPU request with no verified CUDA capability must not be
    // written silently — the mode stays as it was.
    expect(controller.deviceConfig.mode, DeviceMode.auto);
    expect(controller.deviceConfig.mode, isNot(DeviceMode.gpuOnly));
  });

  testWidgets('sidecar status is reported honestly when not installed', (
    tester,
  ) async {
    final controller = await boot(tester);
    controller.openSettings(SettingsSection.hardware);
    await tester.pumpAndSettle();

    final sidecar = controller.sidecarStatus;
    expect(sidecar, isNotNull);
    expect(sidecar!.installed, isFalse);
    expect(find.text('Stopped'), findsOneWidget);
  });

  testWidgets('settings stay usable if profile and device calls fail', (
    tester,
  ) async {
    final controller = await boot(tester);
    controller.openSettings(SettingsSection.hardware);
    await tester.pumpAndSettle();

    // Clearing backend-side facts must not throw out of build.
    controller.profiles = const <WorkstationProfile>[];
    controller.gpuStatus = null;
    controller.sidecarStatus = null;
    await tester.pump();

    expect(tester.takeException(), isNull);
    expect(find.byType(AdvancedEnginePanel), findsOneWidget);
    expect(find.byType(VoxBadge), findsWidgets);
  });
}
