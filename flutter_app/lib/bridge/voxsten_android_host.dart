import 'package:flutter/services.dart';

import 'voxsten_models.dart';

/// Android only: native channel that reports this app's private directories.
const String kVoxstenHostChannel = 'voxsten/host';

/// Android only: native channel that imports audio through the SAF picker or
/// drains material received through `ACTION_SEND`.
const String kVoxstenPickerChannel = 'voxsten/picker';

/// Android only: foreground microphone capture into one app-private WAV.
const String kVoxstenRecordChannel = 'voxsten/record';

/// Typed boundary for the native `voxsten/record` contract.
abstract interface class VoxstenMicrophoneRecorder {
  Future<AndroidRecordingFormat> startRecording();
  Future<AndroidRecordedTake> stopRecording();
  Future<bool> cancelRecording();
}

class AndroidRecordingFormat {
  const AndroidRecordingFormat({
    required this.sampleRate,
    required this.channels,
    required this.bitsPerSample,
    required this.maxDurationMillis,
  });

  final int sampleRate;
  final int channels;
  final int bitsPerSample;
  final int maxDurationMillis;
}

class AndroidRecordedTake {
  const AndroidRecordedTake({
    required this.path,
    required this.bytes,
    required this.durationMillis,
    required this.sampleRate,
    required this.channels,
    required this.bitsPerSample,
    required this.truncated,
    required this.finalizedBy,
  });

  final String path;
  final int bytes;
  final int durationMillis;
  final int sampleRate;
  final int channels;
  final int bitsPerSample;
  final bool truncated;
  final String finalizedBy;
}

VoxstenException _invalidRecordReply(String message) =>
    VoxstenException(code: 'record_reply_invalid', message: message);

Map<Object?, Object?> _recordMap(Object? raw, String method) {
  if (raw is! Map) {
    throw _invalidRecordReply('voxsten/record.$method did not answer a map');
  }
  return raw;
}

int _recordInt(Map<Object?, Object?> raw, String key) {
  final value = raw[key];
  if (value is! int || value < 0) {
    throw _invalidRecordReply('voxsten/record returned an invalid $key');
  }
  return value;
}

bool _hasTraversalSegment(String path) =>
    path.split('/').contains('..') || path.split('/').contains('.');

/// Whether [path] is an absolute POSIX path usable inside the Android sandbox.
///
/// Android paths are POSIX paths, so this is deliberately independent of the
/// host platform: a Windows test runner must apply the same rule the device
/// does. Root, relative, dot-segment and NUL-containing paths are rejected.
bool isAndroidPrivateAbsolutePath(String path) {
  if (path.isEmpty || !path.startsWith('/') || path == '/') return false;
  if (path.contains('\u0000')) return false;
  return !_hasTraversalSegment(path);
}

/// Storage locations owned by the Android host process.
///
/// Both are absolute, already normalised and already created by the native
/// host. [filesDir] is the durable profile base; [cacheDir] is evictable and
/// must not hold anything the library needs across launches.
class VoxstenAndroidPaths {
  const VoxstenAndroidPaths({required this.filesDir, required this.cacheDir});

  final String filesDir;
  final String cacheDir;
}

/// Selects the durable profile base for the Android native library.
String resolveAndroidProfileBase(VoxstenAndroidPaths paths) => paths.filesDir;

/// Typed bridge over the Android host channels.
///
/// The host channel is the only source of the app sandbox location: Dart must
/// not guess `/data/data/<package>` or reuse any desktop profile directory.
/// Picker methods answer with absolute paths of app-private copies only.
class VoxstenAndroidHost implements VoxstenMicrophoneRecorder {
  VoxstenAndroidHost({
    MethodChannel? hostChannel,
    MethodChannel? pickerChannel,
    MethodChannel? recordChannel,
  }) : _hostChannel = hostChannel ?? const MethodChannel(kVoxstenHostChannel),
       _pickerChannel =
           pickerChannel ?? const MethodChannel(kVoxstenPickerChannel),
       _recordChannel =
           recordChannel ?? const MethodChannel(kVoxstenRecordChannel);

  final MethodChannel _hostChannel;
  final MethodChannel _pickerChannel;
  final MethodChannel _recordChannel;

  /// Fetches `{filesDir, cacheDir}` from `voxsten/host.getPaths`.
  Future<VoxstenAndroidPaths> getPaths() async {
    final raw = await _invoke(
      _hostChannel,
      'getPaths',
      'host_channel_unavailable',
    );
    if (raw is! Map) {
      throw _invalid(
        'paths_invalid',
        'voxsten/host.getPaths did not answer a map',
      );
    }
    final filesDir = raw['filesDir'];
    final cacheDir = raw['cacheDir'];
    if (filesDir is! String ||
        cacheDir is! String ||
        !isAndroidPrivateAbsolutePath(filesDir) ||
        !isAndroidPrivateAbsolutePath(cacheDir)) {
      throw _invalid(
        'paths_invalid',
        'voxsten/host.getPaths returned non-private directories',
      );
    }
    return VoxstenAndroidPaths(filesDir: filesDir, cacheDir: cacheDir);
  }

  /// Waits for the APK's bundled Essential seed to finish staging.
  ///
  /// The host answers a map whose `status` is `present`, `installed`, or
  /// `absent`. No download is started here. Native failures retain
  /// `essential_assets_failed`, and each call reaches the host so a failed
  /// staging attempt can be retried.
  Future<String> prepareEssentialAssets() async {
    final raw = await _invoke(
      _hostChannel,
      'prepareEssentialAssets',
      'host_channel_unavailable',
    );
    if (raw is! Map) {
      throw _invalid(
        'essential_assets_invalid',
        'voxsten/host.prepareEssentialAssets did not answer a map',
      );
    }
    final status = raw['status'];
    if (status is! String ||
        !const <String>{'present', 'installed', 'absent'}.contains(status)) {
      throw _invalid(
        'essential_assets_invalid',
        'voxsten/host.prepareEssentialAssets returned an unknown status',
      );
    }
    return status;
  }

  /// Opens the SAF picker and imports the chosen items into app-private
  /// storage. Cancelling answers with an empty list.
  Future<List<String>> pickAudio() async {
    final raw = await _invoke(
      _pickerChannel,
      'pickAudio',
      'picker_channel_unavailable',
    );
    return _parseAbsoluteList(raw, 'picker_path_invalid');
  }

  /// Drains audio received through `ACTION_SEND` into app-private storage.
  ///
  /// Exposed for an explicit caller; startup never drains automatically, so a
  /// share can never enqueue a transcription without a user action.
  Future<List<String>> drainSharedAudio() async {
    final raw = await _invoke(
      _pickerChannel,
      'drainSharedAudio',
      'picker_channel_unavailable',
    );
    return _parseAbsoluteList(raw, 'shared_audio_path_invalid');
  }

  @override
  Future<AndroidRecordingFormat> startRecording() async {
    final raw = await _invoke(
      _recordChannel,
      'start',
      'record_channel_unavailable',
    );
    final map = _recordMap(raw, 'start');
    final format = AndroidRecordingFormat(
      sampleRate: _recordInt(map, 'sampleRate'),
      channels: _recordInt(map, 'channels'),
      bitsPerSample: _recordInt(map, 'bitsPerSample'),
      maxDurationMillis: _recordInt(map, 'maxDurationMillis'),
    );
    if (format.sampleRate != 16000 ||
        format.channels != 1 ||
        format.bitsPerSample != 16 ||
        format.maxDurationMillis <= 0) {
      throw _invalidRecordReply(
        'voxsten/record.start returned an unsupported format',
      );
    }
    return format;
  }

  @override
  Future<AndroidRecordedTake> stopRecording() async {
    final raw = await _invoke(
      _recordChannel,
      'stop',
      'record_channel_unavailable',
    );
    final map = _recordMap(raw, 'stop');
    final path = map['path'];
    final truncated = map['truncated'];
    final finalizedBy = map['finalizedBy'];
    if (path is! String ||
        !isAndroidPrivateAbsolutePath(path) ||
        !path.toLowerCase().endsWith('.wav') ||
        truncated is! bool ||
        finalizedBy is! String ||
        !const <String>{'user', 'lifecycle', 'limit'}.contains(finalizedBy)) {
      throw _invalidRecordReply(
        'voxsten/record.stop returned an invalid WAV result',
      );
    }
    final take = AndroidRecordedTake(
      path: path,
      bytes: _recordInt(map, 'bytes'),
      durationMillis: _recordInt(map, 'durationMillis'),
      sampleRate: _recordInt(map, 'sampleRate'),
      channels: _recordInt(map, 'channels'),
      bitsPerSample: _recordInt(map, 'bitsPerSample'),
      truncated: truncated,
      finalizedBy: finalizedBy,
    );
    // Native reports PCM payload bytes, not the 44-byte RIFF header plus data.
    if (take.bytes <= 0 ||
        take.sampleRate != 16000 ||
        take.channels != 1 ||
        take.bitsPerSample != 16) {
      throw _invalidRecordReply(
        'voxsten/record.stop returned an invalid WAV format or size',
      );
    }
    return take;
  }

  @override
  Future<bool> cancelRecording() async {
    final raw = await _invoke(
      _recordChannel,
      'cancel',
      'record_channel_unavailable',
    );
    if (raw != true) {
      throw _invalidRecordReply('voxsten/record.cancel did not confirm');
    }
    return true;
  }

  Future<Object?> _invoke(
    MethodChannel channel,
    String method,
    String unavailableCode,
  ) async {
    try {
      return await channel.invokeMethod<Object?>(method);
    } on PlatformException catch (error) {
      throw VoxstenException(
        code: error.code.isEmpty ? unavailableCode : error.code,
        message: error.message ?? 'Android host reported $method failed',
        diagnostics: error.details?.toString(),
      );
    } on MissingPluginException {
      throw VoxstenException(
        code: unavailableCode,
        message: 'Android host channel ${channel.name} is not registered',
      );
    }
  }

  List<String> _parseAbsoluteList(Object? raw, String invalidCode) {
    if (raw is! List) {
      throw _invalid(invalidCode, 'Picker answered a non-list payload');
    }
    final paths = <String>[];
    for (final item in raw) {
      if (item is! String || !isAndroidPrivateAbsolutePath(item)) {
        throw _invalid(
          invalidCode,
          'Picker answered a non-absolute or traversing path',
        );
      }
      paths.add(item);
    }
    return List<String>.unmodifiable(paths);
  }

  VoxstenException _invalid(String code, String message) =>
      VoxstenException(code: code, message: message);
}
