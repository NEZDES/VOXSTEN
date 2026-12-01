import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:voxsten_flutter/bridge/mock_voxsten_backend.dart';
import 'package:voxsten_flutter/bridge/voxsten_models.dart';
import 'package:voxsten_flutter/state/voxsten_controller.dart';

import 'consumer_fixture.dart';

class _QueueBackend extends MockVoxstenBackend {
  final List<String> cancelled = <String>[];

  @override
  Future<void> cancelTranscription(String id) async {
    cancelled.add(id);
    await super.cancelTranscription(id);
  }
}

void main() {
  testWidgets('desktop navigation restores every product workspace', (
    tester,
  ) async {
    final backend = MockVoxstenBackend();
    final controller = consumerController(backend, withTranscript: true);
    await pumpConsumerShell(tester, controller, backend);

    const destinations = <String, String>{
      'nav-record': 'recording-screen',
      'nav-import': 'import-screen',
      'nav-queue': 'queue-screen',
      'nav-models': 'model-browser-screen',
      'nav-speakers': 'speakers-screen',
      'nav-diagnostics': 'diagnostics-screen',
    };
    for (final entry in destinations.entries) {
      final destination = find.byKey(ValueKey<String>(entry.key));
      await tester.ensureVisible(destination);
      await tester.tap(destination);
      await tester.pump();
      expect(
        find.byKey(ValueKey<String>(entry.value)),
        findsOneWidget,
        reason: '${entry.key} must open ${entry.value}',
      );
      expect(tester.takeException(), isNull);
    }

    await tester.tap(find.byKey(const ValueKey<String>('nav-library')));
    await tester.pump();
    expect(find.byKey(const ValueKey<String>('transcript-title')), findsOne);
  });

  testWidgets('mobile uses primary tabs plus a complete More destination sheet', (
    tester,
  ) async {
    final backend = MockVoxstenBackend();
    final controller = consumerController(backend);
    await pumpConsumerShell(
      tester,
      controller,
      backend,
      size: const Size(412, 892),
    );

    expect(find.byKey(const ValueKey<String>('nav-create')), findsOneWidget);
    expect(find.byKey(const ValueKey<String>('nav-queue')), findsOneWidget);
    expect(find.byKey(const ValueKey<String>('nav-library')), findsOneWidget);
    await tester.tap(find.byKey(const ValueKey<String>('nav-more')));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey<String>('mobile-nav-record')), findsOne);
    expect(find.byKey(const ValueKey<String>('mobile-nav-import')), findsOne);
    expect(find.byKey(const ValueKey<String>('mobile-nav-models')), findsOne);
    expect(
      find.byKey(const ValueKey<String>('mobile-nav-diagnostics')),
      findsOne,
    );

    await tester.tap(find.byKey(const ValueKey<String>('mobile-nav-models')));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey<String>('model-browser-screen')), findsOne);
    expect(tester.takeException(), isNull);
  });

  testWidgets('queue presents live progress and cancels the real backend job', (
    tester,
  ) async {
    final backend = _QueueBackend();
    final controller = consumerController(
      backend,
      status: TranscriptionStatus.transcribing,
    );
    await pumpConsumerShell(tester, controller, backend);

    await tester.tap(find.byKey(const ValueKey<String>('nav-queue')));
    await tester.pump();
    expect(find.byKey(const ValueKey<String>('queue-screen')), findsOneWidget);
    expect(
      find.byKey(
        const ValueKey<String>('queue-progress-$fixtureTranscriptId'),
      ),
      findsOneWidget,
    );
    await tester.tap(
      find.byKey(const ValueKey<String>('queue-cancel-$fixtureTranscriptId')),
    );
    await tester.pump();
    await tester.pump();
    expect(backend.cancelled, <String>[fixtureTranscriptId]);
  });

  testWidgets('model browser explains catalog facts and reports download state', (
    tester,
  ) async {
    final backend = MockVoxstenBackend();
    final controller = consumerController(backend);
    controller.asrCatalog = await backend.listAsrModels();
    await pumpConsumerShell(tester, controller, backend);

    await tester.tap(find.byKey(const ValueKey<String>('nav-models')));
    await tester.pump();
    final variant = controller.asrCatalog!.variants.first;
    expect(find.text(variant.displayName), findsOneWidget);
    expect(find.text(variant.recommendedUse), findsOneWidget);
    expect(find.textContaining('${variant.vramHintMb}'), findsWidgets);
    expect(find.textContaining(variant.backend), findsWidgets);
    expect(find.byKey(const ValueKey<String>('model-language-support')), findsOne);
    expect(find.byKey(const ValueKey<String>('model-platform-support')), findsOne);
    expect(
      find.byKey(const ValueKey<String>('model-diarization-support')),
      findsOne,
    );

    controller.modelStatus = const ModelStatus(
      installed: false,
      downloading: true,
      downloadedBytes: 50,
      totalBytes: 100,
      error: null,
    );
    controller.setHomeSource('microphone');
    await tester.pump();
    expect(find.byKey(const ValueKey<String>('model-download-progress')), findsOne);
    expect(find.byKey(const ValueKey<String>('models-cancel-download')), findsOne);
  });

  testWidgets('speakers are managed as real transcript identities', (
    tester,
  ) async {
    final backend = MockVoxstenBackend();
    final controller = consumerController(backend, withTranscript: true);
    await pumpConsumerShell(tester, controller, backend);

    await tester.tap(find.byKey(const ValueKey<String>('nav-speakers')));
    await tester.pump();
    expect(find.byKey(const ValueKey<String>('speakers-screen')), findsOne);
    expect(find.text('Maya'), findsWidgets);
    expect(find.text('Ilya'), findsWidgets);
    await tester.tap(
      find.byKey(const ValueKey<String>('speaker-rename-microphone:Maya')),
    );
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey<String>('speaker-rename-field')), findsOne);
    await tester.enterText(
      find.byKey(const ValueKey<String>('speaker-rename-field')),
      'Maya Chen',
    );
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await tester.pumpAndSettle();
    expect(
      controller.segments
          .where((segment) => segment.sourceTrack == SourceTrack.microphone)
          .every((segment) => segment.speakerId == 'Maya Chen'),
      isTrue,
    );
  });

  testWidgets('settings expose detailed categories with working native state', (
    tester,
  ) async {
    final backend = MockVoxstenBackend();
    final controller = consumerController(backend);
    await pumpConsumerShell(tester, controller, backend);

    controller.openSettings();
    await tester.pumpAndSettle();
    const categories = <String>[
      'general',
      'audio',
      'speech',
      'models',
      'diarization',
      'summary',
      'hardware',
      'integrations',
      'storage',
      'hotkeys',
      'diagnostics',
    ];
    for (final category in categories) {
      expect(
        find.byKey(ValueKey<String>('settings-category-$category')),
        findsOneWidget,
      );
    }

    await tester.tap(find.byKey(const ValueKey<String>('settings-category-audio')));
    await tester.pump();
    expect(find.byKey(const ValueKey<String>('settings-audio-panel')), findsOne);
    expect(
      find.byKey(const ValueKey<String>('settings-recording-format')),
      findsOne,
    );
    expect(find.byKey(const ValueKey<String>('settings-recording-gain')), findsOne);

    await tester.tap(
      find.byKey(const ValueKey<String>('settings-category-diarization')),
    );
    await tester.pump();
    expect(find.byKey(const ValueKey<String>('settings-default-diarize')), findsOne);

    await tester.tap(
      find.byKey(const ValueKey<String>('settings-category-storage')),
    );
    await tester.pump();
    expect(find.byKey(const ValueKey<String>('settings-keep-audio')), findsOne);

    await tester.tap(
      find.byKey(const ValueKey<String>('settings-category-hotkeys')),
    );
    await tester.pump();
    final shortcut = find.byKey(const ValueKey<String>('settings-record-shortcut'));
    expect(shortcut, findsOne);
    await tester.tap(shortcut);
    await tester.pump();
    await tester.pump();
    expect((await backend.recordShortcutStatus()).enabled, isTrue);
    expect(tester.takeException(), isNull);
  });
}
