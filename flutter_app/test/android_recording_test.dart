import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:voxsten_flutter/bridge/mock_voxsten_backend.dart';
import 'package:voxsten_flutter/bridge/voxsten_android_host.dart';
import 'package:voxsten_flutter/bridge/voxsten_models.dart';
import 'package:voxsten_flutter/main.dart';
import 'package:voxsten_flutter/screens/shell_screen.dart';
import 'package:voxsten_flutter/state/voxsten_controller.dart';
import 'package:voxsten_flutter/widgets/vox_icons.dart';
import 'package:voxsten_flutter/widgets/vox_primitives.dart';

import 'consumer_fixture.dart';

const String _takePath =
    '/data/user/0/software.nzds.voxsten/files/recorded-audio/take-1.wav';

AndroidRecordingFormat _format([int maxDurationMillis = 600000]) =>
    AndroidRecordingFormat(
      sampleRate: 16000,
      channels: 1,
      bitsPerSample: 16,
      maxDurationMillis: maxDurationMillis,
    );

AndroidRecordedTake _take({
  String finalizedBy = 'user',
  bool truncated = false,
  int durationMillis = 1000,
}) => AndroidRecordedTake(
  path: _takePath,
  bytes: 32044,
  durationMillis: durationMillis,
  sampleRate: 16000,
  channels: 1,
  bitsPerSample: 16,
  truncated: truncated,
  finalizedBy: finalizedBy,
);

class _FakeRecorder implements VoxstenMicrophoneRecorder {
  Object? startFailure;
  int maxDurationMillis = 600000;
  Completer<AndroidRecordingFormat>? startCompleter;
  Completer<AndroidRecordedTake>? stopCompleter;
  final List<Object> stopOutcomes = <Object>[];
  int startCalls = 0;
  int stopCalls = 0;
  int cancelCalls = 0;

  @override
  Future<AndroidRecordingFormat> startRecording() async {
    startCalls++;
    final failure = startFailure;
    if (failure != null) throw failure;
    final pending = startCompleter;
    if (pending != null) return pending.future;
    return _format(maxDurationMillis);
  }

  @override
  Future<AndroidRecordedTake> stopRecording() async {
    stopCalls++;
    final pending = stopCompleter;
    if (pending != null) return pending.future;
    if (stopOutcomes.isEmpty) throw StateError('Unexpected stop');
    final outcome = stopOutcomes.removeAt(0);
    if (outcome is VoxstenException) throw outcome;
    return outcome as AndroidRecordedTake;
  }

  @override
  Future<bool> cancelRecording() async {
    cancelCalls++;
    return true;
  }
}

class _QueueBackend extends MockVoxstenBackend {
  final List<List<String>> enqueued = <List<String>>[];
  final List<Completer<List<Transcription>>> enqueueCompleters =
      <Completer<List<Transcription>>>[];
  int enqueueAttempts = 0;
  int enqueueFailures = 0;
  int startLiveCalls = 0;

  @override
  Future<List<Transcription>> enqueueFiles(List<String> paths) async {
    enqueueAttempts++;
    if (enqueueCompleters.isNotEmpty) {
      return enqueueCompleters.removeAt(0).future;
    }
    if (enqueueFailures > 0) {
      enqueueFailures--;
      throw StateError('queue write failed');
    }
    enqueued.add(List<String>.of(paths));
    return super.enqueueFiles(paths);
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

class _RefreshFailingController extends VoxstenController {
  _RefreshFailingController({
    required _QueueBackend backend,
    required _FakeRecorder recorder,
  }) : super(
         backend: backend,
         autoInit: false,
         liveCaptureSupported: false,
         androidRecorder: recorder,
       );

  bool failNextRefresh = true;

  @override
  Future<void> refreshHistory() async {
    if (failNextRefresh) {
      failNextRefresh = false;
      throw StateError('library refresh failed');
    }
    await super.refreshHistory();
  }
}

VoxstenController _controller(
  _QueueBackend backend,
  _FakeRecorder recorder, {
  String locale = 'en',
}) {
  return VoxstenController(
    backend: backend,
    autoInit: false,
    liveCaptureSupported: false,
    androidRecorder: recorder,
  )..uiPrefs = UiPreferences(theme: 'dark', locale: locale);
}

void _tearDownController(VoxstenController controller, _QueueBackend backend) {
  addTearDown(() async {
    controller.dispose();
    await backend.dispose();
  });
}

void _mockRecordChannel(Future<Object?> Function(MethodCall call) handler) {
  final messenger =
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
  const channel = MethodChannel(kVoxstenRecordChannel);
  messenger.setMockMethodCallHandler(channel, handler);
  addTearDown(() => messenger.setMockMethodCallHandler(channel, null));
}

Future<void> _tap(WidgetTester tester, String key) async {
  final finder = find.byKey(ValueKey<String>(key));
  await tester.ensureVisible(finder);
  await tester.pump();
  await tester.tap(finder);
  await tester.pump();
  await tester.pump();
}

Future<void> _backgroundAndResume(WidgetTester tester) async {
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.hidden);
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.paused);
  await tester.pump();
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.hidden);
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
  await tester.pump();
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  group('voxsten/record bridge', () {
    test('parses start and stop maps and invokes explicit cancel', () async {
      final calls = <String>[];
      _mockRecordChannel((call) async {
        calls.add(call.method);
        return switch (call.method) {
          'start' => <String, Object?>{
            'sampleRate': 16000,
            'channels': 1,
            'bitsPerSample': 16,
            'maxDurationMillis': 600000,
          },
          'stop' => <String, Object?>{
            'path': _takePath,
            'bytes': 32044,
            'durationMillis': 1000,
            'sampleRate': 16000,
            'channels': 1,
            'bitsPerSample': 16,
            'truncated': false,
            'finalizedBy': 'user',
          },
          'cancel' => true,
          _ => throw MissingPluginException(),
        };
      });
      final recorder = VoxstenAndroidHost();

      final format = await recorder.startRecording();
      final take = await recorder.stopRecording();
      final cancelled = await recorder.cancelRecording();

      expect(format.sampleRate, 16000);
      expect(format.maxDurationMillis, 600000);
      expect(take.path, _takePath);
      expect(take.bytes, 32044);
      expect(take.finalizedBy, 'user');
      expect(cancelled, isTrue);
      expect(calls, <String>['start', 'stop', 'cancel']);
    });

    test('rejects an incomplete stop reply', () async {
      _mockRecordChannel(
        (call) async => <String, Object?>{
          'bytes': 32044,
          'durationMillis': 1000,
          'sampleRate': 16000,
          'channels': 1,
          'bitsPerSample': 16,
          'truncated': false,
          'finalizedBy': 'user',
        },
      );

      await expectLater(
        VoxstenAndroidHost().stopRecording(),
        throwsA(
          isA<VoxstenException>().having(
            (error) => error.code,
            'code',
            'record_reply_invalid',
          ),
        ),
      );
    });

    test('accepts a short take with non-empty PCM payload bytes', () async {
      _mockRecordChannel(
        (call) async => <String, Object?>{
          'path': _takePath,
          'bytes': 32,
          'durationMillis': 1,
          'sampleRate': 16000,
          'channels': 1,
          'bitsPerSample': 16,
          'truncated': false,
          'finalizedBy': 'user',
        },
      );

      final take = await VoxstenAndroidHost().stopRecording();

      expect(take.bytes, 32);
      expect(take.durationMillis, 1);
    });
  });

  group('Android microphone controller', () {
    test('explicit stop enqueues the returned WAV exactly once', () async {
      final backend = _QueueBackend();
      final recorder = _FakeRecorder()..stopOutcomes.add(_take());
      final controller = _controller(backend, recorder);
      _tearDownController(controller, backend);

      await controller.startAndroidRecording();
      expect(controller.androidCaptureActive, isTrue);
      expect(backend.enqueued, isEmpty);
      expect(backend.startLiveCalls, 0);

      await controller.stopAndroidRecording();
      await controller.stopAndroidRecording();

      expect(recorder.startCalls, 1);
      expect(recorder.stopCalls, 1);
      expect(backend.enqueued, <List<String>>[
        <String>[_takePath],
      ]);
      expect(backend.queue.single.sourcePath, _takePath);
      expect(controller.androidCaptureActive, isFalse);
      expect(backend.startLiveCalls, 0);
    });

    test(
      'native duration cap freezes UI without stopping or queueing',
      () async {
        final backend = _QueueBackend();
        final recorder = _FakeRecorder()
          ..maxDurationMillis = 20
          ..stopOutcomes.add(
            _take(finalizedBy: 'limit', truncated: true, durationMillis: 20),
          );
        final controller = _controller(backend, recorder);
        _tearDownController(controller, backend);

        await controller.startAndroidRecording();
        await Future<void>.delayed(const Duration(milliseconds: 350));

        expect(controller.androidCaptureElapsedSeconds, 0.02);
        expect(
          controller.androidCaptureError,
          'Duration limit reached. Finish to queue the WAV, or cancel the take.',
        );
        expect(controller.androidCaptureActive, isTrue);
        expect(recorder.stopCalls, 0);
        expect(backend.enqueueAttempts, 0);

        await Future<void>.delayed(const Duration(milliseconds: 80));
        expect(controller.androidCaptureElapsedSeconds, 0.02);
        expect(recorder.stopCalls, 0);
        expect(backend.enqueueAttempts, 0);
      },
    );

    test(
      'truncation feedback survives queue selection and navigation',
      () async {
        final backend = _QueueBackend();
        final recorder = _FakeRecorder()
          ..stopOutcomes.add(_take(finalizedBy: 'limit', truncated: true));
        final controller = _controller(backend, recorder);
        _tearDownController(controller, backend);

        await controller.startAndroidRecording();
        await controller.stopAndroidRecording();

        expect(controller.primaryView, PrimaryView.history);
        expect(controller.androidCaptureActive, isFalse);
        expect(
          controller.toastMessage,
          'Duration limit reached. The truncated WAV was added to the queue.',
        );
        expect(controller.toastTone, VoxBadgeTone.warn);
        expect(backend.enqueued, <List<String>>[
          <String>[_takePath],
        ]);
      },
    );

    test('duration estimate alone does not report native truncation', () async {
      final backend = _QueueBackend();
      final recorder = _FakeRecorder()
        ..maxDurationMillis = 20
        ..stopOutcomes.add(_take());
      final controller = _controller(backend, recorder);
      _tearDownController(controller, backend);

      await controller.startAndroidRecording();
      await Future<void>.delayed(const Duration(milliseconds: 350));

      expect(controller.androidCaptureDurationLimitReached, isTrue);

      await controller.stopAndroidRecording();

      expect(recorder.stopCalls, 1);
      expect(controller.toastMessage, isNull);
    });

    test(
      'pending stop freezes elapsed and ignores reentrant native stops',
      () async {
        final backend = _QueueBackend()..enqueueFailures = 1;
        final stopCompleter = Completer<AndroidRecordedTake>();
        final recorder = _FakeRecorder()..stopCompleter = stopCompleter;
        final controller = _controller(backend, recorder);
        _tearDownController(controller, backend);

        await controller.startAndroidRecording();
        await Future<void>.delayed(const Duration(milliseconds: 300));

        final stopping = controller.stopAndroidRecording();
        final elapsedWhileStopping = controller.androidCaptureElapsedSeconds;
        await controller.stopAndroidRecording();
        await Future<void>.delayed(const Duration(milliseconds: 300));

        expect(recorder.stopCalls, 1);
        expect(backend.enqueueAttempts, 0);
        expect(controller.androidCaptureElapsedSeconds, elapsedWhileStopping);

        stopCompleter.complete(_take());
        await stopping;

        expect(controller.androidCaptureQueueRetry, isTrue);
        expect(controller.androidCaptureElapsedSeconds, elapsedWhileStopping);
        expect(recorder.stopCalls, 1);
        expect(backend.enqueueAttempts, 1);
      },
    );

    test(
      'queue write failure retries the committed path without native stop',
      () async {
        final backend = _QueueBackend()..enqueueFailures = 1;
        final recorder = _FakeRecorder()..stopOutcomes.add(_take());
        final controller = _controller(backend, recorder);
        _tearDownController(controller, backend);

        await controller.startAndroidRecording();
        await controller.stopAndroidRecording();

        expect(controller.androidCaptureActive, isTrue);
        expect(controller.androidCaptureCommitRetry, isTrue);
        expect(controller.androidCaptureErrorCode, 'record_enqueue_failed');
        expect(recorder.stopCalls, 1);
        expect(backend.enqueueAttempts, 1);
        expect(backend.enqueued, isEmpty);

        await controller.stopAndroidRecording();

        expect(recorder.stopCalls, 1);
        expect(backend.enqueueAttempts, 2);
        expect(backend.enqueued, <List<String>>[
          <String>[_takePath],
        ]);
        expect(controller.androidCaptureActive, isFalse);
      },
    );

    test(
      'refresh failure after insertion cannot duplicate a committed take',
      () async {
        final backend = _QueueBackend();
        final recorder = _FakeRecorder()..stopOutcomes.add(_take());
        final controller = _RefreshFailingController(
          backend: backend,
          recorder: recorder,
        )..uiPrefs = const UiPreferences(theme: 'dark', locale: 'en');
        _tearDownController(controller, backend);

        await controller.startAndroidRecording();
        await controller.stopAndroidRecording();
        await controller.stopAndroidRecording();

        expect(recorder.stopCalls, 1);
        expect(backend.enqueueAttempts, 1);
        expect(backend.queue.single.sourcePath, _takePath);
        expect(controller.androidCaptureActive, isFalse);
        expect(
          controller.errorBanner,
          'The WAV was added to the queue, but the library could not be refreshed.',
        );
      },
    );

    test('permission denial is localized and start can be retried', () async {
      final backend = _QueueBackend();
      final recorder = _FakeRecorder()
        ..startFailure = const VoxstenException(
          code: 'microphone_permission_denied',
          message: 'denied',
        );
      final controller = _controller(backend, recorder);
      _tearDownController(controller, backend);

      await controller.startAndroidRecording();

      expect(controller.androidCapturePermissionDenied, isTrue);
      expect(
        controller.androidCaptureError,
        'Microphone access was denied. Allow microphone access and try again.',
      );
      expect(controller.androidCaptureActive, isFalse);
      expect(backend.enqueued, isEmpty);

      recorder.startFailure = null;
      recorder.stopOutcomes.add(_take());
      await controller.startAndroidRecording();
      expect(controller.androidCaptureActive, isTrue);
      expect(controller.androidCapturePermissionDenied, isFalse);
      expect(recorder.startCalls, 2);
    });

    test(
      'an invalid start reply cancels a possibly open native take',
      () async {
        final backend = _QueueBackend();
        final recorder = _FakeRecorder()
          ..startFailure = const VoxstenException(
            code: 'record_reply_invalid',
            message: 'unsupported format',
          );
        final controller = _controller(backend, recorder);
        _tearDownController(controller, backend);

        await controller.startAndroidRecording();

        expect(recorder.cancelCalls, 1);
        expect(controller.androidCaptureActive, isFalse);
        expect(controller.androidCaptureErrorCode, 'record_reply_invalid');
        expect(backend.enqueued, isEmpty);
      },
    );

    test('cancel discards the take without stopping or enqueueing', () async {
      final backend = _QueueBackend();
      final recorder = _FakeRecorder();
      final controller = _controller(backend, recorder);
      _tearDownController(controller, backend);

      await controller.startAndroidRecording();
      await controller.cancelAndroidRecording();

      expect(recorder.cancelCalls, 1);
      expect(recorder.stopCalls, 0);
      expect(backend.enqueued, isEmpty);
      expect(controller.androidCaptureActive, isFalse);
    });

    test('an invalid stop reply never reaches the import queue', () async {
      final backend = _QueueBackend();
      final recorder = _FakeRecorder()
        ..stopOutcomes.add(
          const VoxstenException(
            code: 'record_reply_invalid',
            message: 'path missing',
          ),
        );
      final controller = _controller(backend, recorder);
      _tearDownController(controller, backend);

      await controller.startAndroidRecording();
      await controller.stopAndroidRecording();

      expect(recorder.stopCalls, 1);
      expect(backend.enqueued, isEmpty);
      expect(controller.androidCaptureErrorCode, 'record_reply_invalid');
      expect(controller.androidCaptureActive, isFalse);
    });

    test('commit failure retains the take for retry or cancellation', () async {
      final backend = _QueueBackend();
      final recorder = _FakeRecorder()
        ..stopOutcomes.addAll(<Object>[
          const VoxstenException(
            code: 'record_commit_failed',
            message: 'disk full',
          ),
          _take(),
        ]);
      final controller = _controller(backend, recorder, locale: 'ru');
      _tearDownController(controller, backend);

      await controller.startAndroidRecording();
      await controller.stopAndroidRecording();

      expect(controller.androidCaptureCommitRetry, isTrue);
      expect(controller.androidCaptureActive, isTrue);
      expect(controller.androidCaptureError, contains('Повторите сохранение'));
      expect(backend.enqueued, isEmpty);

      await controller.stopAndroidRecording();

      expect(recorder.stopCalls, 2);
      expect(backend.enqueued, <List<String>>[
        <String>[_takePath],
      ]);
      expect(controller.androidCaptureCommitRetry, isFalse);
    });

    test('resume never stops or enqueues a lifecycle-finalized take', () async {
      final backend = _QueueBackend();
      final recorder = _FakeRecorder()
        ..stopOutcomes.add(_take(finalizedBy: 'lifecycle'));
      final controller = _controller(backend, recorder);
      _tearDownController(controller, backend);

      await controller.startAndroidRecording();
      controller.noteAndroidRecordingBackgrounded();
      controller.noteAndroidRecordingResumed();

      expect(controller.androidCaptureBackgrounded, isTrue);
      expect(recorder.stopCalls, 0);
      expect(backend.enqueued, isEmpty);

      await controller.stopAndroidRecording();
      expect(recorder.stopCalls, 1);
      expect(backend.enqueued, <List<String>>[
        <String>[_takePath],
      ]);
    });
  });

  group('Android microphone capture UI', () {
    testWidgets('Android bootstrap injects the native microphone recorder', (
      tester,
    ) async {
      final messenger =
          TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
      const hostChannel = MethodChannel(kVoxstenHostChannel);
      final hostCalls = <String>[];
      messenger.setMockMethodCallHandler(hostChannel, (call) async {
        hostCalls.add(call.method);
        if (call.method == 'prepareEssentialAssets') {
          return <String, Object?>{
            'status': 'absent',
            'fileCount': 0,
            'bytes': 0,
            'seedDir': null,
          };
        }
        expect(call.method, 'getPaths');
        return <String, String>{
          'filesDir': '/data/user/0/software.nzds.voxsten/files',
          'cacheDir': '/data/user/0/software.nzds.voxsten/cache',
        };
      });
      addTearDown(() => messenger.setMockMethodCallHandler(hostChannel, null));
      final backend = _QueueBackend();

      await tester.pumpWidget(
        VoxstenAndroidBootstrap(
          host: VoxstenAndroidHost(),
          openAndroidBackend: ({required soname, required privateBasePath}) =>
              backend,
        ),
      );
      await tester.pump();
      await tester.pump();

      final shell = tester.widget<ShellScreen>(find.byType(ShellScreen));
      expect(hostCalls, ['getPaths', 'prepareEssentialAssets']);
      expect(shell.controller.androidRecordingSupported, isTrue);
      expect(shell.controller.liveCaptureSupported, isFalse);

      await tester.pumpWidget(const SizedBox.shrink());
    });

    testWidgets('success, lifecycle resume and explicit finish use real queue', (
      tester,
    ) async {
      final backend = _QueueBackend();
      final recorder = _FakeRecorder()
        ..stopOutcomes.add(_take(finalizedBy: 'lifecycle'));
      final controller = _controller(backend, recorder);
      await pumpConsumerShell(
        tester,
        controller,
        backend,
        size: const Size(412, 892),
      );

      expect(
        find.byKey(const ValueKey<String>('capture-primary')),
        findsOneWidget,
      );
      expect(find.byKey(const ValueKey<String>('source-system')), findsNothing);
      expect(
        find.byKey(const ValueKey<String>('capture-options-toggle')),
        findsNothing,
      );

      await _tap(tester, 'capture-primary');
      expect(recorder.startCalls, 1);
      expect(backend.enqueued, isEmpty);
      expect(
        find.byKey(const ValueKey<String>('capture-live')),
        findsOneWidget,
      );

      await _backgroundAndResume(tester);

      expect(recorder.stopCalls, 0);
      expect(backend.enqueued, isEmpty);
      expect(
        find.text(
          'Recording stopped when VØXSTEN left the screen. Finish to save the WAV, or cancel the take.',
        ),
        findsOneWidget,
      );
      final stoppedBadge = tester.widget<VoxBadge>(
        find.descendant(
          of: find.byKey(const ValueKey<String>('capture-live')),
          matching: find.byType(VoxBadge),
        ),
      );
      expect(stoppedBadge.tone, VoxBadgeTone.warn);
      expect(stoppedBadge.icon, VoxIconData.warning);

      await _tap(tester, 'capture-finish');
      expect(recorder.stopCalls, 1);
      expect(backend.enqueued, <List<String>>[
        <String>[_takePath],
      ]);
    });

    testWidgets('tab switch preserves lifecycle stop across Create disposal', (
      tester,
    ) async {
      final backend = _QueueBackend();
      final recorder = _FakeRecorder()
        ..stopOutcomes.add(_take(finalizedBy: 'lifecycle'));
      final controller = _controller(backend, recorder);
      await pumpConsumerShell(
        tester,
        controller,
        backend,
        size: const Size(412, 892),
      );

      await _tap(tester, 'capture-primary');
      await _tap(tester, 'nav-library');
      expect(find.byKey(const ValueKey<String>('capture-live')), findsNothing);

      await _backgroundAndResume(tester);
      await _tap(tester, 'nav-create');

      expect(controller.androidCaptureBackgrounded, isTrue);
      expect(find.text('Listening now'), findsNothing);
      expect(
        find.text(
          'Recording stopped when VØXSTEN left the screen. Finish to save the WAV, or cancel the take.',
        ),
        findsOneWidget,
      );
      expect(recorder.startCalls, 1);
      expect(recorder.stopCalls, 0);
      expect(backend.enqueueAttempts, 0);

      await _tap(tester, 'capture-finish');
      expect(recorder.stopCalls, 1);
      expect(backend.enqueueAttempts, 1);
    });

    testWidgets('delayed start stays stopped after background and resume', (
      tester,
    ) async {
      final backend = _QueueBackend();
      final startCompleter = Completer<AndroidRecordingFormat>();
      final recorder = _FakeRecorder()
        ..startCompleter = startCompleter
        ..stopOutcomes.add(_take(finalizedBy: 'lifecycle'));
      final controller = _controller(backend, recorder);
      await pumpConsumerShell(
        tester,
        controller,
        backend,
        size: const Size(412, 892),
      );

      await _tap(tester, 'capture-primary');
      expect(controller.androidCaptureStarting, isTrue);
      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
      await tester.pump();
      expect(controller.androidCaptureBackgrounded, isFalse);

      await _backgroundAndResume(tester);
      startCompleter.complete(_format());
      await tester.pump();
      await tester.pump();

      expect(controller.androidCaptureStarting, isFalse);
      expect(controller.androidCaptureActive, isTrue);
      expect(controller.androidCaptureBackgrounded, isTrue);
      expect(find.text('Listening now'), findsNothing);
      expect(find.text('RECORDING STOPPED'), findsOneWidget);
      expect(recorder.startCalls, 1);
      expect(recorder.stopCalls, 0);
      expect(backend.enqueueAttempts, 0);

      await _tap(tester, 'capture-finish');
      expect(recorder.stopCalls, 1);
      expect(backend.enqueueAttempts, 1);
    });

    testWidgets(
      'saved take never looks live while enqueue or retry is pending',
      (tester) async {
        final backend = _QueueBackend();
        final firstEnqueue = Completer<List<Transcription>>();
        final retryEnqueue = Completer<List<Transcription>>();
        backend.enqueueCompleters.addAll(<Completer<List<Transcription>>>[
          firstEnqueue,
          retryEnqueue,
        ]);
        final nativeStop = Completer<AndroidRecordedTake>();
        final recorder = _FakeRecorder()..stopCompleter = nativeStop;
        final controller = _controller(backend, recorder);
        await pumpConsumerShell(
          tester,
          controller,
          backend,
          size: const Size(412, 892),
        );

        await _tap(tester, 'capture-primary');
        await _tap(tester, 'capture-finish');

        expect(controller.androidCaptureStopping, isTrue);
        expect(backend.enqueueAttempts, 0);
        expect(find.text('Listening now'), findsNothing);
        expect(find.text('FINISHING RECORDING'), findsOneWidget);
        nativeStop.complete(_take());
        await tester.pump();
        await tester.pump();
        expect(controller.androidCaptureQueueRetry, isTrue);
        expect(find.text('Listening now'), findsNothing);
        expect(find.text('WAV SAVED · NOT QUEUED'), findsOneWidget);
        expect(recorder.stopCalls, 1);
        expect(backend.enqueueAttempts, 1);

        await _tap(tester, 'nav-library');
        await _backgroundAndResume(tester);
        await _tap(tester, 'nav-create');

        expect(find.text('Listening now'), findsNothing);
        expect(find.text('WAV SAVED · NOT QUEUED'), findsOneWidget);
        expect(recorder.stopCalls, 1);
        expect(backend.enqueueAttempts, 1);

        firstEnqueue.completeError(StateError('queue write failed'));
        await tester.pump();
        await tester.pump();
        expect(controller.androidCaptureStopping, isFalse);
        expect(controller.androidCaptureErrorCode, 'record_enqueue_failed');
        expect(controller.androidCaptureQueueRetry, isTrue);

        await _tap(tester, 'capture-retry-queue');
        expect(controller.androidCaptureStopping, isTrue);
        expect(controller.androidCaptureCommitRetry, isFalse);
        expect(controller.androidCaptureQueueRetry, isTrue);
        expect(find.text('Listening now'), findsNothing);
        expect(find.text('WAV SAVED · NOT QUEUED'), findsOneWidget);
        expect(recorder.stopCalls, 1);
        expect(backend.enqueueAttempts, 2);

        retryEnqueue.complete(<Transcription>[]);
        await tester.pump();
        await tester.pump();
        expect(controller.androidCaptureActive, isFalse);
        expect(controller.androidCaptureQueueRetry, isFalse);
        expect(recorder.startCalls, 1);
        expect(recorder.stopCalls, 1);
        expect(backend.enqueueAttempts, 2);
      },
    );

    testWidgets('duration cap replaces the live badge without native actions', (
      tester,
    ) async {
      final backend = _QueueBackend();
      final recorder = _FakeRecorder()
        ..maxDurationMillis = 20
        ..stopOutcomes.add(_take(finalizedBy: 'limit', truncated: true));
      final controller = _controller(backend, recorder);
      await pumpConsumerShell(
        tester,
        controller,
        backend,
        size: const Size(412, 892),
      );

      await _tap(tester, 'capture-primary');
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 350)),
      );
      await tester.pump(const Duration(milliseconds: 250));

      expect(controller.androidCaptureDurationLimitReached, isTrue);
      expect(find.text('Listening now'), findsNothing);
      expect(find.text('DURATION LIMIT REACHED'), findsOneWidget);
      final badge = tester.widget<VoxBadge>(
        find.descendant(
          of: find.byKey(const ValueKey<String>('capture-live')),
          matching: find.byType(VoxBadge),
        ),
      );
      expect(badge.tone, VoxBadgeTone.warn);
      expect(badge.icon, VoxIconData.warning);
      expect(recorder.stopCalls, 0);
      expect(backend.enqueueAttempts, 0);

      await _tap(tester, 'capture-finish');
      expect(recorder.stopCalls, 1);
      expect(backend.enqueued, <List<String>>[
        <String>[_takePath],
      ]);
      await tester.pump(const Duration(seconds: 4));
    });

    testWidgets(
      'queue failure retries the saved WAV without cancel or native stop',
      (tester) async {
        final backend = _QueueBackend()..enqueueFailures = 1;
        final recorder = _FakeRecorder()..stopOutcomes.add(_take());
        final controller = _controller(backend, recorder);
        await pumpConsumerShell(
          tester,
          controller,
          backend,
          size: const Size(412, 892),
        );

        await _tap(tester, 'capture-primary');
        await _tap(tester, 'capture-finish');

        expect(controller.androidCaptureQueueRetry, isTrue);
        expect(
          find.byKey(const ValueKey<String>('capture-retry-queue')),
          findsOneWidget,
        );
        expect(find.text('Retry adding WAV'), findsOneWidget);
        expect(
          find.byKey(const ValueKey<String>('capture-retry-stop')),
          findsNothing,
        );
        expect(
          find.byKey(const ValueKey<String>('capture-cancel')),
          findsNothing,
        );
        expect(recorder.stopCalls, 1);
        expect(backend.enqueueAttempts, 1);

        await tester.pump(const Duration(seconds: 1));
        expect(backend.enqueueAttempts, 1);

        await _tap(tester, 'capture-retry-queue');

        expect(recorder.startCalls, 1);
        expect(recorder.stopCalls, 1);
        expect(backend.enqueueAttempts, 2);
        expect(backend.enqueued, <List<String>>[
          <String>[_takePath],
        ]);
      },
    );

    testWidgets('denial exposes a localized permission retry action', (
      tester,
    ) async {
      final backend = _QueueBackend();
      final recorder = _FakeRecorder()
        ..startFailure = const VoxstenException(
          code: 'microphone_permission_denied',
          message: 'denied',
        );
      final controller = _controller(backend, recorder);
      await pumpConsumerShell(
        tester,
        controller,
        backend,
        size: const Size(412, 892),
      );

      await _tap(tester, 'capture-primary');

      expect(find.text('Allow microphone'), findsOneWidget);
      expect(
        find.text(
          'Microphone access was denied. Allow microphone access and try again.',
        ),
        findsOneWidget,
      );
      expect(backend.enqueued, isEmpty);

      recorder.startFailure = null;
      await _tap(tester, 'capture-primary');
      expect(recorder.startCalls, 2);
      expect(controller.androidCaptureActive, isTrue);

      await _tap(tester, 'capture-cancel');
      expect(recorder.cancelCalls, 1);
      expect(recorder.stopCalls, 0);
      expect(backend.enqueued, isEmpty);
    });

    testWidgets('commit failure exposes retry and cancel actions', (
      tester,
    ) async {
      final backend = _QueueBackend();
      final recorder = _FakeRecorder()
        ..stopOutcomes.addAll(<Object>[
          const VoxstenException(
            code: 'record_commit_failed',
            message: 'disk full',
          ),
          _take(),
        ]);
      final controller = _controller(backend, recorder);
      await pumpConsumerShell(
        tester,
        controller,
        backend,
        size: const Size(412, 892),
      );

      await _tap(tester, 'capture-primary');
      await _tap(tester, 'capture-finish');

      expect(
        find.byKey(const ValueKey<String>('capture-retry-stop')),
        findsOneWidget,
      );
      expect(
        find.byKey(const ValueKey<String>('capture-cancel')),
        findsOneWidget,
      );
      expect(
        find.text(
          'Could not save the WAV. Retry saving or cancel the take; nothing was added to the queue.',
        ),
        findsOneWidget,
      );
      expect(backend.enqueued, isEmpty);

      await _tap(tester, 'capture-retry-stop');
      expect(recorder.stopCalls, 2);
      expect(backend.enqueued, <List<String>>[
        <String>[_takePath],
      ]);
    });
  });
}
