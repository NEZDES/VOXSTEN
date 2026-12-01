import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:voxsten_flutter/bridge/mock_voxsten_backend.dart';
import 'package:voxsten_flutter/bridge/voxsten_android_host.dart';
import 'package:voxsten_flutter/bridge/voxsten_ffi_client.dart';
import 'package:voxsten_flutter/bridge/voxsten_models.dart';
import 'package:voxsten_flutter/main.dart';
import 'package:voxsten_flutter/screens/shell_screen.dart';

const String _filesDir = '/data/user/0/software.nzds.voxsten/files';
const String _cacheDir = '/data/user/0/software.nzds.voxsten/cache';

class _FakeHost extends VoxstenAndroidHost {
  _FakeHost({
    required this.paths,
    this.failure,
    this.essentialAssetsFailure,
    this.essentialAssetsReady,
    this.sharedAudio = const <String>[],
    List<String>? calls,
  }) : calls = calls ?? <String>[];

  final VoxstenAndroidPaths paths;
  final VoxstenException? failure;
  final VoxstenException? essentialAssetsFailure;
  final Completer<String>? essentialAssetsReady;
  final List<String> sharedAudio;
  final List<String> calls;
  int pickAudioCalls = 0;
  int drainCalls = 0;

  @override
  Future<VoxstenAndroidPaths> getPaths() async {
    calls.add('paths');
    final error = failure;
    if (error != null) throw error;
    return paths;
  }

  @override
  Future<String> prepareEssentialAssets() async {
    calls.add('prepare');
    final error = essentialAssetsFailure;
    if (error != null) throw error;
    final ready = essentialAssetsReady;
    if (ready != null) return ready.future;
    return 'present';
  }

  @override
  Future<List<String>> pickAudio() async {
    pickAudioCalls++;
    return const <String>[];
  }

  @override
  Future<List<String>> drainSharedAudio() async {
    drainCalls++;
    return sharedAudio;
  }
}

class _RecordingBackend extends MockVoxstenBackend {
  final List<String> calls = <String>[];

  @override
  Future<List<Transcription>> enqueueFiles(List<String> paths) async {
    calls.add('enqueue');
    return super.enqueueFiles(paths);
  }
}

VoxstenException _voxstenException(String code) =>
    VoxstenException(code: code, message: 'fixture $code');

void _mockChannel(
  String name,
  Future<Object?> Function(MethodCall call) handler,
) {
  final messenger = TestDefaultBinaryMessengerBinding.instance
      .defaultBinaryMessenger;
  messenger.setMockMethodCallHandler(MethodChannel(name), handler);
  addTearDown(
    () => messenger.setMockMethodCallHandler(MethodChannel(name), null),
  );
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  group('voxsten/host getPaths', () {
    test('parses absolute app-private directories', () async {
      _mockChannel('voxsten/host', (call) async {
        expect(call.method, 'getPaths');
        return <String, String>{'filesDir': _filesDir, 'cacheDir': _cacheDir};
      });

      final paths = await VoxstenAndroidHost().getPaths();

      expect(paths.filesDir, _filesDir);
      expect(paths.cacheDir, _cacheDir);
      expect(resolveAndroidProfileBase(paths), _filesDir);
    });

    test('rejects relative, root and traversing filesDir', () async {
      for (final bad in <String>[
        'relative/files',
        '/',
        '/data/user/0/software.nzds.voxsten/../escape',
        '/data/user/0/software.nzds.voxsten/files\u0000',
      ]) {
        _mockChannel('voxsten/host', (call) async {
          return <String, String>{'filesDir': bad, 'cacheDir': _cacheDir};
        });

        await expectLater(
          VoxstenAndroidHost().getPaths(),
          throwsA(
            isA<VoxstenException>().having((e) => e.code, 'code', 'paths_invalid'),
          ),
          reason: 'filesDir=$bad',
        );
      }
    });

    test('rejects a payload missing cacheDir', () async {
      _mockChannel('voxsten/host', (call) async {
        return <String, String>{'filesDir': _filesDir};
      });

      await expectLater(
        VoxstenAndroidHost().getPaths(),
        throwsA(
          isA<VoxstenException>().having((e) => e.code, 'code', 'paths_invalid'),
        ),
      );
    });

    test('preserves the native paths_unavailable code', () async {
      _mockChannel('voxsten/host', (call) async {
        throw PlatformException(
          code: 'paths_unavailable',
          message: 'filesDir unavailable',
        );
      });

      await expectLater(
        VoxstenAndroidHost().getPaths(),
        throwsA(
          isA<VoxstenException>()
              .having((e) => e.code, 'code', 'paths_unavailable')
              .having((e) => e.message, 'message', contains('filesDir')),
        ),
      );
    });

    test('reports a missing host channel without a mock fallback', () async {
      await expectLater(
        VoxstenAndroidHost().getPaths(),
        throwsA(
          isA<VoxstenException>()
              .having((e) => e.code, 'code', 'host_channel_unavailable'),
        ),
      );
    });
  });

  group('voxsten/host prepareEssentialAssets', () {
    test('returns each native staging status', () async {
      const statuses = <String>['present', 'installed', 'absent'];
      var invocation = 0;
      _mockChannel('voxsten/host', (call) async {
        expect(call.method, 'prepareEssentialAssets');
        expect(call.arguments, isNull);
        final status = statuses[invocation++];
        return <String, Object?>{
          'status': status,
          'fileCount': status == 'absent' ? 0 : 3,
          'bytes': status == 'absent' ? 0 : 42,
          'seedDir': status == 'absent' ? null : '$_filesDir/models/essential',
        };
      });

      final host = VoxstenAndroidHost();
      for (final status in statuses) {
        expect(await host.prepareEssentialAssets(), status);
      }
      expect(invocation, statuses.length);
    });

    test('preserves staging failure and permits a later retry', () async {
      var attempts = 0;
      _mockChannel('voxsten/host', (call) async {
        attempts++;
        if (attempts == 1) {
          throw PlatformException(
            code: 'essential_assets_failed',
            message: 'packaged seed copy failed',
          );
        }
        return <String, Object?>{
          'status': 'installed',
          'fileCount': 3,
          'bytes': 42,
          'seedDir': '$_filesDir/models/essential',
        };
      });

      final host = VoxstenAndroidHost();
      await expectLater(
        () => host.prepareEssentialAssets(),
        throwsA(
          isA<VoxstenException>().having(
            (e) => e.code,
            'code',
            'essential_assets_failed',
          ),
        ),
      );
      expect(await host.prepareEssentialAssets(), 'installed');
      expect(attempts, 2);
    });

    test('rejects an unknown staging status', () async {
      _mockChannel('voxsten/host', (call) async {
        return <String, Object?>{
          'status': 'downloading',
          'fileCount': 0,
          'bytes': 0,
          'seedDir': null,
        };
      });

      final host = VoxstenAndroidHost();
      await expectLater(
        () => host.prepareEssentialAssets(),
        throwsA(
          isA<VoxstenException>().having(
            (e) => e.code,
            'code',
            'essential_assets_invalid',
          ),
        ),
      );
    });
  });

  group('voxsten/picker pickAudio', () {
    test('returns absolute imported paths and an empty cancel list', () async {
      const picked = <String>[
        '/data/user/0/software.nzds.voxsten/files/picked-imports/1/a.m4a',
      ];
      var reply = <String>[''];
      var invoke = 0;
      _mockChannel('voxsten/picker', (call) async {
        expect(call.method, 'pickAudio');
        invoke++;
        return reply;
      });

      reply = List<String>.of(picked);
      expect(await VoxstenAndroidHost().pickAudio(), picked);

      reply = <String>[];
      expect(await VoxstenAndroidHost().pickAudio(), isEmpty);
      expect(invoke, 2);
    });

    test('rejects relative and traversing picker paths', () async {
      for (final bad in <String>[
        'relative.wav',
        '/data/user/0/software.nzds.voxsten/../secret.wav',
      ]) {
        _mockChannel('voxsten/picker', (call) async {
          return <String>[bad];
        });

        await expectLater(
          VoxstenAndroidHost().pickAudio(),
          throwsA(
            isA<VoxstenException>()
                .having((e) => e.code, 'code', 'picker_path_invalid'),
          ),
          reason: 'path=$bad',
        );
      }
    });

    test('rejects a non-list payload', () async {
      _mockChannel('voxsten/picker', (call) async {
        return <String, dynamic>{'paths': <String>[]};
      });

      await expectLater(
        VoxstenAndroidHost().pickAudio(),
        throwsA(
          isA<VoxstenException>()
              .having((e) => e.code, 'code', 'picker_path_invalid'),
        ),
      );
    });

    test('preserves native picker errors such as picker_busy', () async {
      _mockChannel('voxsten/picker', (call) async {
        throw PlatformException(code: 'picker_busy', message: 'picker running');
      });

      await expectLater(
        VoxstenAndroidHost().pickAudio(),
        throwsA(
          isA<VoxstenException>().having((e) => e.code, 'code', 'picker_busy'),
        ),
      );
    });
  });

  group('VoxstenFfiClient.openAndroid', () {
    test('rejects non-private base paths before loading the library', () {
      for (final bad in <String>[
        'relative/files',
        '/',
        '/data/user/0/software.nzds.voxsten/../escape',
        '',
      ]) {
        expect(
          () => VoxstenFfiClient.openAndroid(privateBasePath: bad),
          throwsA(
            isA<VoxstenException>().having(
              (e) => e.code,
              'code',
              'android_profile_rejected',
            ),
          ),
          reason: 'base=$bad',
        );
      }
    });

    test('reports a missing Android library with a stable code', () {
      expect(
        () => VoxstenFfiClient.openAndroid(
          privateBasePath: _filesDir,
          soname: 'libvoxsten_absent_fixture.so',
        ),
        throwsA(
          isA<VoxstenException>().having(
            (e) => e.code,
            'code',
            'native_library_load_failed',
          ),
        ),
      );
    });
  });

  group('VoxstenAndroidBootstrap', () {
    Future<void> boot(
      WidgetTester tester,
      _FakeHost host,
      VoxstenAndroidBackendOpener opener,
    ) async {
      await tester.binding.setSurfaceSize(const Size(1180, 760));
      addTearDown(() => tester.binding.setSurfaceSize(null));
      await tester.pumpWidget(
        VoxstenAndroidBootstrap(host: host, openAndroidBackend: opener),
      );
      await tester.pump();
      await tester.pump();
    }

    testWidgets('finishes essential assets before opening the Rust backend', (
      tester,
    ) async {
      final calls = <String>[];
      final ready = Completer<String>();
      final host = _FakeHost(
        paths: const VoxstenAndroidPaths(
          filesDir: _filesDir,
          cacheDir: _cacheDir,
        ),
        essentialAssetsReady: ready,
        calls: calls,
      );
      final backend = _RecordingBackend();
      var opened = 0;

      await boot(tester, host, ({required soname, required privateBasePath}) {
        calls.add('open');
        opened++;
        return backend;
      });

      expect(calls, <String>['paths', 'prepare']);
      expect(opened, 0);
      expect(find.byType(ShellScreen), findsNothing);

      ready.complete('installed');
      await tester.pump();
      await tester.pump();

      expect(calls, <String>['paths', 'prepare', 'open']);
      expect(opened, 1);
      expect(find.byType(ShellScreen), findsOneWidget);
      expect(host.drainCalls, 0);
      expect(backend.calls, isEmpty);

      await tester.pumpWidget(const SizedBox.shrink());
    });

    testWidgets('essential asset failure is visible and never opens Rust', (
      tester,
    ) async {
      final host = _FakeHost(
        paths: const VoxstenAndroidPaths(
          filesDir: _filesDir,
          cacheDir: _cacheDir,
        ),
        essentialAssetsFailure: _voxstenException('essential_assets_failed'),
      );
      var opened = 0;

      await boot(tester, host, ({required soname, required privateBasePath}) {
        opened++;
        return _RecordingBackend();
      });

      final error = tester.widget<SelectableText>(
        find.byKey(VoxstenStartupFailure.errorKey),
      );
      expect(error.data, contains('essential_assets_failed'));
      expect(host.calls, <String>['paths', 'prepare']);
      expect(opened, 0);
      expect(find.byType(ShellScreen), findsNothing);
      expect(host.pickAudioCalls, 0);
      expect(host.drainCalls, 0);
    });

    testWidgets('Android startup gates shared audio behind an explicit action', (
      tester,
    ) async {
      const sharedPath =
          '/data/user/0/software.nzds.voxsten/files/shared-imports/1/voice.m4a';
      final host = _FakeHost(
        paths: const VoxstenAndroidPaths(
          filesDir: _filesDir,
          cacheDir: _cacheDir,
        ),
        sharedAudio: const <String>[sharedPath],
      );
      final backend = _RecordingBackend();
      String? seenSoname;
      String? seenBasePath;

      await boot(tester, host, ({required soname, required privateBasePath}) {
        seenSoname = soname;
        seenBasePath = privateBasePath;
        return backend;
      });

      final shell = tester.widget<ShellScreen>(find.byType(ShellScreen));
      expect(shell.controller.backend, same(backend));
      expect(shell.controller.liveCaptureSupported, isFalse);
      expect(shell.controller.canImportSharedAudio, isTrue);
      expect(seenSoname, kAndroidLibrarySoname);
      expect(seenBasePath, _filesDir);
      expect(find.byKey(VoxstenStartupFailure.errorKey), findsNothing);
      expect(host.pickAudioCalls, 0);
      expect(host.drainCalls, 0);
      expect(backend.calls, isEmpty);

      final action = find.byKey(const ValueKey<String>('home-import-shared'));
      expect(action, findsOneWidget);
      await tester.ensureVisible(action);
      await tester.pump();
      await tester.tap(action);
      await tester.pump();
      await tester.pump();

      expect(host.drainCalls, 1);
      expect(host.pickAudioCalls, 0);
      expect(backend.calls, <String>['enqueue']);
      expect(backend.queue.single.sourcePath, sharedPath);

      await tester.pumpWidget(const SizedBox.shrink());
    });

    testWidgets('host failure shows the stable code and never builds a shell', (
      tester,
    ) async {
      final host = _FakeHost(
        paths: const VoxstenAndroidPaths(
          filesDir: _filesDir,
          cacheDir: _cacheDir,
        ),
        failure: _voxstenException('paths_unavailable'),
      );
      var opened = 0;

      await boot(tester, host, ({required soname, required privateBasePath}) {
        opened++;
        return _RecordingBackend();
      });

      final error = tester.widget<SelectableText>(
        find.byKey(VoxstenStartupFailure.errorKey),
      );
      expect(error.data, contains('paths_unavailable'));
      expect(find.byType(ShellScreen), findsNothing);
      expect(opened, 0);
      expect(host.pickAudioCalls, 0);
      expect(host.drainCalls, 0);
    });

    testWidgets('backend init failure keeps the Android soname hint', (
      tester,
    ) async {
      final host = _FakeHost(
        paths: const VoxstenAndroidPaths(
          filesDir: _filesDir,
          cacheDir: _cacheDir,
        ),
      );

      await boot(tester, host, ({required soname, required privateBasePath}) {
        throw _voxstenException('native_library_load_failed');
      });

      final error = tester.widget<SelectableText>(
        find.byKey(VoxstenStartupFailure.errorKey),
      );
      expect(error.data, contains('native_library_load_failed'));
      expect(error.data, contains(kAndroidLibrarySoname));
      expect(find.byType(ShellScreen), findsNothing);
    });
  });

  testWidgets('desktop startup keeps live capture and no shared-audio action', (
    tester,
  ) async {
    await tester.binding.setSurfaceSize(const Size(1180, 760));
    addTearDown(() => tester.binding.setSurfaceSize(null));
    final backend = _RecordingBackend();

    await tester.pumpWidget(
      VoxstenStartup(
        libraryPath: 'desktop-fixture.dll',
        openBackend: ({required libraryPath}) => backend,
      ),
    );
    await tester.pump();
    await tester.pump();

    final shell = tester.widget<ShellScreen>(find.byType(ShellScreen));
    expect(shell.controller.liveCaptureSupported, isTrue);
    expect(shell.controller.canImportSharedAudio, isFalse);
    expect(
      find.byKey(const ValueKey<String>('capture-primary')),
      findsOneWidget,
    );
    expect(
      find.byKey(const ValueKey<String>('home-import-shared')),
      findsNothing,
    );
    expect(backend.calls, isEmpty);

    await tester.pumpWidget(const SizedBox.shrink());
  });
}