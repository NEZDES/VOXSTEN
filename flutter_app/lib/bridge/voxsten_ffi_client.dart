import 'dart:async';
import 'dart:convert';
import 'dart:ffi';

import 'package:ffi/ffi.dart';

import 'voxsten_api.dart';
import 'voxsten_launch.dart';
import 'voxsten_models.dart';

/// Android SONAME of the Rust bridge packaged into the APK's jniLibs.
const String kAndroidLibrarySoname = 'libgigaam_desktop_lib.so';

typedef _AbiVersionNative = Uint32 Function();
typedef _AbiVersionDart = int Function();

typedef _ServiceCreateNative =
    Pointer<Void> Function(
      IntPtr mainHwnd,
      Pointer<NativeFunction<Void Function(Pointer<Utf8>)>> eventCb,
      Pointer<Pointer<Utf8>> errorOut,
    );
typedef _ServiceCreateDart =
    Pointer<Void> Function(
      int mainHwnd,
      Pointer<NativeFunction<Void Function(Pointer<Utf8>)>> eventCb,
      Pointer<Pointer<Utf8>> errorOut,
    );

/// Android C ABI v1: `voxsten_service_create_android`.
///
/// The Android entry point has no window handle; it receives the app-private
/// files directory that becomes the isolated profile base.
typedef _ServiceCreateAndroidNative =
    Pointer<Void> Function(
      Pointer<Utf8> filesDir,
      Pointer<NativeFunction<Void Function(Pointer<Utf8>)>> eventCb,
      Pointer<Pointer<Utf8>> errorOut,
    );
typedef _ServiceCreateAndroidDart =
    Pointer<Void> Function(
      Pointer<Utf8> filesDir,
      Pointer<NativeFunction<Void Function(Pointer<Utf8>)>> eventCb,
      Pointer<Pointer<Utf8>> errorOut,
    );

typedef _ServiceCallAsyncNative =
    Int32 Function(
      Pointer<Void> handle,
      Uint64 callId,
      Pointer<Utf8> method,
      Pointer<Utf8> paramsJson,
      Pointer<NativeFunction<Void Function(Pointer<Utf8>)>> completionCb,
    );
typedef _ServiceCallAsyncDart =
    int Function(
      Pointer<Void> handle,
      int callId,
      Pointer<Utf8> method,
      Pointer<Utf8> paramsJson,
      Pointer<NativeFunction<Void Function(Pointer<Utf8>)>> completionCb,
    );

typedef _ServiceCallSyncNative =
    Pointer<Utf8> Function(
      Pointer<Void> handle,
      Pointer<Utf8> method,
      Pointer<Utf8> paramsJson,
    );
typedef _ServiceCallSyncDart =
    Pointer<Utf8> Function(
      Pointer<Void> handle,
      Pointer<Utf8> method,
      Pointer<Utf8> paramsJson,
    );

typedef _StringFreeNative = Void Function(Pointer<Utf8> ptr);
typedef _StringFreeDart = void Function(Pointer<Utf8> ptr);

typedef _ServiceDestroyNative = Void Function(Pointer<Void> handle);
typedef _ServiceDestroyDart = void Function(Pointer<Void> handle);

/// Platform entry point after its Windows/Android arguments are bound.
typedef _BoundServiceCreateDart =
    Pointer<Void> Function(
      Pointer<NativeFunction<Void Function(Pointer<Utf8>)>> eventCb,
      Pointer<Pointer<Utf8>> errorOut,
    );

/// ABI v1 symbols shared by the Windows and Android entry points.
typedef _AbiSymbols = ({
  _ServiceCallAsyncDart callAsync,
  _ServiceCallSyncDart callSync,
  _StringFreeDart stringFree,
  _ServiceDestroyDart destroy,
});

/// Production Dart `ffi` client backed by `gigaam_desktop_lib.dll` (C ABI v1).
///
/// Async methods dispatch onto Rust's Tokio worker pool and complete via
/// `NativeCallable.listener`, keeping the Dart UI isolate non-blocking.
class VoxstenFfiClient implements VoxstenBackend {
  VoxstenFfiClient._({
    required DynamicLibrary library,
    required _BoundServiceCreateDart serviceCreate,
    required _ServiceCallAsyncDart serviceCallAsync,
    required _ServiceCallSyncDart serviceCallSync,
    required _StringFreeDart stringFree,
    required _ServiceDestroyDart serviceDestroy,
    Future<List<String>> Function()? pickAudio,
  }) : _serviceCallAsync = serviceCallAsync,
       _serviceCallSync = serviceCallSync,
       _stringFree = stringFree,
       _serviceDestroy = serviceDestroy,
       _pickAudio = pickAudio {
    _eventCallable = NativeCallable<Void Function(Pointer<Utf8>)>.listener(
      _onEvent,
    );
    _completionCallable = NativeCallable<Void Function(Pointer<Utf8>)>.listener(
      _onAsyncCompletion,
    );

    final errorOut = calloc<Pointer<Utf8>>();
    errorOut.value = nullptr;
    try {
      _handle = serviceCreate(_eventCallable.nativeFunction, errorOut);
      if (_handle == nullptr) {
        final errPtr = errorOut.value;
        var msg = 'Failed to initialize VØXSTEN native service';
        if (errPtr != nullptr) {
          try {
            msg = errPtr.toDartString();
          } finally {
            _stringFree(errPtr);
          }
        }
        _eventCallable.close();
        _completionCallable.close();
        throw VoxstenException(code: 'service_init_failed', message: msg);
      }
    } finally {
      calloc.free(errorOut);
    }
    // Keep reference to library so it isn't GC-collected unexpectedly.
    _library = library;
  }

  static const int expectedAbiVersion = 1;

  /// Android SONAME of the Rust bridge packaged into the APK's jniLibs.
  static const String androidSoname = kAndroidLibrarySoname;

  /// Windows C ABI v1 create entrypoints.
  ///
  /// The preview entrypoint refuses to open the live profile; the production
  /// entrypoint opens the machine continuity profile explicitly. The binding
  /// used is chosen by the build-time launch mode reported by the runner, never
  /// by which of the two symbols the library happens to export.
  static const String previewCreateSymbol = 'voxsten_service_create';
  static const String productionCreateSymbol =
      'voxsten_service_create_windows';

  /// The one create entrypoint bound for [mode]. There is no fallback.
  static String createSymbolFor(VoxstenLaunchMode mode) =>
      mode.isProduction ? productionCreateSymbol : previewCreateSymbol;

  /// Opens `gigaam_desktop_lib.dll` for the Windows desktop host.
  ///
  /// [launchMode] comes from the runner's build-time mode over the
  /// `voxsten/launch` channel; it defaults to the isolated preview mode so a
  /// caller that does not state a mode can never open the live profile.
  factory VoxstenFfiClient.open({
    String libraryPath = 'gigaam_desktop_lib.dll',
    int mainHwnd = 0,
    VoxstenLaunchMode launchMode = VoxstenLaunchMode.preview,
  }) {
    final lib = _openCheckedLibrary(libraryPath);
    final createSymbol = createSymbolFor(launchMode);
    final _ServiceCreateDart create;
    try {
      create = lib.lookupFunction<_ServiceCreateNative, _ServiceCreateDart>(
        createSymbol,
      );
    } on ArgumentError catch (error) {
      throw VoxstenException(
        code: 'native_symbol_missing',
        message: 'Native bridge is missing $createSymbol: $error',
      );
    }
    final symbols = _bindCommonSymbols(lib);

    return VoxstenFfiClient._(
      library: lib,
      serviceCreate: (eventCb, errorOut) =>
          create(mainHwnd, eventCb, errorOut),
      serviceCallAsync: symbols.callAsync,
      serviceCallSync: symbols.callSync,
      stringFree: symbols.stringFree,
      serviceDestroy: symbols.destroy,
    );
  }

  /// Opens the in-APK Rust bridge through the Android ABI v1 entry point.
  ///
  /// [privateBasePath] must be the absolute `filesDir` reported by
  /// `voxsten/host.getPaths`. It is passed as `files_dir` to
  /// `voxsten_service_create_android`, so the service resolves an isolated
  /// profile under app-private storage and never a desktop profile.
  factory VoxstenFfiClient.openAndroid({
    required String privateBasePath,
    String soname = kAndroidLibrarySoname,
    Future<List<String>> Function()? pickAudio,
  }) {
    _requireAndroidPrivateBase(privateBasePath);
    final lib = _openCheckedLibrary(soname);
    final _ServiceCreateAndroidDart create;
    try {
      create = lib.lookupFunction<
        _ServiceCreateAndroidNative,
        _ServiceCreateAndroidDart
      >('voxsten_service_create_android');
    } on ArgumentError catch (error) {
      throw VoxstenException(
        code: 'native_symbol_missing',
        message:
            'Native bridge is missing voxsten_service_create_android: $error',
      );
    }
    final symbols = _bindCommonSymbols(lib);

    return VoxstenFfiClient._(
      library: lib,
      serviceCreate: (eventCb, errorOut) {
        // The C ABI copies files_dir synchronously; free our UTF-8 copy now.
        final base = privateBasePath.toNativeUtf8();
        try {
          return create(base, eventCb, errorOut);
        } finally {
          calloc.free(base);
        }
      },
      serviceCallAsync: symbols.callAsync,
      serviceCallSync: symbols.callSync,
      stringFree: symbols.stringFree,
      serviceDestroy: symbols.destroy,
      pickAudio: pickAudio,
    );
  }

  static DynamicLibrary _openCheckedLibrary(String libraryPath) {
    final DynamicLibrary lib;
    try {
      lib = DynamicLibrary.open(libraryPath);
    } on ArgumentError catch (error) {
      throw VoxstenException(
        code: 'native_library_load_failed',
        message: 'Could not load native bridge $libraryPath: $error',
      );
    }
    final _AbiVersionDart abiFn;
    try {
      abiFn = lib.lookupFunction<_AbiVersionNative, _AbiVersionDart>(
        'voxsten_abi_version',
      );
    } on ArgumentError catch (error) {
      throw VoxstenException(
        code: 'native_symbol_missing',
        message: 'Native bridge is missing voxsten_abi_version: $error',
      );
    }
    final version = abiFn();
    if (version != expectedAbiVersion) {
      throw VoxstenException(
        code: 'abi_version_mismatch',
        message:
            'Incompatible native ABI version $version (expected $expectedAbiVersion)',
      );
    }
    return lib;
  }

  static _AbiSymbols _bindCommonSymbols(DynamicLibrary lib) {
    try {
      return (
        callAsync: lib
            .lookupFunction<_ServiceCallAsyncNative, _ServiceCallAsyncDart>(
              'voxsten_service_call_async',
            ),
        callSync: lib
            .lookupFunction<_ServiceCallSyncNative, _ServiceCallSyncDart>(
              'voxsten_service_call_sync',
            ),
        stringFree: lib.lookupFunction<_StringFreeNative, _StringFreeDart>(
          'voxsten_string_free',
        ),
        destroy: lib
            .lookupFunction<_ServiceDestroyNative, _ServiceDestroyDart>(
              'voxsten_service_destroy',
            ),
      );
    } on ArgumentError catch (error) {
      throw VoxstenException(
        code: 'native_symbol_missing',
        message: 'Native bridge is missing ABI v1 symbols: $error',
      );
    }
  }

  static void _requireAndroidPrivateBase(String base) {
    final segments = base.split('/');
    if (base.isEmpty ||
        !base.startsWith('/') ||
        base == '/' ||
        base.contains('\u0000') ||
        segments.contains('..') ||
        segments.contains('.')) {
      throw const VoxstenException(
        code: 'android_profile_rejected',
        message:
            'Android profile base must be an absolute app-private directory',
      );
    }
  }

  // ignore: unused_field
  late final DynamicLibrary _library;
  final _ServiceCallAsyncDart _serviceCallAsync;
  // ignore: unused_field
  final _ServiceCallSyncDart _serviceCallSync;
  final _StringFreeDart _stringFree;
  final _ServiceDestroyDart _serviceDestroy;

  /// Android picker seam: `voxsten/picker.pickAudio` replaces the desktop
  /// native dialog call, so shared/SAF imports reach the controller unchanged.
  final Future<List<String>> Function()? _pickAudio;

  late final NativeCallable<Void Function(Pointer<Utf8>)> _eventCallable;
  late final NativeCallable<Void Function(Pointer<Utf8>)> _completionCallable;

  Pointer<Void> _handle = nullptr;
  bool _disposed = false;
  int _nextCallId = 1;
  int? _lastSeq;
  final Map<int, Completer<dynamic>> _pending = {};
  final StreamController<VoxstenEvent> _eventController =
      StreamController<VoxstenEvent>.broadcast();

  @override
  Stream<VoxstenEvent> get events => _eventController.stream;

  void _onEvent(Pointer<Utf8> ptr) {
    if (ptr == nullptr) return;
    try {
      if (_disposed || _eventController.isClosed) return;
      final raw = ptr.toDartString();
      final decoded = jsonDecode(raw) as Map<String, dynamic>;
      final ev = VoxstenEvent.fromJson(decoded);
      if (_lastSeq != null && ev.seq != _lastSeq! + 1) {
        _eventController.add(
          VoxstenEvent(
            seq: ev.seq,
            event: 'bridge-sequence-gap',
            payload: <String, dynamic>{
              'expected': _lastSeq! + 1,
              'actual': ev.seq,
            },
          ),
        );
      }
      _lastSeq = ev.seq;
      _eventController.add(ev);
    } catch (_) {
      // Ignore malformed event payloads rather than crashing the listener.
    } finally {
      _stringFree(ptr);
    }
  }

  void _onAsyncCompletion(Pointer<Utf8> ptr) {
    if (ptr == nullptr) return;
    try {
      final raw = ptr.toDartString();
      final decoded = jsonDecode(raw) as Map<String, dynamic>;
      final callId = (decoded['id'] as num?)?.toInt();
      if (callId == null) return;
      final completer = _pending.remove(callId);
      if (completer == null || completer.isCompleted) return;
      if (decoded['ok'] == true) {
        completer.complete(decoded['result']);
      } else {
        final err = decoded['error'] as Map<String, dynamic>? ?? const {};
        completer.completeError(
          VoxstenException(
            code: err['code'] as String? ?? 'internal_error',
            message: err['message'] as String? ?? 'Unknown backend error',
            diagnostics: err['diagnostics'] as String?,
          ),
        );
      }
    } catch (e) {
      // Nothing more we can route without an id.
    } finally {
      _stringFree(ptr);
    }
  }

  Future<dynamic> _call(
    String method, [
    Map<String, dynamic> params = const <String, dynamic>{},
  ]) {
    if (_disposed || _handle == nullptr) {
      return Future<dynamic>.error(
        const VoxstenException(
          code: 'disposed',
          message: 'VoxstenFfiClient is disposed',
        ),
      );
    }
    final callId = _nextCallId++;
    final completer = Completer<dynamic>();
    _pending[callId] = completer;

    final methodPtr = method.toNativeUtf8();
    final paramsPtr = jsonEncode(params).toNativeUtf8();
    try {
      final rc = _serviceCallAsync(
        _handle,
        callId,
        methodPtr,
        paramsPtr,
        _completionCallable.nativeFunction,
      );
      if (rc != 0) {
        _pending.remove(callId);
        completer.completeError(
          VoxstenException(
            code: 'ffi_dispatch_failed',
            message: 'Native dispatch failed for $method (rc=$rc)',
          ),
        );
      }
    } finally {
      calloc.free(methodPtr);
      calloc.free(paramsPtr);
    }
    return completer.future;
  }

  /// Optional synchronous FFI invocation helper (not used by async methods so
  /// the UI isolate never blocks). Frees the returned C string in `finally`.
  dynamic callSync(
    String method, [
    Map<String, dynamic> params = const <String, dynamic>{},
  ]) {
    if (_disposed || _handle == nullptr) {
      throw const VoxstenException(
        code: 'disposed',
        message: 'VoxstenFfiClient is disposed',
      );
    }
    final methodPtr = method.toNativeUtf8();
    final paramsPtr = jsonEncode(params).toNativeUtf8();
    Pointer<Utf8> resPtr = nullptr;
    try {
      resPtr = _serviceCallSync(_handle, methodPtr, paramsPtr);
      if (resPtr == nullptr) {
        throw VoxstenException(
          code: 'null_ffi_result',
          message: 'Null response from $method',
        );
      }
      final decoded = jsonDecode(resPtr.toDartString()) as Map<String, dynamic>;
      if (decoded['ok'] == true) {
        return decoded['result'];
      }
      final err = decoded['error'] as Map<String, dynamic>? ?? const {};
      throw VoxstenException(
        code: err['code'] as String? ?? 'internal_error',
        message: err['message'] as String? ?? 'Unknown backend error',
        diagnostics: err['diagnostics'] as String?,
      );
    } finally {
      if (resPtr != nullptr) {
        _stringFree(resPtr);
      }
      calloc.free(methodPtr);
      calloc.free(paramsPtr);
    }
  }

  @override
  Future<void> dispose() async {
    if (_disposed) return;
    _disposed = true;
    for (final completer in _pending.values) {
      if (!completer.isCompleted) {
        completer.completeError(
          const VoxstenException(
            code: 'disposed',
            message: 'Backend disposed before call completed',
          ),
        );
      }
    }
    _pending.clear();

    if (_handle != nullptr) {
      _serviceDestroy(_handle);
      _handle = nullptr;
    }
    _eventCallable.close();
    _completionCallable.close();
    await _eventController.close();
  }

  // ---- Bootstrap / Paths / Preferences ----

  @override
  Future<AppPathsInfo> getAppPaths() async {
    final json = await _call('get_app_paths') as Map<String, dynamic>;
    return AppPathsInfo.fromJson(json);
  }

  @override
  Future<UiPreferences> getUiPreferences() async {
    final json = await _call('get_ui_preferences') as Map<String, dynamic>;
    return UiPreferences.fromJson(json);
  }

  @override
  Future<UiPreferences> saveUiPreferences(UiPreferences prefs) async {
    final json =
        await _call('save_ui_preferences', {'prefs': prefs.toJson()})
            as Map<String, dynamic>;
    return UiPreferences.fromJson(json);
  }

  // ---- History / Queue / Folders ----

  @override
  Future<List<Transcription>> enqueueFiles(List<String> paths) async {
    final list =
        await _call('enqueue_files', {'paths': paths}) as List<dynamic>;
    return list
        .whereType<Map<String, dynamic>>()
        .map(Transcription.fromJson)
        .toList();
  }

  @override
  Future<void> startTranscription(String id) async {
    await _call('start_transcription', {'id': id});
  }

  @override
  Future<List<Transcription>> listQueue() async {
    final list = await _call('list_queue') as List<dynamic>;
    return list
        .whereType<Map<String, dynamic>>()
        .map(Transcription.fromJson)
        .toList();
  }

  @override
  Future<List<Transcription>> listHistory() async {
    final list = await _call('list_history') as List<dynamic>;
    return list
        .whereType<Map<String, dynamic>>()
        .map(Transcription.fromJson)
        .toList();
  }

  @override
  Future<List<Transcription>> searchHistory(String query) async {
    final list =
        await _call('search_history', {'query': query}) as List<dynamic>;
    return list
        .whereType<Map<String, dynamic>>()
        .map(Transcription.fromJson)
        .toList();
  }

  @override
  Future<List<TranscriptSegment>> getSegments(String id) async {
    final list = await _call('get_segments', {'id': id}) as List<dynamic>;
    return list
        .whereType<Map<String, dynamic>>()
        .map(TranscriptSegment.fromJson)
        .toList();
  }

  @override
  Future<void> cancelTranscription(String id) async {
    await _call('cancel_transcription', {'id': id});
  }

  @override
  Future<void> retryTranscription(String id) async {
    await _call('retry_transcription', {'id': id});
  }

  @override
  Future<void> removeQueueItem(String id) async {
    await _call('remove_queue_item', {'id': id});
  }

  @override
  Future<void> deleteHistory(String id) async {
    await _call('delete_history', {'id': id});
  }

  @override
  Future<List<OrganizationNode>> loadOrganization() async {
    final list = await _call('load_organization') as List<dynamic>;
    return list
        .whereType<Map<String, dynamic>>()
        .map(OrganizationNode.fromJson)
        .toList();
  }

  @override
  Future<void> saveOrganization({
    required List<OrganizationNode> nodes,
    required List<OrganizationNode> previous,
  }) async {
    await _call('save_organization', {
      'nodes': nodes.map((n) => n.toJson()).toList(),
      'previous': previous.map((n) => n.toJson()).toList(),
    });
  }

  // ---- Live capture & shell controls ----

  @override
  Future<List<String>> listMicrophones() async {
    final list = await _call('list_microphones') as List<dynamic>;
    return list.whereType<String>().toList();
  }

  @override
  Future<bool> supportsApplicationCapture() async {
    return await _call('supports_application_capture') as bool;
  }

  @override
  Future<List<CaptureApp>> listCaptureApps() async {
    final list = await _call('list_capture_apps') as List<dynamic>;
    return list
        .whereType<Map<String, dynamic>>()
        .map(CaptureApp.fromJson)
        .toList();
  }

  @override
  Future<LiveStatus> startLive({
    required LiveSource source,
    CaptureIdentity? application,
    required String microphone,
    ArchiveFormat? archiveFormat,
    String? liveName,
    required double micGain,
  }) async {
    final json =
        await _call('start_live', {
              'source': source.wire,
              'application': application?.toJson(),
              'microphone': microphone,
              'archive_format': archiveFormat?.wire,
              'live_name': liveName,
              'mic_gain': micGain,
            })
            as Map<String, dynamic>;
    return LiveStatus.fromJson(json);
  }

  @override
  Future<LiveStatus?> liveStatus() async {
    final res = await _call('live_status');
    if (res == null) return null;
    return LiveStatus.fromJson(res as Map<String, dynamic>);
  }

  @override
  Future<void> pauseLive() async {
    await _call('pause_live');
  }

  @override
  Future<void> resumeLive() async {
    await _call('resume_live');
  }

  @override
  Future<void> setMicGain(double micGain) async {
    await _call('set_mic_gain', {'mic_gain': micGain});
  }

  @override
  Future<List<String>> stopLive() async {
    final list = await _call('stop_live') as List<dynamic>;
    return list.whereType<String>().toList();
  }

  @override
  Future<bool> liveFinalizing() async {
    return await _call('live_finalizing') as bool;
  }

  @override
  Future<RecordShortcutStatus> recordShortcutStatus() async {
    final json = await _call('record_shortcut_status') as Map<String, dynamic>;
    return RecordShortcutStatus.fromJson(json);
  }

  @override
  Future<RecordShortcutStatus> recordShortcutSet({
    required bool enabled,
    String? accelerator,
  }) async {
    final json =
        await _call('record_shortcut_set', {
              'enabled': enabled,
              'accelerator': accelerator,
            })
            as Map<String, dynamic>;
    return RecordShortcutStatus.fromJson(json);
  }

  @override
  Future<void> showMainWindow() async {
    await _call('show_main_window');
  }

  // ---- Transcript editing, audio playback, diarization & export ----

  @override
  Future<List<String>> sessionAudioFiles(String id) async {
    final list =
        await _call('session_audio_files', {'id': id}) as List<dynamic>;
    return list.whereType<String>().toList();
  }

  @override
  Future<String> mixedSessionAudio(String id) async {
    return await _call('mixed_session_audio', {'id': id}) as String;
  }

  @override
  Future<void> updateSegmentText({
    required String transcriptionId,
    required int index,
    required String text,
  }) async {
    await _call('update_segment_text', {
      'transcription_id': transcriptionId,
      'index': index,
      'text': text,
    });
  }

  @override
  Future<void> updateSegmentGroup({
    required String transcriptionId,
    required List<(int, String)> segments,
    required String text,
  }) async {
    await _call('update_segment_group', {
      'transcription_id': transcriptionId,
      'segments': segments.map((s) => [s.$1, s.$2]).toList(),
      'text': text,
    });
  }

  @override
  Future<void> renameTranscription({
    required String id,
    required String name,
  }) async {
    await _call('rename_transcription', {'id': id, 'name': name});
  }

  @override
  Future<void> clearTranscript(String id) async {
    await _call('clear_transcript', {'id': id});
  }

  @override
  Future<void> renameSpeaker({
    required String transcriptionId,
    required SourceTrack track,
    String? oldName,
    required String newName,
  }) async {
    await _call('rename_speaker', {
      'transcription_id': transcriptionId,
      'track': track.wire,
      'old': oldName,
      'name': newName,
    });
  }

  @override
  Future<void> diarizeRecording({
    required String id,
    required String modelPath,
    int? speakerCount,
  }) async {
    await _call('diarize_recording', {
      'id': id,
      'model_path': modelPath,
      'speaker_count': speakerCount,
    });
  }

  @override
  Future<String?> installedDiarizationModel() async {
    return await _call('installed_diarization_model') as String?;
  }

  @override
  Future<String> downloadDiarizationModel() async {
    return await _call('download_diarization_model') as String;
  }

  @override
  Future<bool> getPhraseRecognition() async {
    return await _call('get_phrase_recognition') as bool;
  }

  @override
  Future<void> setPhraseRecognition(bool enabled) async {
    await _call('set_phrase_recognition', {'enabled': enabled});
  }

  @override
  Future<String> exportTranscription({
    required String id,
    required String format,
  }) async {
    return await _call('export_transcription', {'id': id, 'format': format})
        as String;
  }

  @override
  Future<void> saveExport({
    required String id,
    required String format,
    required String path,
  }) async {
    await _call('save_export', {'id': id, 'format': format, 'path': path});
  }

  @override
  Future<void> copyToClipboard(String text) async {
    await _call('copy_to_clipboard', {'text': text});
  }

  // ---- Native audio playback (WASAPI render) ----

  @override
  Future<PlaybackStatus> playbackOpen(String path) async {
    final json =
        await _call('playback_open', {'path': path}) as Map<String, dynamic>;
    return PlaybackStatus.fromJson(json);
  }

  @override
  Future<PlaybackStatus> playbackPlay() async {
    final json = await _call('playback_play') as Map<String, dynamic>;
    return PlaybackStatus.fromJson(json);
  }

  @override
  Future<PlaybackStatus> playbackPause() async {
    final json = await _call('playback_pause') as Map<String, dynamic>;
    return PlaybackStatus.fromJson(json);
  }

  @override
  Future<PlaybackStatus> playbackSeek(double seconds) async {
    final json =
        await _call('playback_seek', {'seconds': seconds})
            as Map<String, dynamic>;
    return PlaybackStatus.fromJson(json);
  }

  @override
  Future<PlaybackStatus> playbackStop() async {
    final json = await _call('playback_stop') as Map<String, dynamic>;
    return PlaybackStatus.fromJson(json);
  }

  @override
  Future<PlaybackStatus> playbackStatus() async {
    final json = await _call('playback_status') as Map<String, dynamic>;
    return PlaybackStatus.fromJson(json);
  }

  // ---- Models & Device / GPU / Sidecar / Telemetry ----

  @override
  Future<ModelStatus> modelStatus() async {
    final json = await _call('model_status') as Map<String, dynamic>;
    return ModelStatus.fromJson(json);
  }

  @override
  Future<AsrModelCatalog> listAsrModels() async {
    final json = await _call('list_asr_models') as Map<String, dynamic>;
    return AsrModelCatalog.fromJson(json);
  }

  @override
  Future<void> selectAsrModel(String variant) async {
    await _call('select_asr_model', {'variant': variant});
  }

  @override
  Future<void> downloadModel({String? variant}) async {
    await _call('download_model', {'variant': variant});
  }

  @override
  Future<void> cancelModelDownload() async {
    await _call('cancel_model_download');
  }

  @override
  Future<String> modelDirectory() async {
    return await _call('model_directory') as String;
  }

  @override
  Future<GpuStatusReport> gpuStatus() async {
    final json = await _call('gpu_status') as Map<String, dynamic>;
    return GpuStatusReport.fromJson(json);
  }

  @override
  Future<DeviceConfig> getDeviceConfig() async {
    final json = await _call('get_device_config') as Map<String, dynamic>;
    return DeviceConfig.fromJson(json);
  }

  @override
  Future<DeviceConfig> setDeviceConfig(DeviceConfig config) async {
    final json =
        await _call('set_device_config', {'config': config.toJson()})
            as Map<String, dynamic>;
    return DeviceConfig.fromJson(json);
  }

  @override
  Future<CudaRuntimeInstallResult> installCudaRuntime() async {
    final json = await _call('install_cuda_runtime') as Map<String, dynamic>;
    return CudaRuntimeInstallResult.fromJson(json);
  }

  @override
  Future<void> unloadAsrModel() async {
    await _call('unload_asr_model');
  }

  @override
  Future<AsrRunTelemetry?> getTranscriptionTelemetry(String id) async {
    final res = await _call('get_transcription_telemetry', {'id': id});
    if (res == null) return null;
    return AsrRunTelemetry.fromJson(res as Map<String, dynamic>);
  }

  @override
  Future<SidecarStatus> getSidecarStatus() async {
    final json = await _call('get_sidecar_status') as Map<String, dynamic>;
    return SidecarStatus.fromJson(json);
  }

  @override
  Future<SidecarStatus> installAsrSidecar() async {
    final json = await _call('install_asr_sidecar') as Map<String, dynamic>;
    return SidecarStatus.fromJson(json);
  }

  // ---- Compare ----

  @override
  Future<CompareReport?> loadAsrComparison(String id) async {
    final res = await _call('load_asr_comparison', {'id': id});
    if (res == null) return null;
    return CompareReport.fromJson(res as Map<String, dynamic>);
  }

  @override
  Future<CompareReport> compareAsrModels({
    required String id,
    required List<String> variants,
    String? referenceText,
  }) async {
    final json =
        await _call('compare_asr_models', {
              'id': id,
              'variants': variants,
              'reference_text': referenceText,
            })
            as Map<String, dynamic>;
    return CompareReport.fromJson(json);
  }

  @override
  Future<void> cancelAsrComparison(String id) async {
    await _call('cancel_asr_comparison', {'id': id});
  }

  // ---- Profiles, Workstation settings & External STT ----

  @override
  Future<List<WorkstationProfile>> listProfiles() async {
    final list = await _call('list_profiles') as List<dynamic>;
    return list
        .whereType<Map<String, dynamic>>()
        .map(WorkstationProfile.fromJson)
        .toList();
  }

  @override
  Future<WorkstationSettings> getWorkstationSettings() async {
    final json =
        await _call('get_workstation_settings') as Map<String, dynamic>;
    return WorkstationSettings.fromJson(json);
  }

  @override
  Future<WorkstationSettings> saveWorkstationSettings(
    WorkstationSettings settings,
  ) async {
    final json =
        await _call('save_workstation_settings', {
              'settings': settings.toJson(),
            })
            as Map<String, dynamic>;
    return WorkstationSettings.fromJson(json);
  }

  @override
  Future<WorkstationSettings> applyProfile(String profileId) async {
    final json =
        await _call('apply_profile', {'profile_id': profileId})
            as Map<String, dynamic>;
    return WorkstationSettings.fromJson(json);
  }

  @override
  Future<ExternalSttConfig> getExternalSttConfig() async {
    final json = await _call('get_external_stt_config') as Map<String, dynamic>;
    return ExternalSttConfig.fromJson(json);
  }

  @override
  Future<ExternalSttConfig> saveExternalSttConfig({
    required ExternalSttConfig config,
    String? apiKey,
  }) async {
    final json =
        await _call('save_external_stt_config', {
              'config': config.toJson(),
              'api_key': apiKey,
            })
            as Map<String, dynamic>;
    return ExternalSttConfig.fromJson(json);
  }

  @override
  Future<List<String>> testExternalStt({ExternalSttConfig? config}) async {
    final list =
        await _call('test_external_stt', {'config': config?.toJson()})
            as List<dynamic>;
    return list.whereType<String>().toList();
  }

  // ---- Summarization & Proofread ----

  @override
  Future<String> summarizeOllama({
    required String id,
    String? model,
    required String prompt,
    double? temperature,
    int? maxTokens,
    int? timeoutSecs,
  }) async {
    return await _call('summarize_ollama', {
          'id': id,
          'model': model,
          'prompt': prompt,
          'temperature': temperature,
          'max_tokens': maxTokens,
          'timeout_secs': timeoutSecs,
        })
        as String;
  }

  @override
  Future<String> summarizeGguf({
    required String id,
    required String modelPath,
    required String prompt,
  }) async {
    return await _call('summarize_gguf', {
          'id': id,
          'model_path': modelPath,
          'prompt': prompt,
        })
        as String;
  }

  @override
  Future<String> summarizeApi({
    required String id,
    required String endpoint,
    required String model,
    required String prompt,
    double? temperature,
    int? maxTokens,
    int? timeoutSecs,
  }) async {
    return await _call('summarize_api', {
          'id': id,
          'endpoint': endpoint,
          'model': model,
          'prompt': prompt,
          'temperature': temperature,
          'max_tokens': maxTokens,
          'timeout_secs': timeoutSecs,
        })
        as String;
  }

  @override
  Future<void> cancelSummary(String id) async {
    await _call('cancel_summary', {'id': id});
  }

  @override
  Future<List<String>> listSummaryModels() async {
    final list = await _call('list_summary_models') as List<dynamic>;
    return list.whereType<String>().toList();
  }

  @override
  Future<List<String>> listSummaryApiModels({
    required String endpoint,
    required String key,
  }) async {
    final list =
        await _call('list_summary_api_models', {
              'endpoint': endpoint,
              'key': key,
            })
            as List<dynamic>;
    return list.whereType<String>().toList();
  }

  @override
  Future<void> setSummaryApiKey({
    required String key,
    required String endpoint,
  }) async {
    await _call('set_summary_api_key', {'key': key, 'endpoint': endpoint});
  }

  @override
  Future<void> installSummaryRuntime() async {
    await _call('install_summary_runtime');
  }

  @override
  Future<String> downloadSummaryModel() async {
    return await _call('download_summary_model') as String;
  }

  @override
  Future<String?> installedSummaryModel() async {
    return await _call('installed_summary_model') as String?;
  }

  @override
  Future<String> loadSummary(String id) async {
    return await _call('load_summary', {'id': id}) as String;
  }

  @override
  Future<void> saveSummary({required String id, required String text}) async {
    await _call('save_summary', {'id': id, 'text': text});
  }

  @override
  Future<void> saveSummaryExport({
    required String id,
    required String path,
  }) async {
    await _call('save_summary_export', {'id': id, 'path': path});
  }

  @override
  Future<String> loadProofread(String id) async {
    return await _call('load_proofread', {'id': id}) as String;
  }

  @override
  Future<void> saveProofread({required String id, required String text}) async {
    await _call('save_proofread', {'id': id, 'text': text});
  }

  @override
  Future<String> proofreadTranscription({
    required String id,
    required String source,
    required String endpoint,
    required String model,
    required String modelPath,
    double? temperature,
    int? maxTokens,
    int? timeoutSecs,
  }) async {
    return await _call('proofread_transcription', {
          'id': id,
          'source': source,
          'endpoint': endpoint,
          'model': model,
          'model_path': modelPath,
          'temperature': temperature,
          'max_tokens': maxTokens,
          'timeout_secs': timeoutSecs,
        })
        as String;
  }

  @override
  Future<SummarySettings?> loadSummarySettings() async {
    final res = await _call('load_summary_settings');
    if (res == null) return null;
    return SummarySettings.fromJson(res as Map<String, dynamic>);
  }

  @override
  Future<void> saveSummarySettings(SummarySettings settings) async {
    await _call('save_summary_settings', {'settings': settings.toJson()});
  }

  // ---- Google Drive & Legacy Upstream Import ----

  @override
  Future<void> googleDriveConnect() async {
    await _call('google_drive_connect');
  }

  @override
  Future<void> googleDriveDisconnect() async {
    await _call('google_drive_disconnect');
  }

  @override
  Future<bool> googleDriveConnected() async {
    return await _call('google_drive_connected') as bool;
  }

  @override
  Future<DriveQueueStatus> googleDriveQueueStatus() async {
    final json =
        await _call('google_drive_queue_status') as Map<String, dynamic>;
    return DriveQueueStatus.fromJson(json);
  }

  @override
  Future<String> googleDrivePrepareFolder() async {
    return await _call('google_drive_prepare_folder') as String;
  }

  @override
  Future<void> googleDriveUpload(String id) async {
    await _call('google_drive_upload', {'id': id});
  }

  @override
  Future<void> googleDriveResolve({
    required String id,
    required List<String> parents,
  }) async {
    await _call('google_drive_resolve', {'id': id, 'parents': parents});
  }

  @override
  Future<List<DriveRemoteFile>> googleDriveSnapshots() async {
    final list = await _call('google_drive_snapshots') as List<dynamic>;
    return list
        .whereType<Map<String, dynamic>>()
        .map(DriveRemoteFile.fromJson)
        .toList();
  }

  @override
  Future<List<DriveSnapshotBranch>> googleDriveBranches() async {
    final list = await _call('google_drive_branches') as List<dynamic>;
    return list
        .whereType<Map<String, dynamic>>()
        .map(DriveSnapshotBranch.fromJson)
        .toList();
  }

  @override
  Future<DriveSnapshotTree> googleDriveTree() async {
    final json = await _call('google_drive_tree') as Map<String, dynamic>;
    return DriveSnapshotTree.fromJson(json);
  }

  @override
  Future<DriveSelection> googleDriveSelection() async {
    final json = await _call('google_drive_selection') as Map<String, dynamic>;
    return DriveSelection.fromJson(json);
  }

  @override
  Future<void> googleDriveSaveSelection({
    required List<String> local,
    required List<String> remote,
  }) async {
    await _call('google_drive_save_selection', {
      'local': local,
      'remote': remote,
    });
  }

  @override
  Future<void> googleDriveTrashSnapshot(String fileId) async {
    await _call('google_drive_trash_snapshot', {'file_id': fileId});
  }

  @override
  Future<Map<String, String>> googleDriveRestoredIds(
    List<String> fileIds,
  ) async {
    final map =
        await _call('google_drive_restored_ids', {'file_ids': fileIds})
            as Map<String, dynamic>;
    return map.map((k, v) => MapEntry(k, v as String));
  }

  @override
  Future<Map<String, DriveLineage>> googleDriveLocalLineage(
    List<String> ids,
  ) async {
    final map =
        await _call('google_drive_local_lineage', {'ids': ids})
            as Map<String, dynamic>;
    return map.map(
      (k, v) => MapEntry(k, DriveLineage.fromJson(v as Map<String, dynamic>)),
    );
  }

  @override
  Future<String> googleDriveRestore(String fileId) async {
    return await _call('google_drive_restore', {'file_id': fileId}) as String;
  }

  @override
  Future<LegacyImportStatus> legacyImportStatus({String? source}) async {
    final json =
        await _call('legacy_import_status', {'source': source})
            as Map<String, dynamic>;
    return LegacyImportStatus.fromJson(json);
  }

  @override
  Future<LegacyImportReport> legacyImportApply({String? source}) async {
    final json =
        await _call('legacy_import_apply', {'source': source})
            as Map<String, dynamic>;
    return LegacyImportReport.fromJson(json);
  }

  // ---- Native Desktop Shell Helpers ----

  @override
  Future<List<String>> pickMediaFiles() async {
    final pickAudio = _pickAudio;
    if (pickAudio != null) return pickAudio();
    final list = await _call('pick_media_files') as List<dynamic>;
    return list.whereType<String>().toList();
  }

  @override
  Future<String?> pickGgufFile() async {
    return await _call('pick_gguf_file') as String?;
  }

  @override
  Future<String?> saveFileDialog({
    required String defaultName,
    required List<(String label, List<String> extensions)> filters,
  }) async {
    return await _call('save_file_dialog', {
          'default_name': defaultName,
          'filters': filters.map((f) => [f.$1, f.$2]).toList(),
        })
        as String?;
  }

  @override
  Future<void> revealInExplorer(String path) async {
    await _call('reveal_in_explorer', {'path': path});
  }

  @override
  Future<void> openExternalUrl(String url) async {
    await _call('open_external_url', {'url': url});
  }
}
