import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:voxsten_flutter/bridge/mock_voxsten_backend.dart';
import 'package:voxsten_flutter/bridge/voxsten_models.dart';
import 'package:voxsten_flutter/main.dart';

class CaptureBackend extends MockVoxstenBackend {
  final stopAck = Completer<void>();
  final calls = <String>[];
  bool finalizing = false;
  bool failStop = false;

  @override
  Future<List<String>> stopLive() async {
    calls.add('stop');
    if (failStop) throw StateError('fixture stop failed');
    await stopAck.future;
    finalizing = true;
    return super.stopLive();
  }

  @override
  Future<bool> liveFinalizing() async => finalizing;

  @override
  Future<void> dispose() async {
    calls.add('dispose');
    await super.dispose();
  }
}

void main() {
  const codec = StandardMethodCodec();
  Future<bool?> close(WidgetTester tester) async {
    final answer = Completer<bool?>();
    await tester.binding.defaultBinaryMessenger.handlePlatformMessage(
      'voxsten/window',
      codec.encodeMethodCall(const MethodCall('close')),
      (data) => answer.complete(
        data == null ? null : codec.decodeEnvelope(data) as bool,
      ),
    );
    return answer.future;
  }

  Future<void> start(WidgetTester tester, CaptureBackend backend) async {
    await tester.binding.setSurfaceSize(const Size(1180, 760));
    addTearDown(() => tester.binding.setSurfaceSize(null));
    await tester.pumpWidget(
      VoxstenStartup(
        libraryPath: 'test.dll',
        openBackend: ({required libraryPath}) => backend,
      ),
    );
    await backend.startLive(
      source: LiveSource.microphone,
      microphone: '',
      archiveFormat: null,
      micGain: 1,
    );
  }

  testWidgets(
    'window close waits for stop and finalization; repeated requests share shutdown',
    (tester) async {
      final backend = CaptureBackend();
      await start(tester, backend);
      final first = close(tester);
      final second = close(tester);
      await tester.pump();
      expect(backend.calls, ['stop']);
      backend.stopAck.complete();
      await tester.pump(const Duration(milliseconds: 300));
      expect(backend.calls, ['stop']);
      backend.finalizing = false;
      await tester.pump(const Duration(milliseconds: 300));
      expect(await first, isTrue);
      expect(await second, isTrue);
      await tester.pumpWidget(const SizedBox.shrink());
      expect(backend.calls, ['stop', 'dispose']);
    },
  );

  testWidgets('failed stop vetoes close and the next request can retry', (
    tester,
  ) async {
    final backend = CaptureBackend()..failStop = true;
    await start(tester, backend);
    final first = close(tester);
    await tester.pump();
    expect(await first, isFalse);
    expect(backend.calls, ['stop']);
    backend.failStop = false;
    backend.stopAck.complete();
    final second = close(tester);
    await tester.pump();
    backend.finalizing = false;
    await tester.pump(const Duration(milliseconds: 300));
    expect(await second, isTrue);
    await tester.pumpWidget(const SizedBox.shrink());
    expect(backend.calls, ['stop', 'stop', 'dispose']);
  });
}
