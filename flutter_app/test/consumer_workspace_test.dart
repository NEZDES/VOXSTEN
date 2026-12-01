import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:voxsten_flutter/bridge/mock_voxsten_backend.dart';
import 'package:voxsten_flutter/bridge/voxsten_models.dart';
import 'package:voxsten_flutter/state/voxsten_controller.dart';
import 'package:voxsten_flutter/widgets/vx_kit.dart';

import 'consumer_fixture.dart';

class _CancelRecordingBackend extends MockVoxstenBackend {
  final List<String> cancelled = <String>[];

  @override
  Future<void> cancelTranscription(String id) async {
    cancelled.add(id);
    await super.cancelTranscription(id);
  }
}

class _UnsupportedApplicationCaptureBackend extends MockVoxstenBackend {
  _UnsupportedApplicationCaptureBackend({super.initialPreferences});

  int captureAppListCalls = 0;
  int preferenceSaveCalls = 0;

  @override
  Future<bool> supportsApplicationCapture() async => false;

  @override
  Future<List<CaptureApp>> listCaptureApps() {
    captureAppListCalls++;
    return super.listCaptureApps();
  }

  @override
  Future<UiPreferences> saveUiPreferences(UiPreferences prefs) {
    preferenceSaveCalls++;
    return super.saveUiPreferences(prefs);
  }
}

class _ImportOnlyBackend extends MockVoxstenBackend {
  int pickerCalls = 0;
  int startLiveCalls = 0;

  @override
  Future<List<String>> pickMediaFiles() {
    pickerCalls++;
    return super.pickMediaFiles();
  }

  @override
  Future<LiveStatus> startLive({
    required LiveSource source,
    CaptureIdentity? application,
    required String microphone,
    ArchiveFormat? archiveFormat,
    String? liveName,
    required double micGain,
  }) {
    startLiveCalls++;
    return super.startLive(
      source: source,
      application: application,
      microphone: microphone,
      archiveFormat: archiveFormat,
      liveName: liveName,
      micGain: micGain,
    );
  }
}

VoxstenController _importOnlyController(
  _ImportOnlyBackend backend, {
  Future<List<String>> Function()? drainSharedAudio,
}) {
  return VoxstenController(
    backend: backend,
    autoInit: false,
    liveCaptureSupported: false,
    drainSharedAudio: drainSharedAudio,
  )..uiPrefs = const UiPreferences(theme: 'dark', locale: 'en');
}

void main() {
  testWidgets('the transcript timeline can open a marker from More', (
    tester,
  ) async {
    final backend = MockVoxstenBackend();
    final controller = consumerController(backend, withTranscript: true);
    await pumpConsumerShell(tester, controller, backend);

    await tester.tap(
      find.byKey(const ValueKey<String>('transcript-mode-summary')),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey<String>('transcript-more')));
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey<String>('transcript-call-map')));
    await tester.pumpAndSettle();
    final marker = find.byKey(
      const ValueKey<String>('call-map-jump-segment-1'),
    );
    expect(marker, findsOneWidget);
    await tester.tap(marker);
    await tester.pumpAndSettle();
    expect(marker, findsNothing);
    expect(
      find.byKey(const ValueKey<String>('summary-prompt-open')),
      findsNothing,
    );
    expect(
      find
          .byKey(const ValueKey<String>('edit-segment-segment-1'))
          .hitTestable(),
      findsOneWidget,
    );
  });

  testWidgets('capture desk is local-first and hides hardware telemetry', (
    tester,
  ) async {
    final backend = MockVoxstenBackend();
    final controller = consumerController(backend);
    await pumpConsumerShell(tester, controller, backend);

    expect(find.text('Conversation,\nmade useful.'), findsOneWidget);
    expect(find.byKey(const ValueKey<String>('home-import')), findsOneWidget);
    expect(
      find.byKey(const ValueKey<String>('capture-primary')),
      findsOneWidget,
    );
    expect(find.textContaining('GPU'), findsNothing);
    expect(find.textContaining('VRAM'), findsNothing);
    expect(tester.takeException(), isNull);
  });

  testWidgets('unsupported application capture hides every entry point', (
    tester,
  ) async {
    final backend = _UnsupportedApplicationCaptureBackend();
    final controller = consumerController(backend)..appCaptureSupported = false;
    await pumpConsumerShell(tester, controller, backend);

    expect(
      find.byKey(const ValueKey<String>('source-microphone')),
      findsOneWidget,
    );
    expect(find.byKey(const ValueKey<String>('source-system')), findsOneWidget);
    expect(
      find.byKey(const ValueKey<String>('source-application')),
      findsNothing,
    );
    expect(
      find.byKey(const ValueKey<String>('capture-application-search')),
      findsNothing,
    );
    expect(
      find.byKey(const ValueKey<String>('capture-application-menu')),
      findsNothing,
    );

    controller.setHomeSource('application');
    controller.setLiveSource(LiveSource.application);
    await controller.refreshCaptureApps();
    await tester.pump();

    expect(controller.homeSource, 'microphone');
    expect(controller.liveSource, LiveSource.microphone);
    expect(backend.captureAppListCalls, 0);
    expect(
      find.byKey(const ValueKey<String>('source-application')),
      findsNothing,
    );
    expect(
      find.byKey(const ValueKey<String>('capture-application-menu')),
      findsNothing,
    );
    expect(tester.takeException(), isNull);
  });

  testWidgets('application capture needs a real process before starting', (
    tester,
  ) async {
    final backend = MockVoxstenBackend();
    final controller = consumerController(backend);
    await pumpConsumerShell(tester, controller, backend);

    await tester.tap(find.byKey(const ValueKey<String>('source-application')));
    await tester.pump();
    await tester.pump();

    VxButton primary() => tester.widget<VxButton>(
      find.byKey(const ValueKey<String>('capture-primary')),
    );
    expect(primary().onPressed, isNull);
    expect(
      find.text('Choose a playing application to continue.'),
      findsOneWidget,
    );

    controller.setSelectedCaptureAppPid(4242);
    await tester.pump();
    expect(primary().onPressed, isNotNull);

    // The redesigned shell scrolls: reveal the primary action before tapping.
    await tester.ensureVisible(
      find.byKey(const ValueKey<String>('capture-primary')),
    );
    await tester.pump();
    await tester.tap(find.byKey(const ValueKey<String>('capture-primary')));
    await tester.pump();
    await tester.pump();
    expect(controller.isRecording, isTrue);
    await controller.stopLiveCapture();
    await tester.pump();
  });

  test(
    'unsupported bootstrap uses microphone without rewriting preference',
    () async {
      final backend = _UnsupportedApplicationCaptureBackend(
        initialPreferences: const UiPreferences(
          defaultHomeSource: 'application',
        ),
      );
      final controller = VoxstenController(backend: backend, autoInit: false);
      addTearDown(() async {
        controller.dispose();
        await backend.dispose();
      });

      await controller.initialize();

      expect(controller.appCaptureSupported, isFalse);
      expect(controller.homeSource, 'microphone');
      expect(controller.liveSource, LiveSource.microphone);
      expect(controller.uiPrefs.defaultHomeSource, 'application');
      expect(backend.preferenceSaveCalls, 0);

      await controller.triggerHomePrimaryAction();

      expect(controller.liveStatus?.source, LiveSource.microphone);
      expect(backend.captureAppListCalls, 0);
      expect(backend.preferenceSaveCalls, 0);
      expect(
        (await backend.getUiPreferences()).defaultHomeSource,
        'application',
      );
      await controller.stopLiveCapture();
    },
  );

  testWidgets('compact import uses the real picker and enqueue flow', (
    tester,
  ) async {
    final backend = MockVoxstenBackend()
      ..nextPickedMediaFiles = <String>[r'C:\Audio\field-notes.wav'];
    final controller = consumerController(backend);
    await pumpConsumerShell(
      tester,
      controller,
      backend,
      size: const Size(412, 892),
    );

    expect(
      find.byKey(const ValueKey<String>('consumer-compact-nav')),
      findsOneWidget,
    );
    await tester.ensureVisible(
      find.byKey(const ValueKey<String>('home-import')),
    );
    await tester.pump();
    await tester.tap(find.byKey(const ValueKey<String>('home-import')));
    await tester.pump();
    await tester.pump();

    expect(backend.queue, hasLength(1));
    expect(backend.queue.single.sourceFilename, 'field-notes.wav');
    expect(tester.takeException(), isNull);
  });

  testWidgets('import-only capture hides live controls and enqueues audio', (
    tester,
  ) async {
    final backend = _ImportOnlyBackend()
      ..nextPickedMediaFiles = <String>[
        '/storage/emulated/0/Music/field-notes.wav',
      ];
    final controller = _importOnlyController(backend);
    await pumpConsumerShell(
      tester,
      controller,
      backend,
      size: const Size(412, 892),
    );

    expect(find.byKey(const ValueKey<String>('home-import')), findsOneWidget);
    expect(find.byKey(const ValueKey<String>('capture-primary')), findsNothing);
    expect(
      find.byKey(const ValueKey<String>('capture-model-download')),
      findsNothing,
    );
    expect(
      find.byKey(const ValueKey<String>('source-microphone')),
      findsNothing,
    );
    expect(find.byKey(const ValueKey<String>('source-system')), findsNothing);
    expect(
      find.byKey(const ValueKey<String>('source-application')),
      findsNothing,
    );
    expect(
      find.byKey(const ValueKey<String>('capture-session-name')),
      findsNothing,
    );
    expect(
      find.byKey(const ValueKey<String>('capture-options-toggle')),
      findsNothing,
    );
    expect(find.byKey(const ValueKey<String>('capture-live')), findsNothing);

    await tester.ensureVisible(
      find.byKey(const ValueKey<String>('home-import')),
    );
    await tester.pump();
    await tester.tap(find.byKey(const ValueKey<String>('home-import')));
    await tester.pump();
    await tester.pump();

    expect(backend.pickerCalls, 1);
    expect(backend.queue, hasLength(1));
    expect(
      backend.queue.single.sourcePath,
      '/storage/emulated/0/Music/field-notes.wav',
    );
    expect(
      find.byKey(const ValueKey<String>('home-import-shared')),
      findsNothing,
    );
    expect(tester.takeException(), isNull);
  });

  testWidgets('shared audio imports only through its explicit localized action', (
    tester,
  ) async {
    const sharedPath =
        '/data/user/0/software.nzds.voxsten/files/shared-imports/1/voice.m4a';
    final backend = _ImportOnlyBackend();
    var drainCalls = 0;
    final controller = _importOnlyController(
      backend,
      drainSharedAudio: () async {
        drainCalls++;
        return const <String>[sharedPath];
      },
    );
    await pumpConsumerShell(
      tester,
      controller,
      backend,
      size: const Size(412, 892),
    );

    final action = find.byKey(const ValueKey<String>('home-import-shared'));
    expect(action, findsOneWidget);
    expect(find.text('Import shared audio'), findsOneWidget);
    expect(drainCalls, 0);
    expect(backend.queue, isEmpty);

    await tester.ensureVisible(action);
    await tester.pump();
    await tester.tap(action);
    await tester.pump();
    await tester.pump();

    expect(drainCalls, 1);
    expect(backend.pickerCalls, 0);
    expect(backend.queue, hasLength(1));
    expect(backend.queue.single.sourcePath, sharedPath);
    expect(tester.takeException(), isNull);
  });

  test('empty shared-audio drain is a no-op with localized feedback', () async {
    final backend = _ImportOnlyBackend();
    var drainCalls = 0;
    final controller = _importOnlyController(
      backend,
      drainSharedAudio: () async {
        drainCalls++;
        return const <String>[];
      },
    );
    addTearDown(() async {
      controller.dispose();
      await backend.dispose();
    });

    await controller.importSharedAudio();

    expect(drainCalls, 1);
    expect(backend.queue, isEmpty);
    expect(controller.errorBanner, isNull);
    expect(controller.toastMessage, 'No shared audio to import.');
  });

  test('shared-audio drain errors surface without enqueueing', () async {
    final backend = _ImportOnlyBackend();
    final controller = _importOnlyController(
      backend,
      drainSharedAudio: () async {
        throw const VoxstenException(
          code: 'share_failed',
          message: 'shared import failed',
        );
      },
    );
    addTearDown(() async {
      controller.dispose();
      await backend.dispose();
    });

    await controller.importSharedAudio();

    expect(backend.queue, isEmpty);
    expect(controller.errorBanner, 'Could not import shared audio.');
    expect(controller.errorDiagnostics, 'shared import failed');
  });

  test('import-only controller rejects direct live capture starts', () async {
    final backend = _ImportOnlyBackend();
    final controller = _importOnlyController(backend)
      ..modelStatus = const ModelStatus(
        installed: true,
        downloading: false,
        downloadedBytes: 1,
        totalBytes: 1,
      )
      ..liveSource = LiveSource.microphone
      ..selectedMicrophone = 'Studio USB microphone';
    addTearDown(() async {
      controller.dispose();
      await backend.dispose();
    });

    await controller.startLiveCapture();

    expect(backend.startLiveCalls, 0);
    expect(controller.isRecording, isFalse);
  });

  testWidgets('editorial transcript edits a segment and copies real text', (
    tester,
  ) async {
    final backend = MockVoxstenBackend();
    final controller = consumerController(backend, withTranscript: true);
    await pumpConsumerShell(tester, controller, backend);

    expect(
      find.byKey(const ValueKey<String>('transcript-title')),
      findsOneWidget,
    );
    expect(
      tester
          .widget<Text>(find.byKey(const ValueKey<String>('transcript-title')))
          .data,
      fixtureTranscriptTitle,
    );
    expect(find.textContaining('People remember the shape'), findsOneWidget);

    await tester.tap(
      find.byKey(const ValueKey<String>('edit-segment-$fixtureSegmentId')),
    );
    await tester.pump();
    await tester.enterText(
      find.byKey(const ValueKey<String>('segment-editor-$fixtureSegmentId')),
      'A corrected sentence with the facts intact.',
    );
    await tester.tap(
      find.byKey(const ValueKey<String>('save-segment-$fixtureSegmentId')),
    );
    await tester.pump();
    await tester.pump();

    expect(
      backend.segmentsById[fixtureTranscriptId]!.first.text,
      'A corrected sentence with the facts intact.',
    );

    await tester.tap(find.byKey(const ValueKey<String>('transcript-copy')));
    await tester.pump();
    await tester.pump();
    expect(backend.clipboardHistory, isNotEmpty);
    expect(backend.clipboardHistory.single, contains('A corrected sentence'));

    // Let the 4s clipboard toast elapse so no timer outlives the tree.
    await tester.pump(const Duration(seconds: 4));
  });

  testWidgets('proofread creates a separate revision, not a source overwrite', (
    tester,
  ) async {
    final backend = MockVoxstenBackend();
    final controller = consumerController(backend, withTranscript: true);
    final disposeShell = await pumpConsumerShell(tester, controller, backend);
    final original = controller.segments.first.text;

    await tester.tap(
      find.byKey(const ValueKey<String>('transcript-mode-refine')),
    );
    await tester.pump();
    final run = find.byKey(const ValueKey<String>('proofread-run'));
    await tester.ensureVisible(run);
    await tester.tap(run);
    await tester.pump();
    await tester.pump();

    expect(controller.proofreadText, contains(fixtureTranscriptId));
    expect(controller.segments.first.text, original);
    expect(backend.proofreadsById[fixtureTranscriptId], isNotEmpty);
    await disposeShell();
  });

  testWidgets(
    'active processing exposes cancellation and errors expose retry',
    (tester) async {
      final backend = _CancelRecordingBackend();
      final controller = consumerController(
        backend,
        withTranscript: true,
        status: TranscriptionStatus.transcribing,
      );
      final disposeShell = await pumpConsumerShell(tester, controller, backend);

      expect(
        find.byKey(const ValueKey<String>('transcript-progress')),
        findsOneWidget,
      );
      await tester.tap(find.byKey(const ValueKey<String>('transcript-cancel')));
      await tester.pump();
      await tester.pump();
      expect(backend.cancelled, <String>[fixtureTranscriptId]);

      controller.items = <Transcription>[
        consumerTranscription(
          status: TranscriptionStatus.failed,
          error: 'Engine stopped',
        ),
      ];
      controller.selectedId = fixtureTranscriptId;
      controller.segments = const <TranscriptSegment>[];
      controller.setLiveSessionName('refresh the failed fixture');
      await tester.pump();
      expect(
        find.byKey(const ValueKey<String>('transcript-empty-retry')),
        findsOneWidget,
      );
      await tester.tap(
        find.byKey(const ValueKey<String>('transcript-empty-retry')),
      );
      await tester.pump();
      await tester.pump();
      expect(controller.items.first.status.isActive, isTrue);
      await disposeShell();
    },
  );

  testWidgets('Russian capture copy is localized at compact width', (
    tester,
  ) async {
    final backend = MockVoxstenBackend();
    final controller = consumerController(backend, locale: 'ru');
    await pumpConsumerShell(
      tester,
      controller,
      backend,
      size: const Size(412, 892),
    );

    expect(find.text('Разговор —\nв готовый текст.'), findsOneWidget);
    expect(find.text('Импортировать аудио'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });
}
