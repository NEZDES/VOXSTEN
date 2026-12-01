import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:voxsten_flutter/bridge/mock_voxsten_backend.dart';
import 'package:voxsten_flutter/bridge/voxsten_models.dart';
import 'package:voxsten_flutter/screens/external_stt_settings_panel.dart';
import 'package:voxsten_flutter/screens/settings_screen.dart';
import 'package:voxsten_flutter/state/voxsten_controller.dart';
import 'package:voxsten_flutter/theme/voxsten_theme.dart';

/// Behavior of the External STT settings surface, exercised through the real
/// [VoxstenController] over [MockVoxstenBackend] — the same path a user takes.
///
/// Every test uses mock/test credentials only. No test performs a real network
/// call: the mock backend never opens a socket, and the panel is asserted to
/// leave the backend untouched until Save is pressed.
void main() {
  const testKey = 'sk-test-not-a-real-key';

  Future<VoxstenController> boot(
    WidgetTester tester, {
    ExternalSttConfig initial = const ExternalSttConfig(),
    WorkstationSettings settings = const WorkstationSettings(),
  }) async {
    final backend = MockVoxstenBackend(
      initialExternalSttConfig: initial,
      initialWorkstationSettings: settings,
    );
    final controller = VoxstenController(backend: backend, autoInit: false);
    addTearDown(controller.dispose);
    await controller.initialize();
    await tester.binding.setSurfaceSize(const Size(1200, 1400));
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
    await tester.pumpAndSettle(const Duration(seconds: 5));
    // Deep-link straight to the External STT section.
    controller.openSettings(SettingsSection.externalStt);
    await tester.pumpAndSettle(const Duration(seconds: 5));
    return controller;
  }

  testWidgets('external STT deep link renders the panel seeded from backend', (
    tester,
  ) async {
    final controller = await boot(
      tester,
      initial: const ExternalSttConfig(
        enabled: true,
        baseUrl: 'https://stt.example.test/v1',
        model: 'gigaam-v3-e2e-rnnt',
        language: 'ru',
        timeoutSecs: 240,
        hasApiKey: true,
      ),
    );

    // Breaks if the deep link stops routing to the panel or the panel stops
    // reading controller.externalSttConfig.
    expect(find.byType(ExternalSttSettingsPanel), findsOneWidget);
    expect(
      find.byKey(const ValueKey<String>('external-stt-panel')),
      findsOneWidget,
    );
    expect(controller.externalSttConfig.baseUrl, 'https://stt.example.test/v1');
    expect(find.text('https://stt.example.test/v1'), findsOneWidget);
    // The stored key is reported only as a boolean badge, never as text.
    expect(find.byKey(const ValueKey<String>('external-stt-key-status')), findsOneWidget);
    expect(controller.externalSttConfig.hasApiKey, isTrue);
    expect(find.text(testKey), findsNothing);
  });

  testWidgets('editing does not persist until Save is pressed', (tester) async {
    final controller = await boot(
      tester,
      initial: const ExternalSttConfig(baseUrl: 'http://127.0.0.1:8787/v1'),
    );

    await tester.enterText(
      find.byKey(const ValueKey<String>('external-stt-base-url')),
      'https://edited.example.test/v1',
    );
    await tester.pump();

    // Breaks if the panel writes on every keystroke instead of on Save.
    expect(controller.externalSttConfig.baseUrl, 'http://127.0.0.1:8787/v1');
    expect(
      find.byKey(const ValueKey<String>('external-stt-dirty')),
      findsOneWidget,
    );

    final save = find.byKey(const ValueKey<String>('external-stt-save'));
    await tester.ensureVisible(save);
    await tester.tap(save);
    await tester.pumpAndSettle(const Duration(seconds: 5));

    // After Save the controller reflects the persisted value.
    expect(controller.externalSttConfig.baseUrl, 'https://edited.example.test/v1');
    expect(
      find.byKey(const ValueKey<String>('external-stt-dirty')),
      findsNothing,
    );
  });

  testWidgets('blank API key keeps the existing key; a new key is stored', (
    tester,
  ) async {
    final controller = await boot(
      tester,
      initial: const ExternalSttConfig(hasApiKey: true),
    );

    // Save with the key field left blank -> backend keeps the existing key.
    final save = find.byKey(const ValueKey<String>('external-stt-save'));
    await tester.ensureVisible(save);
    await tester.tap(save);
    await tester.pumpAndSettle(const Duration(seconds: 5));
    expect(controller.externalSttConfig.hasApiKey, isTrue);

    // Now supply a mock key and save -> still reports a stored key, but the
    // value is never echoed back into the controller or the UI.
    await tester.enterText(
      find.byKey(const ValueKey<String>('external-stt-api-key')),
      testKey,
    );
    await tester.pump();
    await tester.ensureVisible(save);
    await tester.tap(save);
    await tester.pumpAndSettle(const Duration(seconds: 5));

    expect(controller.externalSttConfig.hasApiKey, isTrue);
    // The write-only field is cleared after a successful save.
    final keyField = tester.widget<TextField>(
      find.descendant(
        of: find.byKey(const ValueKey<String>('external-stt-api-key')),
        matching: find.byType(TextField),
      ),
    );
    expect(keyField.controller?.text, isEmpty);
    // The secret never appears anywhere in the widget tree.
    expect(find.text(testKey), findsNothing);
  });

  testWidgets('PrivateOffline profile shows the block notice', (tester) async {
    await boot(
      tester,
      settings: const WorkstationSettings(allowExternalNetwork: false),
    );

    // Breaks if the panel stops mirroring the backend PrivateOffline gate.
    expect(
      find.byKey(const ValueKey<String>('external-stt-private-notice')),
      findsOneWidget,
    );
  });

  testWidgets('Test Connection calls the backend test command', (tester) async {
    final controller = await boot(tester);

    final testBtn = find.byKey(const ValueKey<String>('external-stt-test'));
    await tester.ensureVisible(testBtn);
    await tester.tap(testBtn);
    await tester.pumpAndSettle();

    // The mock returns a single model; the controller surfaces a success toast
    // and no error banner. No socket is opened by the mock.
    expect(controller.errorBanner, isNull);
    expect(controller.toastMessage, isNotNull);
    expect(
      find.byKey(const ValueKey<String>('external-stt-toast')),
      findsOneWidget,
    );
    await tester.pump(const Duration(seconds: 5));
  });
}
