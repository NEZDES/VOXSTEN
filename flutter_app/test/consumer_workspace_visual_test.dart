import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:voxsten_flutter/bridge/mock_voxsten_backend.dart';
import 'package:voxsten_flutter/bridge/voxsten_models.dart';
import 'package:voxsten_flutter/state/voxsten_controller.dart';

import 'consumer_fixture.dart';

void main() {
  // Flutter widget tests otherwise render system faces as blocks (Ahem).
  // These baselines use the same installed type families as the Windows app.
  if (!Platform.isWindows) {
    test('consumer visual baselines require Windows fonts', () {}, skip: true);
    return;
  }

  setUpAll(() async {
    final windows = Platform.environment['WINDIR'] ?? r'C:\Windows';
    for (final (family, faces) in const [
      ('Segoe UI', ['segoeui.ttf', 'seguisb.ttf', 'segoeuib.ttf']),
      ('Georgia', ['georgia.ttf', 'georgiab.ttf']),
      ('Bahnschrift', ['bahnschrift.ttf']),
      // The widget-test engine cannot resolve Windows font fallback reliably.
      ('Cascadia Code', ['consola.ttf']),
      ('Consolas', ['consola.ttf']),
    ]) {
      final loader = FontLoader(family);
      for (final face in faces) {
        loader.addFont(
          File('$windows/Fonts/$face').readAsBytes().then(ByteData.sublistView),
        );
      }
      await loader.load();
    }
  });

  testWidgets('raster capture desk — expanded', (tester) async {
    final backend = MockVoxstenBackend();
    final controller = consumerController(backend);
    await pumpConsumerShell(tester, controller, backend);

    await expectLater(
      find.byKey(const ValueKey<String>('consumer-visual-frame')),
      matchesGoldenFile('goldens/consumer_capture_expanded.png'),
    );
  });

  testWidgets('raster capture desk — compact', (tester) async {
    final backend = MockVoxstenBackend();
    final controller = consumerController(backend);
    await pumpConsumerShell(
      tester,
      controller,
      backend,
      size: const Size(412, 892),
    );

    await expectLater(
      find.byKey(const ValueKey<String>('consumer-visual-frame')),
      matchesGoldenFile('goldens/consumer_capture_compact.png'),
    );
  });

  testWidgets('raster nonempty transcript — expanded', (tester) async {
    final backend = MockVoxstenBackend();
    final controller = consumerController(backend, withTranscript: true);
    await pumpConsumerShell(tester, controller, backend);

    await expectLater(
      find.byKey(const ValueKey<String>('consumer-visual-frame')),
      matchesGoldenFile('goldens/consumer_transcript_expanded.png'),
    );
  });

  testWidgets('raster nonempty transcript — compact', (tester) async {
    final backend = MockVoxstenBackend();
    final controller = consumerController(backend, withTranscript: true);
    await pumpConsumerShell(
      tester,
      controller,
      backend,
      size: const Size(412, 892),
    );

    await expectLater(
      find.byKey(const ValueKey<String>('consumer-visual-frame')),
      matchesGoldenFile('goldens/consumer_transcript_compact.png'),
    );
  });

  testWidgets('raster active transcription — compact Russian', (tester) async {
    final backend = MockVoxstenBackend();
    final controller = consumerController(
      backend,
      withTranscript: true,
      status: TranscriptionStatus.transcribing,
      locale: 'ru',
    );
    await pumpConsumerShell(
      tester,
      controller,
      backend,
      size: const Size(412, 892),
    );

    await expectLater(
      find.byKey(const ValueKey<String>('consumer-visual-frame')),
      matchesGoldenFile('goldens/consumer_processing_compact_ru.png'),
    );
  });

  testWidgets('raster model management — medium', (tester) async {
    final backend = MockVoxstenBackend();
    final controller = consumerController(backend);
    controller.asrCatalog = await backend.listAsrModels();
    controller.openSettings(SettingsSection.models);
    await pumpConsumerShell(
      tester,
      controller,
      backend,
      size: const Size(768, 900),
    );

    await expectLater(
      find.byKey(const ValueKey<String>('consumer-visual-frame')),
      matchesGoldenFile('goldens/consumer_models_medium.png'),
    );
  });
}
