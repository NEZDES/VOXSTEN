// VØXSTEN — opt-in FFI smoke: cancel a FILE transcription that has already
// started, then prove the row reaches the authoritative terminal `cancelled`
// state and stays there across a cold reopen.
//
// Candidate destination (copy verbatim; see README.md in this staging dir):
//   flutter_app/test/native_cancel_smoke_test.dart
//
// Guard design, env contract, pinned hashes and SHA-256 helper are the ones
// already verified in `flutter_app/test/native_bridge_smoke_test.dart`:
// opt-in via VOXSTEN_TEST_NATIVE=1, fail-closed preconditions, isolated
// profile, in-memory keyring, pinned cached models, public fixture only.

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

final bool kEnabled = Platform.environment['VOXSTEN_TEST_NATIVE'] == '1';

// Bounds. None of these change production timing; they only bound how long
// the harness waits before declaring a failure.
const Duration kStartDeadline = Duration(minutes: 5); // queued → transcribing
const Duration kCancelSettle = Duration(minutes: 3); // cancelled or fail
const Duration kTranscribingPoll = Duration(milliseconds: 100);
const Duration kTerminalPoll = Duration(milliseconds: 250);

/// Cancel is issued only after this many segments are persisted *and* the row
/// is observed authoritative-`transcribing`. Earlier means no race window.
const int kMinSegmentsBeforeCancel = 1;

void main() {
  if (!kEnabled) {
    test('native cancel smoke is opted out (set VOXSTEN_TEST_NATIVE=1)', () {
      // Deliberately green: an un-opted run must not open the DLL at all.
    });
    return;
  }

  setUpAll(() async {
    if (!Platform.isWindows) {
      fail(
        'native cancel smoke requires Windows '
        '(host is ${Platform.operatingSystem})',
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
      expect(
        _bytesToHex(await _sha256(file)),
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
    'cancel of a running file transcription lands and holds cancelled',
    () async {
      final wavPath = _absolute('VOXSTEN_TEST_WAV');
      final libraryPath = _absolute('VOXSTEN_TEST_LIBRARY');

      VoxstenFfiClient client = VoxstenFfiClient.open(libraryPath: libraryPath);
      String? id;
      try {
        final paths = await client.getAppPaths();
        expect(
          paths.isolated,
          isTrue,
          reason: 'Rust reports a non-isolated profile: ${paths.profileId}',
        );
        final model = await client.modelStatus();
        expect(
          model.installed,
          isTrue,
          reason: 'pinned INT8 generation not ready inside the QA profile',
        );

        final queued = await client.enqueueFiles(<String>[wavPath]);
        expect(queued, hasLength(1));
        id = queued.single.id;
        expect(queued.single.status, TranscriptionStatus.queued);
        await client.startTranscription(id);

        // ---- Phase A: observe AUTHORITATIVE `transcribing` for this id.

        // The cancel guard: the worker has really begun file processing —
        // at least one finalized segment is already persisted for the id.
        // Both facts must be observed *before* the cancel call, otherwise the
        // test would only exercise a queued cancel, not a running one.
        final segmentsBefore = await _waitForActiveSegments(client, id);
        expect(
          segmentsBefore,
          greaterThanOrEqualTo(kMinSegmentsBeforeCancel),
          reason:
              'no persisted segment while $id was still transcribing '
              '— no race window to test',
        );
        final preCancelQueue = await client.listQueue();
        expect(
          preCancelQueue.any(
            (t) => t.id == id && t.status == TranscriptionStatus.transcribing,
          ),
          isTrue,
          reason: 'row left authoritative "transcribing" before the cancel',
        );

        // ---- Act: the production cancel command for that exact id.
        await client.cancelTranscription(id);

        // ---- Phase B: bounded settle. request_cancel only sets
        //      cancel_requested; status flips to `cancelled` only when the
        //      worker acknowledges (queue.rs acknowledge_cancel). So the
        //      invariant is: after settle the authoritative row is
        //      `cancelled` and it is not `completed`.
        final settled = await _waitTerminal(client, id, kCancelSettle);
        expect(
          settled,
          isNotNull,
          reason:
              'no terminal state within ${kCancelSettle.inSeconds}s after '
              'cancel (worker still holding the row)',
        );
        expect(
          settled!.status,
          TranscriptionStatus.cancelled,
          reason:
              'terminal status after cancel was '
              '${settled.rawStatus ?? '?'} (expected cancelled)',
        );

        // ---- Phase C: stability — cancelled must hold, not drift back.
        for (var i = 0; i < 4; i++) {
          await Future<void>.delayed(kTerminalPoll);
          final again = await _readState(client, id);
          expect(
            again?.status,
            TranscriptionStatus.cancelled,
            reason: 'cancelled row drifted to ${again?.rawStatus ?? 'absent'}',
          );
        }

        // ---- Phase D: cold reopen (dispose + reopen DLL) then re-assert.
        await client.dispose();
        client = VoxstenFfiClient.open(libraryPath: libraryPath);
        final reopened = await client.listHistory();
        final match = reopened.where((t) => t.id == id).toList();
        expect(
          match,
          hasLength(1),
          reason: 'cancelled row missing from history after reopen',
        );
        expect(
          match.single.status,
          TranscriptionStatus.cancelled,
          reason:
              'reopened status ${match.single.rawStatus ?? '?'} '
              '(expected cancelled)',
        );

        stdout.writeln(
          '[voxsten-cancel] profile=${paths.profileId} '
          'isolated=${paths.isolated}',
        );
        stdout.writeln(
          '[voxsten-cancel] raced=true segmentsBefore=$segmentsBefore '
          'settled=${settled.rawStatus ?? settled.status.wire} '
          'reopened=${match.single.rawStatus ?? '?'}',
        );
      } finally {
        await client.dispose();
      }
    },
    timeout: const Timeout(Duration(minutes: 10)),
  );
}

/// `transcribing` may precede the first streaming segment. Wait for both.
Future<int> _waitForActiveSegments(VoxstenFfiClient client, String id) async {
  final deadline = DateTime.now().add(kStartDeadline);
  while (DateTime.now().isBefore(deadline)) {
    final view = await _readState(client, id);
    if (view?.status == TranscriptionStatus.transcribing) {
      final count = (await client.getSegments(id)).length;
      if (count >= kMinSegmentsBeforeCancel) return count;
    }
    if (view != null && !view.status.isActive) return 0;
    await Future<void>.delayed(kTranscribingPoll);
  }
  return 0;
}

/// Waits until [id] reaches any non-active status, returning the row, or null.
Future<Transcription?> _waitTerminal(
  VoxstenFfiClient client,
  String id,
  Duration budget,
) async {
  final deadline = DateTime.now().add(budget);
  while (DateTime.now().isBefore(deadline)) {
    final view = await _readState(client, id);
    if (view != null && !view.status.isActive) return view;
    await Future<void>.delayed(kTerminalPoll);
  }
  return _readState(client, id);
}

/// The authoritative view for [id]: the queue while active, history once the
/// row has left the queue. Matches the verified smoke's read order.
Future<Transcription?> _readState(VoxstenFfiClient client, String id) async {
  final queue = await client.listQueue();
  final inQueue = queue.where((t) => t.id == id).toList();
  if (inQueue.isNotEmpty) return inQueue.single;
  final history = await client.listHistory();
  final inHistory = history.where((t) => t.id == id).toList();
  return inHistory.isEmpty ? null : inHistory.single;
}

/// Whether the opt-in environment is complete.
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

/// Minimal streaming SHA-256 (FIPS 180-4).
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
