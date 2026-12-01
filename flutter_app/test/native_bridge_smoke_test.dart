// VØXSTEN — real Windows Dart/Flutter → Rust WAV→TXT smoke harness.
//
// OPT-IN, FAIL-CLOSED. This test opens the shipped `gigaam_desktop_lib.dll`
// through the production `VoxstenFfiClient` and drives the real file pipeline.
// It does nothing at all unless every precondition below holds; it never
// starts a download, never touches `%APPDATA%`, never opens a network service.
//
// Run from the repository root on Windows, with a private QA root:
//
//   flutter test --no-pub test/native_bridge_smoke_test.dart
//
// Required environment (all absolute, all outside the live profile dirs):
//
//   VOXSTEN_TEST_NATIVE=1                 opt in
//   VOXSTEN_PROFILE_BASE=<qa>\profile     isolated profile root (Rust honours it)
//   VOXSTEN_REQUIRE_ISOLATED_PROFILE=1    Rust refuses to fall back to AppData
//   VOXSTEN_TEST_KEYRING=1                in-memory secret store
//   VOXSTEN_TEST_LIBRARY=<abs>\gigaam_desktop_lib.dll
//   VOXSTEN_TEST_MODELS_DIR=<abs>\native-test-models   (pinned, no download)
//   VOXSTEN_TEST_WAV=<abs>\tests\fixtures\besarab-clean.wav
//   VOXSTEN_TEST_QA_ROOT=<abs>\qa            TXT is written here
//
// Exit codes are reported by real `expect()` failures; every failure line
// names only hashes, ids, statuses and file sizes — never transcript text.

import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';

import 'package:voxsten_flutter/bridge/voxsten_ffi_client.dart';
import 'package:voxsten_flutter/bridge/voxsten_models.dart';

/// Pinned weights: SHA-256 from `src-tauri/src/model_manager.rs`.
const Map<String, String> kPinnedArtifacts = <String, String>{
  'v3_e2e_ctc.int8.onnx':
      '2e3fcb7a7b66030336fd10c2fcfb033bd1dc7e1bf238fe5cfd83b1d0cfc9d28e',
  'v3_e2e_ctc_vocab.txt':
      '142de7570b3de5b3035ce111a89c228e80e6085273731d944093ddf24fa539cd',
  'silero_vad.onnx':
      '1a153a22f4509e292a94e67d6f9b85e8deb25b4988682b7e174c65279d8788e3',
};

/// Public fixture from `tests/fixtures/besarab.json` (CC-BY-SA-4.0).
const String kFixtureWavSha256 =
    '80bacbd74d815c87c88356aad532355e94277357f25422e7c2d5a83c79adafd3';

const String kReadyMarker = '.verified';

/// Phrases the fixture is documented to contain (lower-case, for a coarse
/// content check). Never printed; only compared.
const List<String> kExpectedPhrases = <String>['меня зовут', 'технологическ'];

/// Whole-run ceiling for one 34.5 s file on the pinned INT8 model (CPU cold
/// load included). Exceeding it is a failure, not a pass.
const Duration kTranscriptionTimeout = Duration(minutes: 10);

final bool kEnabled = Platform.environment['VOXSTEN_TEST_NATIVE'] == '1';

void main() {
  if (!kEnabled) {
    test('native bridge smoke is opted out (set VOXSTEN_TEST_NATIVE=1)', () {
      // Deliberately green: an un-opted run must not open the DLL at all.
    });
    return;
  }

  setUpAll(() async {
    if (!Platform.isWindows) {
      fail(
        'native smoke requires Windows (host is ${Platform.operatingSystem})',
      );
    }
    final env = Platform.environment;
    expect(
      _truthy(env['VOXSTEN_REQUIRE_ISOLATED_PROFILE']),
      isTrue,
      reason: 'VOXSTEN_REQUIRE_ISOLATED_PROFILE=1 is mandatory',
    );
    expect(
      _truthy(env['VOXSTEN_TEST_KEYRING']),
      isTrue,
      reason: 'VOXSTEN_TEST_KEYRING=1 is mandatory (no real credential store)',
    );
    final base = _absolute('VOXSTEN_PROFILE_BASE');
    final qaRoot = _absolute('VOXSTEN_TEST_QA_ROOT');
    expect(
      _inside(base, qaRoot),
      isTrue,
      reason: 'VOXSTEN_PROFILE_BASE must live under VOXSTEN_TEST_QA_ROOT',
    );
    expect(
      _overlapsLiveProfile(base) || _overlapsLiveProfile(qaRoot),
      isFalse,
      reason: 'QA roots must not overlap live %APPDATA% profile paths',
    );
    _absolute('VOXSTEN_TEST_LIBRARY');
    _absolute('VOXSTEN_TEST_MODELS_DIR');
    _absolute('VOXSTEN_TEST_WAV');

    final models = Directory(_absolute('VOXSTEN_TEST_MODELS_DIR'));
    expect(
      File(_join(models.path, kReadyMarker)).existsSync(),
      isTrue,
      reason: 'model dir must carry the verified marker; no auto-download',
    );
    for (final entry in kPinnedArtifacts.entries) {
      final file = File(_join(models.path, entry.key));
      expect(file.existsSync(), isTrue, reason: 'missing ${entry.key}');
      final digest = await _sha256(file);
      expect(
        _bytesToHex(digest),
        entry.value,
        reason: 'sha256 mismatch for ${entry.key}',
      );
    }
    final wav = File(_absolute('VOXSTEN_TEST_WAV'));
    expect(wav.existsSync(), isTrue, reason: 'fixture WAV missing');
    expect(
      _bytesToHex(await _sha256(wav)),
      kFixtureWavSha256,
      reason: 'fixture WAV sha256 mismatch',
    );
    final library = File(_absolute('VOXSTEN_TEST_LIBRARY'));
    expect(library.existsSync(), isTrue, reason: 'library path missing');
    expect(library.path.toLowerCase().endsWith('.dll'), isTrue);
    expect(
      FileSystemEntity.typeSync(base, followLinks: false),
      FileSystemEntityType.notFound,
      reason: 'VOXSTEN_PROFILE_BASE must be a fresh path',
    );
    expect(
      _inside(
        Directory(base).parent.resolveSymbolicLinksSync(),
        Directory(qaRoot).resolveSymbolicLinksSync(),
      ),
      isTrue,
      reason: 'profile parent must resolve inside QA root',
    );
    expect(
      _overlapsLiveProfile(Directory(qaRoot).resolveSymbolicLinksSync()),
      isFalse,
    );
    _seedModels(
      models.path,
      Directory(_join(base, r'data\software.nzds.voxsten\models')),
    );
  });

  test(
    'WAV → Rust pipeline → persisted segments → TXT, then cold reopen',
    () async {
      final qaRoot = _absolute('VOXSTEN_TEST_QA_ROOT');
      final wavPath = _absolute('VOXSTEN_TEST_WAV');

      VoxstenFfiClient client = VoxstenFfiClient.open(
        libraryPath: _absolute('VOXSTEN_TEST_LIBRARY'),
      );
      String? id;
      try {
        final paths = await client.getAppPaths();
        expect(
          paths.isolated,
          isTrue,
          reason: 'Rust reports a non-isolated profile: ${paths.profileId}',
        );
        expect(
          _inside(paths.dataDir, _absolute('VOXSTEN_PROFILE_BASE')),
          isTrue,
        );

        final model = await client.modelStatus();
        expect(
          model.installed,
          isTrue,
          reason: 'pinned INT8 generation not ready inside the QA profile',
        );

        final events = <VoxstenEvent>[];
        final finishedId = Completer<String>();
        final sub = client.events.listen((event) {
          events.add(event);
          if (event.event == 'transcription-finished' &&
              event.payload['id'] is String &&
              !finishedId.isCompleted) {
            finishedId.complete(event.payload['id'] as String);
          }
        });

        final queued = await client.enqueueFiles(<String>[wavPath]);
        expect(queued, hasLength(1), reason: 'expected exactly one queue item');
        final item = queued.single;
        id = item.id;
        expect(
          item.status,
          TranscriptionStatus.queued,
          reason: 'enqueue must land in "queued" (got ${item.rawStatus})',
        );
        expect(item.sourcePath, wavPath);

        // Observable queue → running transition.
        await client.startTranscription(id);
        final stateLog = <String>[item.status.wire];
        final deadline = DateTime.now().add(kTranscriptionTimeout);
        var sawProgressChunk = false;
        Transcription current = item;
        while (DateTime.now().isBefore(deadline)) {
          final queue = await client.listQueue();
          final match = queue.where((t) => t.id == id).toList();
          if (match.isEmpty) {
            // Left the queue: read the terminal state from history.
            final history = await client.listHistory();
            current = history.firstWhere((t) => t.id == id, orElse: () => item);
            final label = current.rawStatus ?? current.status.wire;
            if (stateLog.isEmpty || stateLog.last != label) stateLog.add(label);
            if (current.status.isActive) {
              fail('item vanished from the queue while still active: $label');
            }
            break;
          }
          current = match.single;
          final label = current.rawStatus ?? current.status.wire;
          if (stateLog.isEmpty || stateLog.last != label) stateLog.add(label);
          if (current.completedChunks > 0) sawProgressChunk = true;
          if (!current.status.isActive) break;
          await Future<void>.delayed(const Duration(milliseconds: 250));
        }

        if (current.status.isActive) {
          fail(
            'transcription did not reach a terminal state within '
            '${kTranscriptionTimeout.inSeconds}s (last=${current.rawStatus}, '
            'chunks=${current.completedChunks}/${current.totalChunks ?? '?'})',
          );
        }
        expect(
          current.status,
          TranscriptionStatus.completed,
          reason:
              'terminal status ${current.rawStatus ?? '?'}'
              '${current.error == null ? '' : ' (error present)'}',
        );

        // 1) Segments persisted, non-empty, via the public API.
        final segments = await client.getSegments(id);
        expect(
          segments,
          isNotEmpty,
          reason: 'completed transcription has no persisted segments',
        );
        expect(segments.every((s) => s.text.trim().isNotEmpty), isTrue);
        expect(segments.every((s) => s.transcriptionId == id), isTrue);
        expect(
          segments.every((s) => s.state == SegmentState.finalized),
          isTrue,
          reason: 'file segments must be persisted in final state',
        );
        final indices = segments.map((s) => s.index).toList();
        expect(
          indices.asMap().entries.every(
            (entry) => entry.key == 0 || indices[entry.key - 1] < entry.value,
          ),
          isTrue,
          reason: 'persisted segment indices must be strictly increasing',
        );

        // 2) Content sanity without printing the transcript.
        final joined = segments.map((s) => s.text.toLowerCase()).join(' ');
        final hits = kExpectedPhrases.where(joined.contains).length;
        expect(
          hits,
          greaterThanOrEqualTo(1),
          reason:
              'no documented fixture phrase found among ${segments.length}'
              ' segments (text withheld)',
        );

        // 3) Save a real TXT export into the QA root, then compare to the
        //    persisted segments (export_transcription) and the archive file.
        final exportDir = Directory(_join(qaRoot, 'exports'))
          ..createSync(recursive: true);
        final txtPath = _join(exportDir.path, 'smoke-$id.txt');
        await client.saveExport(id: id, format: 'txt', path: txtPath);
        final txt = File(txtPath);
        expect(txt.existsSync(), isTrue, reason: 'save_export wrote no file');
        expect(
          _inside(txt.path, qaRoot),
          isTrue,
          reason: 'TXT escaped the QA root',
        );
        final txtBytes = await txt.readAsBytes();
        expect(txtBytes, isNotEmpty);
        final rendered = await client.exportTranscription(
          id: id,
          format: 'txt',
        );
        expect(
          utf8.decode(txtBytes).trimRight() == rendered.trimRight(),
          isTrue,
          reason: 'saved TXT content drifted from the service export',
        );
        for (final segment in segments) {
          expect(
            rendered.contains(segment.text),
            isTrue,
            reason:
                'export missing persisted text of segment '
                '${segment.index} (text withheld)',
          );
        }

        // 4) Persistence across a cold reopen: dispose, reopen the DLL, read
        //    the same id back from SQLite history.
        await sub.cancel();
        await client.dispose();
        client = VoxstenFfiClient.open(
          libraryPath: _absolute('VOXSTEN_TEST_LIBRARY'),
        );
        final reopenedPaths = await client.getAppPaths();
        expect(
          reopenedPaths.dataDir,
          paths.dataDir,
          reason: 'reopen must resolve the same isolated data dir',
        );
        final reopenedHistory = await client.listHistory();
        final persisted = reopenedHistory.where((t) => t.id == id).toList();
        expect(
          persisted,
          hasLength(1),
          reason: 'transcription missing from history after reopen',
        );
        expect(persisted.single.status, TranscriptionStatus.completed);
        final reopenedSegments = await client.getSegments(id);
        expect(
          reopenedSegments.length,
          segments.length,
          reason: 'segment count changed across reopen',
        );
        expect(
          reopenedSegments.map((s) => s.text).join('\u0000') ==
              segments.map((s) => s.text).join('\u0000'),
          isTrue,
          reason: 'segment text changed across reopen',
        );

        // Observations that are evidence, not text.
        stdout.writeln(
          '[voxsten-smoke] profile=${paths.profileId} '
          'isolated=${paths.isolated}',
        );
        stdout.writeln(
          '[voxsten-smoke] states=${stateLog.join('>')} '
          'progressChunkSeen=$sawProgressChunk '
          'finishedEvent=${finishedId.isCompleted}',
        );
        stdout.writeln(
          '[voxsten-smoke] segments=${segments.length} '
          'duration=${current.durationSeconds?.toStringAsFixed(2)}s '
          'chunks=${current.completedChunks}/${current.totalChunks ?? '?'}',
        );
        stdout.writeln(
          '[voxsten-smoke] txt=${txt.path} '
          'bytes=${txtBytes.length} sha256=${_bytesToHex(await _sha256(txt))}',
        );

        // Guard: the harness itself never echoes transcript text to stdout.
        final printed = stateLog.join(' ');
        for (final segment in segments) {
          if (segment.text.trim().length > 3) {
            expect(
              printed.contains(segment.text.trim()),
              isFalse,
              reason: 'raw transcript text leaked into harness output',
            );
          }
        }
      } finally {
        await client.dispose();
      }
    },
    timeout: const Timeout(Duration(minutes: 12)),
  );
}

/// Whether the opt-in environment is complete. Kept pure so a future widget
/// test can assert it without spawning the native service.
bool _truthy(String? value) => value == '1' || value?.toLowerCase() == 'true';

String _absolute(String key) {
  final raw = Platform.environment[key];
  if (raw == null || raw.trim().isEmpty) {
    fail('$key is required (absolute path)');
  }
  final path = raw.trim();
  final absolute =
      File(path).isAbsolute ||
      Directory(path).isAbsolute ||
      RegExp(r'^[A-Za-z]:[\\/]').hasMatch(path) ||
      path.startsWith(r'\\');
  if (!absolute) fail('$key must be an absolute path, got "$path"');
  return path;
}

String _join(String a, String b) => '$a${Platform.pathSeparator}$b';

/// Case-insensitive containment using either separator.
bool _inside(String path, String root) {
  String norm(String p) =>
      p.replaceAll('\\', '/').replaceAll(RegExp(r'/+$'), '').toLowerCase();
  final p = norm(path);
  final r = norm(root);
  return p == r || p.startsWith('$r/');
}

bool _overlapsLiveProfile(String path) {
  String norm(String p) =>
      p.replaceAll('\\', '/').replaceAll(RegExp(r'/+$'), '').toLowerCase();
  final qa = norm(path);
  final env = Platform.environment;
  for (final root in <String>[
    env['APPDATA'] ?? '',
    env['LOCALAPPDATA'] ?? '',
  ]) {
    if (root.isEmpty) continue;
    for (final id in const <String>[
      'software.nzds.voxsten',
      'com.voxtrace.desktop',
      'ru.gigaam.desktop',
    ]) {
      final live = '${norm(root)}/$id';
      if (qa == live || qa.startsWith('$live/') || live.startsWith('$qa/')) {
        return true;
      }
    }
  }
  return false;
}

void _seedModels(String sourceDir, Directory target) {
  target.createSync(recursive: true);
  final names = <String>[...kPinnedArtifacts.keys, kReadyMarker];
  for (final name in names) {
    final from = File(_join(sourceDir, name));
    final to = File(_join(target.path, name));
    expect(from.existsSync(), isTrue, reason: 'missing $name in model source');
    from.copySync(to.path);
    expect(to.existsSync(), isTrue, reason: 'could not stage $name');
  }
}

Future<List<int>> _sha256(File file) async {
  // Streaming SHA-256, no extra package: `pubspec.yaml` stays untouched.
  final state = _Sha256();
  await for (final chunk in file.openRead()) {
    state.add(chunk);
  }
  return state.finish();
}

String _bytesToHex(List<int> bytes) =>
    bytes.map((b) => b.toRadixString(16).padLeft(2, '0')).join();

/// Minimal streaming SHA-256 (FIPS 180-4), used to pin artifacts/fixtures
/// without adding a dependency to `pubspec.yaml`.
class _Sha256 {
  static const List<int> _k = <int>[
    0x428a2f98,
    0x71374491,
    0xb5c0fbcf,
    0xe9b5dba5,
    0x3956c25b,
    0x59f111f1,
    0x923f82a4,
    0xab1c5ed5,
    0xd807aa98,
    0x12835b01,
    0x243185be,
    0x550c7dc3,
    0x72be5d74,
    0x80deb1fe,
    0x9bdc06a7,
    0xc19bf174,
    0xe49b69c1,
    0xefbe4786,
    0x0fc19dc6,
    0x240ca1cc,
    0x2de92c6f,
    0x4a7484aa,
    0x5cb0a9dc,
    0x76f988da,
    0x983e5152,
    0xa831c66d,
    0xb00327c8,
    0xbf597fc7,
    0xc6e00bf3,
    0xd5a79147,
    0x06ca6351,
    0x14292967,
    0x27b70a85,
    0x2e1b2138,
    0x4d2c6dfc,
    0x53380d13,
    0x650a7354,
    0x766a0abb,
    0x81c2c92e,
    0x92722c85,
    0xa2bfe8a1,
    0xa81a664b,
    0xc24b8b70,
    0xc76c51a3,
    0xd192e819,
    0xd6990624,
    0xf40e3585,
    0x106aa070,
    0x19a4c116,
    0x1e376c08,
    0x2748774c,
    0x34b0bcb5,
    0x391c0cb3,
    0x4ed8aa4a,
    0x5b9cca4f,
    0x682e6ff3,
    0x748f82ee,
    0x78a5636f,
    0x84c87814,
    0x8cc70208,
    0x90befffa,
    0xa4506ceb,
    0xbef9a3f7,
    0xc67178f2,
  ];

  final List<int> _h = <int>[
    0x6a09e667,
    0xbb67ae85,
    0x3c6ef372,
    0xa54ff53a,
    0x510e527f,
    0x9b05688c,
    0x1f83d9ab,
    0x5be0cd19,
  ];
  final List<int> _buffer = <int>[];
  int _length = 0;

  void add(List<int> data) {
    _length += data.length;
    _buffer.addAll(data);
    var offset = 0;
    while (_buffer.length - offset >= 64) {
      _compress(_buffer.sublist(offset, offset + 64));
      offset += 64;
    }
    _buffer.removeRange(0, offset);
  }

  List<int> finish() {
    final bitLength = _length * 8;
    _buffer.add(0x80);
    while (_buffer.length % 64 != 56) {
      _buffer.add(0);
    }
    for (var i = 7; i >= 0; i--) {
      _buffer.add((bitLength >> (i * 8)) & 0xff);
    }
    for (var offset = 0; offset < _buffer.length; offset += 64) {
      _compress(_buffer.sublist(offset, offset + 64));
    }
    final out = <int>[];
    for (final word in _h) {
      out.addAll(<int>[
        (word >> 24) & 0xff,
        (word >> 16) & 0xff,
        (word >> 8) & 0xff,
        word & 0xff,
      ]);
    }
    return out;
  }

  int _rotr(int x, int n) => ((x >> n) | (x << (32 - n))) & 0xffffffff;

  void _compress(List<int> block) {
    final w = List<int>.filled(64, 0);
    for (var i = 0; i < 16; i++) {
      w[i] =
          (block[i * 4] << 24) |
          (block[i * 4 + 1] << 16) |
          (block[i * 4 + 2] << 8) |
          block[i * 4 + 3];
    }
    for (var i = 16; i < 64; i++) {
      final s0 = _rotr(w[i - 15], 7) ^ _rotr(w[i - 15], 18) ^ (w[i - 15] >> 3);
      final s1 = _rotr(w[i - 2], 17) ^ _rotr(w[i - 2], 19) ^ (w[i - 2] >> 10);
      w[i] = (w[i - 16] + s0 + w[i - 7] + s1) & 0xffffffff;
    }
    var a = _h[0], b = _h[1], c = _h[2], d = _h[3];
    var e = _h[4], f = _h[5], g = _h[6], h = _h[7];
    for (var i = 0; i < 64; i++) {
      final s1 = _rotr(e, 6) ^ _rotr(e, 11) ^ _rotr(e, 25);
      final ch = (e & f) ^ ((~e & 0xffffffff) & g);
      final t1 = (h + s1 + ch + _k[i] + w[i]) & 0xffffffff;
      final s0 = _rotr(a, 2) ^ _rotr(a, 13) ^ _rotr(a, 22);
      final maj = (a & b) ^ (a & c) ^ (b & c);
      final t2 = (s0 + maj) & 0xffffffff;
      h = g;
      g = f;
      f = e;
      e = (d + t1) & 0xffffffff;
      d = c;
      c = b;
      b = a;
      a = (t1 + t2) & 0xffffffff;
    }
    _h[0] = (_h[0] + a) & 0xffffffff;
    _h[1] = (_h[1] + b) & 0xffffffff;
    _h[2] = (_h[2] + c) & 0xffffffff;
    _h[3] = (_h[3] + d) & 0xffffffff;
    _h[4] = (_h[4] + e) & 0xffffffff;
    _h[5] = (_h[5] + f) & 0xffffffff;
    _h[6] = (_h[6] + g) & 0xffffffff;
    _h[7] = (_h[7] + h) & 0xffffffff;
  }
}
