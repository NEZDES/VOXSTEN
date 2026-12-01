import 'dart:async';

import 'voxsten_api.dart';
import 'voxsten_models.dart';

/// In-memory test double implementing [VoxstenBackend] for widget tests.
/// NEVER wired into production `main.dart`.
class MockVoxstenBackend implements VoxstenBackend {
  MockVoxstenBackend({AppPathsInfo? paths, UiPreferences? initialPreferences, ExternalSttConfig? initialExternalSttConfig, WorkstationSettings? initialWorkstationSettings})
    : _paths =
          paths ??
          const AppPathsInfo(
            profileId: 'software.nzds.voxsten',
            dataDir: r'C:\mock\data',
            localDataDir: r'C:\mock\local',
            modelsDir: r'C:\mock\data\models',
            logsDir: r'C:\mock\local\logs',
            isPreviousProfile: false,
            isolated: true,
          ),
      _preferences = initialPreferences ?? const UiPreferences() {
    _settings = initialWorkstationSettings ?? _settings;
    _externalSttConfig = initialExternalSttConfig ?? _externalSttConfig;
  }

  final StreamController<VoxstenEvent> _eventsController =
      StreamController<VoxstenEvent>.broadcast();
  int _seq = 0;

  final AppPathsInfo _paths;
  UiPreferences _preferences;
  WorkstationSettings _settings = const WorkstationSettings();
  DeviceConfig _deviceConfig = const DeviceConfig();
  ExternalSttConfig _externalSttConfig = const ExternalSttConfig();
  SummarySettings? _summarySettings = const SummarySettings();
  bool _phraseRecognition = true;
  bool _driveConnected = false;
  String _selectedModel = 'v3_e2e_ctc.int8';
  LiveStatus? _liveStatus;
  bool _liveFinalizing = false;
  RecordShortcutStatus _shortcutStatus = const RecordShortcutStatus(
    enabled: false,
    accelerator: 'Ctrl+Shift+R',
  );
  PlaybackStatus _playbackStatus = const PlaybackStatus();

  final List<Transcription> queue = <Transcription>[];
  final List<Transcription> history = <Transcription>[];
  final Map<String, List<TranscriptSegment>> segmentsById =
      <String, List<TranscriptSegment>>{};
  final Map<String, String> summariesById = <String, String>{};
  final Map<String, String> proofreadsById = <String, String>{};
  final List<OrganizationNode> organization = <OrganizationNode>[];
  final List<String> clipboardHistory = <String>[];
  final List<String> openedUrls = <String>[];
  final List<String> revealedPaths = <String>[];
  List<String> nextPickedMediaFiles = <String>[];
  String? nextPickedGgufFile;
  String? nextSaveFilePath;

  void emitEvent(
    String event, [
    Map<String, dynamic> payload = const <String, dynamic>{},
  ]) {
    if (_eventsController.isClosed) return;
    _eventsController.add(
      VoxstenEvent(seq: ++_seq, event: event, payload: payload),
    );
  }

  @override
  Stream<VoxstenEvent> get events => _eventsController.stream;

  @override
  Future<void> dispose() async {
    await _eventsController.close();
  }

  @override
  Future<AppPathsInfo> getAppPaths() async => _paths;

  @override
  Future<UiPreferences> getUiPreferences() async => _preferences;

  @override
  Future<UiPreferences> saveUiPreferences(UiPreferences prefs) async {
    _preferences = prefs;
    return _preferences;
  }

  @override
  Future<List<Transcription>> enqueueFiles(List<String> paths) async {
    final now = DateTime.now().millisecondsSinceEpoch;
    final added = <Transcription>[];
    for (var i = 0; i < paths.length; i++) {
      final path = paths[i];
      final filename = path.split(RegExp(r'[\\/]')).last;
      final item = Transcription(
        id: 'mock-$now-$i',
        kind: TranscriptionKind.file,
        sourceFilename: filename,
        sourcePath: path,
        sourceSizeBytes: 1024,
        sourceModifiedMs: now,
        createdMs: now,
        status: TranscriptionStatus.queued,
        modelVersion: _selectedModel,
        audioPath: path,
        completedChunks: 0,
        queueVisible: true,
      );
      queue.add(item);
      added.add(item);
    }
    return added;
  }

  @override
  Future<void> startTranscription(String id) async {
    final idx = queue.indexWhere((item) => item.id == id);
    if (idx >= 0) {
      final item = queue.removeAt(idx);
      final done = Transcription(
        id: item.id,
        kind: item.kind,
        sourceFilename: item.sourceFilename,
        sourcePath: item.sourcePath,
        sourceSizeBytes: item.sourceSizeBytes,
        sourceModifiedMs: item.sourceModifiedMs,
        createdMs: item.createdMs,
        startedMs: item.createdMs,
        completedMs: item.createdMs + 500,
        status: TranscriptionStatus.completed,
        durationSeconds: 1.5,
        modelVersion: item.modelVersion,
        audioPath: item.audioPath,
        completedChunks: 1,
        totalChunks: 1,
        queueVisible: true,
      );
      history.insert(0, done);
      segmentsById.putIfAbsent(
        id,
        () => <TranscriptSegment>[
          TranscriptSegment(
            id: '$id:0',
            transcriptionId: id,
            index: 0,
            startSeconds: 0.0,
            endSeconds: 1.5,
            text: 'Тестовая расшифровка',
            sourceTrack: SourceTrack.file,
            state: SegmentState.finalized,
          ),
        ],
      );
      emitEvent('transcription-finished', {'id': id});
    }
  }

  @override
  Future<List<Transcription>> listQueue() async => List.of(queue);

  @override
  Future<List<Transcription>> listHistory() async => List.of(history);

  @override
  Future<List<Transcription>> searchHistory(String query) async {
    final q = query.trim().toLowerCase();
    if (q.isEmpty) return listHistory();
    return history
        .where(
          (item) =>
              item.sourceFilename.toLowerCase().contains(q) ||
              (segmentsById[item.id] ?? const []).any(
                (seg) => seg.text.toLowerCase().contains(q),
              ),
        )
        .toList();
  }

  @override
  Future<List<TranscriptSegment>> getSegments(String id) async =>
      List.of(segmentsById[id] ?? const <TranscriptSegment>[]);

  @override
  Future<void> cancelTranscription(String id) async {
    queue.removeWhere((item) => item.id == id);
  }

  @override
  Future<void> retryTranscription(String id) async {}

  @override
  Future<void> removeQueueItem(String id) async {
    queue.removeWhere((item) => item.id == id);
  }

  @override
  Future<void> deleteHistory(String id) async {
    history.removeWhere((item) => item.id == id);
    segmentsById.remove(id);
  }

  @override
  Future<List<OrganizationNode>> loadOrganization() async =>
      List.of(organization);

  @override
  Future<void> saveOrganization({
    required List<OrganizationNode> nodes,
    required List<OrganizationNode> previous,
  }) async {
    organization
      ..clear()
      ..addAll(nodes);
  }

  @override
  Future<List<String>> listMicrophones() async => const <String>[
    'Default Microphone',
  ];

  @override
  Future<bool> supportsApplicationCapture() async => true;

  @override
  Future<List<CaptureApp>> listCaptureApps() async => const <CaptureApp>[
    CaptureApp(
      pid: 4242,
      started: 1000,
      exe: r'C:\Program Files\AyuGram\AyuGram.exe',
      name: 'AyuGram.exe',
      windowTitle: 'AyuGram Desktop',
      hasWindow: true,
      audioActive: true,
      isBrowser: false,
      isSystem: false,
    ),
  ];

  @override
  Future<LiveStatus> startLive({
    required LiveSource source,
    CaptureIdentity? application,
    required String microphone,
    ArchiveFormat? archiveFormat,
    String? liveName,
    required double micGain,
  }) async {
    _liveStatus = LiveStatus(
      recording: true,
      startedMs: DateTime.now().millisecondsSinceEpoch,
      source: source,
      microphoneLevel: 0.15,
      systemLevel: 0.05,
      modelReady: true,
      micFormat: '48000Hzx1ch/f32',
      sysFormat: '48000Hzx2ch/f32',
      paused: false,
      microphoneCaptureState: 'capturing',
      systemCaptureState: 'capturing',
    );
    return _liveStatus!;
  }

  @override
  Future<LiveStatus?> liveStatus() async => _liveStatus;

  @override
  Future<void> pauseLive() async {
    if (_liveStatus != null) {
      _liveStatus = LiveStatus(
        recording: _liveStatus!.recording,
        startedMs: _liveStatus!.startedMs,
        source: _liveStatus!.source,
        microphoneLevel: 0,
        systemLevel: 0,
        modelReady: _liveStatus!.modelReady,
        micFormat: _liveStatus!.micFormat,
        sysFormat: _liveStatus!.sysFormat,
        paused: true,
        microphoneCaptureState: 'paused',
        systemCaptureState: 'paused',
      );
    }
  }

  @override
  Future<void> resumeLive() async {
    if (_liveStatus != null) {
      _liveStatus = LiveStatus(
        recording: _liveStatus!.recording,
        startedMs: _liveStatus!.startedMs,
        source: _liveStatus!.source,
        microphoneLevel: 0.1,
        systemLevel: 0.05,
        modelReady: _liveStatus!.modelReady,
        micFormat: _liveStatus!.micFormat,
        sysFormat: _liveStatus!.sysFormat,
        paused: false,
        microphoneCaptureState: 'capturing',
        systemCaptureState: 'capturing',
      );
    }
  }

  @override
  Future<void> setMicGain(double micGain) async {}

  @override
  Future<List<String>> stopLive() async {
    _liveStatus = null;
    _liveFinalizing = false;
    return const <String>[];
  }

  @override
  Future<bool> liveFinalizing() async => _liveFinalizing;

  @override
  Future<RecordShortcutStatus> recordShortcutStatus() async => _shortcutStatus;

  @override
  Future<RecordShortcutStatus> recordShortcutSet({
    required bool enabled,
    String? accelerator,
  }) async {
    _shortcutStatus = RecordShortcutStatus(
      enabled: enabled,
      accelerator: accelerator ?? _shortcutStatus.accelerator,
    );
    return _shortcutStatus;
  }

  @override
  Future<void> showMainWindow() async {}

  @override
  Future<List<String>> sessionAudioFiles(String id) async => const <String>[];

  @override
  Future<String> mixedSessionAudio(String id) async => '';

  @override
  Future<void> updateSegmentText({
    required String transcriptionId,
    required int index,
    required String text,
  }) async {
    final segs = segmentsById[transcriptionId];
    if (segs == null) return;
    final pos = segs.indexWhere((s) => s.index == index);
    if (pos >= 0) {
      segs[pos] = segs[pos].copyWith(text: text);
    }
  }

  @override
  Future<void> updateSegmentGroup({
    required String transcriptionId,
    required List<(int, String)> segments,
    required String text,
  }) async {
    if (segments.isEmpty) return;
    await updateSegmentText(
      transcriptionId: transcriptionId,
      index: segments.first.$1,
      text: text,
    );
  }

  @override
  Future<void> renameTranscription({
    required String id,
    required String name,
  }) async {}

  @override
  Future<void> clearTranscript(String id) async {
    segmentsById[id] = <TranscriptSegment>[];
  }

  @override
  Future<void> renameSpeaker({
    required String transcriptionId,
    required SourceTrack track,
    String? oldName,
    required String newName,
  }) async {
    final segs = segmentsById[transcriptionId];
    if (segs == null) return;
    for (var i = 0; i < segs.length; i++) {
      if (segs[i].sourceTrack == track &&
          (oldName == null || segs[i].speakerId == oldName)) {
        segs[i] = segs[i].copyWith(
          speakerId: newName,
          clearSpeakerId: newName.trim().isEmpty,
        );
      }
    }
  }

  @override
  Future<void> diarizeRecording({
    required String id,
    required String modelPath,
    int? speakerCount,
  }) async {}

  @override
  Future<String?> installedDiarizationModel() async => null;

  @override
  Future<String> downloadDiarizationModel() async => '';

  @override
  Future<bool> getPhraseRecognition() async => _phraseRecognition;

  @override
  Future<void> setPhraseRecognition(bool enabled) async {
    _phraseRecognition = enabled;
  }

  @override
  Future<String> exportTranscription({
    required String id,
    required String format,
  }) async {
    final segs = segmentsById[id] ?? const <TranscriptSegment>[];
    return segs.map((s) => s.text).join('\n');
  }

  @override
  Future<void> saveExport({
    required String id,
    required String format,
    required String path,
  }) async {}

  @override
  Future<void> copyToClipboard(String text) async {
    clipboardHistory.add(text);
  }

  @override
  Future<PlaybackStatus> playbackOpen(String path) async {
    _playbackStatus = PlaybackStatus(
      path: path,
      playing: false,
      positionSeconds: 0,
      durationSeconds: 12.0,
    );
    emitEvent('playback-status', {
      'path': _playbackStatus.path,
      'playing': _playbackStatus.playing,
      'position_seconds': _playbackStatus.positionSeconds,
      'duration_seconds': _playbackStatus.durationSeconds,
    });
    return _playbackStatus;
  }

  @override
  Future<PlaybackStatus> playbackPlay() async {
    _playbackStatus = PlaybackStatus(
      path: _playbackStatus.path,
      playing: true,
      positionSeconds: _playbackStatus.positionSeconds,
      durationSeconds: _playbackStatus.durationSeconds,
    );
    return _playbackStatus;
  }

  @override
  Future<PlaybackStatus> playbackPause() async {
    _playbackStatus = PlaybackStatus(
      path: _playbackStatus.path,
      playing: false,
      positionSeconds: _playbackStatus.positionSeconds,
      durationSeconds: _playbackStatus.durationSeconds,
    );
    return _playbackStatus;
  }

  @override
  Future<PlaybackStatus> playbackSeek(double seconds) async {
    _playbackStatus = PlaybackStatus(
      path: _playbackStatus.path,
      playing: _playbackStatus.playing,
      positionSeconds: seconds.clamp(0, _playbackStatus.durationSeconds),
      durationSeconds: _playbackStatus.durationSeconds,
    );
    return _playbackStatus;
  }

  @override
  Future<PlaybackStatus> playbackStop() async {
    _playbackStatus = PlaybackStatus(
      path: _playbackStatus.path,
      playing: false,
      positionSeconds: 0,
      durationSeconds: _playbackStatus.durationSeconds,
    );
    return _playbackStatus;
  }

  @override
  Future<PlaybackStatus> playbackStatus() async => _playbackStatus;

  @override
  Future<ModelStatus> modelStatus() async => const ModelStatus(
    installed: true,
    downloading: false,
    downloadedBytes: 0,
    totalBytes: 224893347,
  );

  @override
  Future<AsrModelCatalog> listAsrModels() async => AsrModelCatalog(
    selected: _selectedModel,
    variants: const <VariantInfo>[
      VariantInfo(
        id: 'v3_e2e_ctc.int8',
        displayName: 'GigaAM v3 E2E CTC (INT8)',
        precision: 'int8',
        backend: 'native-ort',
        recommendedUse: 'Быстрый русский',
        vramHintMb: 450,
        totalBytes: 224893347,
        installed: true,
      ),
    ],
  );

  @override
  Future<void> selectAsrModel(String variant) async {
    _selectedModel = variant;
  }

  @override
  Future<void> downloadModel({String? variant}) async {}

  @override
  Future<void> cancelModelDownload() async {}

  @override
  Future<String> modelDirectory() async => _paths.modelsDir;

  @override
  Future<GpuStatusReport> gpuStatus() async => GpuStatusReport(
    config: _deviceConfig,
    gpus: const <GpuDeviceInfo>[],
    recommendedVariant: 'v3_e2e_ctc.int8',
    cudaAvailableNow: false,
    directmlAvailableNow: true,
    cudaRuntimeInstalled: false,
    cudaRuntimeDir: '',
  );

  @override
  Future<DeviceConfig> getDeviceConfig() async => _deviceConfig;

  @override
  Future<DeviceConfig> setDeviceConfig(DeviceConfig config) async {
    _deviceConfig = config;
    return _deviceConfig;
  }

  @override
  Future<CudaRuntimeInstallResult> installCudaRuntime() async =>
      const CudaRuntimeInstallResult(installed: false, dir: '', files: []);

  @override
  Future<void> unloadAsrModel() async {}

  @override
  Future<AsrRunTelemetry?> getTranscriptionTelemetry(String id) async => null;

  @override
  Future<SidecarStatus> getSidecarStatus() async => const SidecarStatus(
    installed: false,
    running: false,
    sidecarDir: '',
    providers: [],
  );

  @override
  Future<SidecarStatus> installAsrSidecar() async => getSidecarStatus();

  @override
  Future<CompareReport?> loadAsrComparison(String id) async => null;

  @override
  Future<CompareReport> compareAsrModels({
    required String id,
    required List<String> variants,
    String? referenceText,
  }) async => const CompareReport(audioSeconds: 0, elapsedSeconds: 0, runs: []);

  @override
  Future<void> cancelAsrComparison(String id) async {}

  @override
  Future<List<WorkstationProfile>> listProfiles() async =>
      const <WorkstationProfile>[
        WorkstationProfile(
          id: 'russian_fast',
          name: 'Быстрый русский',
          description: 'GigaAM v3 E2E CTC INT8',
          modelVariant: 'v3_e2e_ctc.int8',
          punctuation: PunctuationMode.native,
          phraseRecognition: true,
          diarize: false,
          autoSummarize: false,
          proofreadDefault: false,
          autoCopy: AutoCopyMode.off,
          allowExternalNetwork: true,
          summaryPreset: 'short',
        ),
      ];

  @override
  Future<WorkstationSettings> getWorkstationSettings() async => _settings;

  @override
  Future<WorkstationSettings> saveWorkstationSettings(
    WorkstationSettings settings,
  ) async {
    _settings = settings;
    return _settings;
  }

  @override
  Future<WorkstationSettings> applyProfile(String profileId) async {
    _settings = _settings.copyWith(activeProfile: profileId);
    return _settings;
  }

  @override
  Future<ExternalSttConfig> getExternalSttConfig() async => _externalSttConfig;

  @override
  Future<ExternalSttConfig> saveExternalSttConfig({
    required ExternalSttConfig config,
    String? apiKey,
  }) async {
    _externalSttConfig = config.copyWith(
      hasApiKey: (apiKey != null && apiKey.isNotEmpty) || config.hasApiKey,
    );
    return _externalSttConfig;
  }

  @override
  Future<List<String>> testExternalStt({ExternalSttConfig? config}) async =>
      const <String>['gigaam-v3-e2e-rnnt'];

  @override
  Future<String> summarizeOllama({
    required String id,
    String? model,
    required String prompt,
    double? temperature,
    int? maxTokens,
    int? timeoutSecs,
  }) async {
    final text = 'Краткое содержание ($id)';
    summariesById[id] = text;
    return text;
  }

  @override
  Future<String> summarizeGguf({
    required String id,
    required String modelPath,
    required String prompt,
  }) async => summarizeOllama(id: id, prompt: prompt);

  @override
  Future<String> summarizeApi({
    required String id,
    required String endpoint,
    required String model,
    required String prompt,
    double? temperature,
    int? maxTokens,
    int? timeoutSecs,
  }) async => summarizeOllama(id: id, model: model, prompt: prompt);

  @override
  Future<void> cancelSummary(String id) async {}

  @override
  Future<List<String>> listSummaryModels() async => const <String>[
    'qwen3.5:4b',
  ];

  @override
  Future<List<String>> listSummaryApiModels({
    required String endpoint,
    required String key,
  }) async => const <String>['gpt-4o-mini'];

  @override
  Future<void> setSummaryApiKey({
    required String key,
    required String endpoint,
  }) async {}

  @override
  Future<void> installSummaryRuntime() async {}

  @override
  Future<String> downloadSummaryModel() async => '';

  @override
  Future<String?> installedSummaryModel() async => null;

  @override
  Future<String> loadSummary(String id) async => summariesById[id] ?? '';

  @override
  Future<void> saveSummary({required String id, required String text}) async {
    summariesById[id] = text;
  }

  @override
  Future<void> saveSummaryExport({
    required String id,
    required String path,
  }) async {}

  @override
  Future<String> loadProofread(String id) async => proofreadsById[id] ?? '';

  @override
  Future<void> saveProofread({required String id, required String text}) async {
    proofreadsById[id] = text;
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
    final text = 'Вычитанный текст ($id)';
    proofreadsById[id] = text;
    return text;
  }

  @override
  Future<SummarySettings?> loadSummarySettings() async => _summarySettings;

  @override
  Future<void> saveSummarySettings(SummarySettings settings) async {
    _summarySettings = settings;
  }

  @override
  Future<void> googleDriveConnect() async {
    _driveConnected = true;
  }

  @override
  Future<void> googleDriveDisconnect() async {
    _driveConnected = false;
  }

  @override
  Future<bool> googleDriveConnected() async => _driveConnected;

  @override
  Future<DriveQueueStatus> googleDriveQueueStatus() async =>
      const DriveQueueStatus();

  @override
  Future<String> googleDrivePrepareFolder() async => 'mock-folder-id';

  @override
  Future<void> googleDriveUpload(String id) async {}

  @override
  Future<void> googleDriveResolve({
    required String id,
    required List<String> parents,
  }) async {}

  @override
  Future<List<DriveRemoteFile>> googleDriveSnapshots() async =>
      const <DriveRemoteFile>[];

  @override
  Future<List<DriveSnapshotBranch>> googleDriveBranches() async =>
      const <DriveSnapshotBranch>[];

  @override
  Future<DriveSnapshotTree> googleDriveTree() async =>
      const DriveSnapshotTree(snapshots: [], branches: []);

  @override
  Future<DriveSelection> googleDriveSelection() async => const DriveSelection();

  @override
  Future<void> googleDriveSaveSelection({
    required List<String> local,
    required List<String> remote,
  }) async {}

  @override
  Future<void> googleDriveTrashSnapshot(String fileId) async {}

  @override
  Future<Map<String, String>> googleDriveRestoredIds(
    List<String> fileIds,
  ) async => const <String, String>{};

  @override
  Future<Map<String, DriveLineage>> googleDriveLocalLineage(
    List<String> ids,
  ) async => const <String, DriveLineage>{};

  @override
  Future<String> googleDriveRestore(String fileId) async => '';

  @override
  Future<LegacyImportStatus> legacyImportStatus({String? source}) async =>
      const LegacyImportStatus();

  @override
  Future<LegacyImportReport> legacyImportApply({String? source}) async =>
      const LegacyImportReport(
        imported: false,
        recordings: 0,
        audioFiles: 0,
        message: 'Не найдено',
      );

  @override
  Future<List<String>> pickMediaFiles() async => List.of(nextPickedMediaFiles);

  @override
  Future<String?> pickGgufFile() async => nextPickedGgufFile;

  @override
  Future<String?> saveFileDialog({
    required String defaultName,
    required List<(String label, List<String> extensions)> filters,
  }) async => nextSaveFilePath;

  @override
  Future<void> revealInExplorer(String path) async {
    revealedPaths.add(path);
  }

  @override
  Future<void> openExternalUrl(String url) async {
    openedUrls.add(url);
  }
}
