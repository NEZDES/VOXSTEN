import 'voxsten_models.dart';

/// Typed desktop backend contract owned by Orchestrator & implemented by
/// Hydrogen (`VoxstenFfiClient`) and test fixtures (`MockVoxstenBackend`).
abstract interface class VoxstenBackend {
  Stream<VoxstenEvent> get events;

  Future<void> dispose();

  // Bootstrap / Paths / Preferences
  Future<AppPathsInfo> getAppPaths();
  Future<UiPreferences> getUiPreferences();
  Future<UiPreferences> saveUiPreferences(UiPreferences prefs);

  // History / Queue / Folders
  Future<List<Transcription>> enqueueFiles(List<String> paths);
  Future<void> startTranscription(String id);
  Future<List<Transcription>> listQueue();
  Future<List<Transcription>> listHistory();
  Future<List<Transcription>> searchHistory(String query);
  Future<List<TranscriptSegment>> getSegments(String id);
  Future<void> cancelTranscription(String id);
  Future<void> retryTranscription(String id);
  Future<void> removeQueueItem(String id);
  Future<void> deleteHistory(String id);
  Future<List<OrganizationNode>> loadOrganization();
  Future<void> saveOrganization({
    required List<OrganizationNode> nodes,
    required List<OrganizationNode> previous,
  });

  // Live capture & shell controls
  Future<List<String>> listMicrophones();
  Future<bool> supportsApplicationCapture();
  Future<List<CaptureApp>> listCaptureApps();
  Future<LiveStatus> startLive({
    required LiveSource source,
    CaptureIdentity? application,
    required String microphone,
    ArchiveFormat? archiveFormat,
    String? liveName,
    required double micGain,
  });
  Future<LiveStatus?> liveStatus();
  Future<void> pauseLive();
  Future<void> resumeLive();
  Future<void> setMicGain(double micGain);
  Future<List<String>> stopLive();
  Future<bool> liveFinalizing();
  Future<RecordShortcutStatus> recordShortcutStatus();
  Future<RecordShortcutStatus> recordShortcutSet({
    required bool enabled,
    String? accelerator,
  });
  Future<void> showMainWindow();

  // Transcript editing, audio playback, diarization & export
  Future<List<String>> sessionAudioFiles(String id);
  Future<String> mixedSessionAudio(String id);
  Future<void> updateSegmentText({
    required String transcriptionId,
    required int index,
    required String text,
  });
  Future<void> updateSegmentGroup({
    required String transcriptionId,
    required List<(int, String)> segments,
    required String text,
  });
  Future<void> renameTranscription({required String id, required String name});
  Future<void> clearTranscript(String id);
  Future<void> renameSpeaker({
    required String transcriptionId,
    required SourceTrack track,
    String? oldName,
    required String newName,
  });
  Future<void> diarizeRecording({
    required String id,
    required String modelPath,
    int? speakerCount,
  });
  Future<String?> installedDiarizationModel();
  Future<String> downloadDiarizationModel();
  Future<bool> getPhraseRecognition();
  Future<void> setPhraseRecognition(bool enabled);
  Future<String> exportTranscription({
    required String id,
    required String format,
  });
  Future<void> saveExport({
    required String id,
    required String format,
    required String path,
  });
  Future<void> copyToClipboard(String text);

  // Native audio playback (WASAPI render)
  Future<PlaybackStatus> playbackOpen(String path);
  Future<PlaybackStatus> playbackPlay();
  Future<PlaybackStatus> playbackPause();
  Future<PlaybackStatus> playbackSeek(double seconds);
  Future<PlaybackStatus> playbackStop();
  Future<PlaybackStatus> playbackStatus();

  // Models & Device / GPU / Sidecar / Telemetry
  Future<ModelStatus> modelStatus();
  Future<AsrModelCatalog> listAsrModels();
  Future<void> selectAsrModel(String variant);
  Future<void> downloadModel({String? variant});
  Future<void> cancelModelDownload();
  Future<String> modelDirectory();
  Future<GpuStatusReport> gpuStatus();
  Future<DeviceConfig> getDeviceConfig();
  Future<DeviceConfig> setDeviceConfig(DeviceConfig config);
  Future<CudaRuntimeInstallResult> installCudaRuntime();
  Future<void> unloadAsrModel();
  Future<AsrRunTelemetry?> getTranscriptionTelemetry(String id);
  Future<SidecarStatus> getSidecarStatus();
  Future<SidecarStatus> installAsrSidecar();

  // Compare
  Future<CompareReport?> loadAsrComparison(String id);
  Future<CompareReport> compareAsrModels({
    required String id,
    required List<String> variants,
    String? referenceText,
  });
  Future<void> cancelAsrComparison(String id);

  // Profiles, Workstation settings & External STT
  Future<List<WorkstationProfile>> listProfiles();
  Future<WorkstationSettings> getWorkstationSettings();
  Future<WorkstationSettings> saveWorkstationSettings(
    WorkstationSettings settings,
  );
  Future<WorkstationSettings> applyProfile(String profileId);
  Future<ExternalSttConfig> getExternalSttConfig();
  Future<ExternalSttConfig> saveExternalSttConfig({
    required ExternalSttConfig config,
    String? apiKey,
  });
  Future<List<String>> testExternalStt({ExternalSttConfig? config});

  // Summarization & Proofread
  Future<String> summarizeOllama({
    required String id,
    String? model,
    required String prompt,
    double? temperature,
    int? maxTokens,
    int? timeoutSecs,
  });
  Future<String> summarizeGguf({
    required String id,
    required String modelPath,
    required String prompt,
  });
  Future<String> summarizeApi({
    required String id,
    required String endpoint,
    required String model,
    required String prompt,
    double? temperature,
    int? maxTokens,
    int? timeoutSecs,
  });
  Future<void> cancelSummary(String id);
  Future<List<String>> listSummaryModels();
  Future<List<String>> listSummaryApiModels({
    required String endpoint,
    required String key,
  });
  Future<void> setSummaryApiKey({
    required String key,
    required String endpoint,
  });
  Future<void> installSummaryRuntime();
  Future<String> downloadSummaryModel();
  Future<String?> installedSummaryModel();
  Future<String> loadSummary(String id);
  Future<void> saveSummary({required String id, required String text});
  Future<void> saveSummaryExport({required String id, required String path});
  Future<String> loadProofread(String id);
  Future<void> saveProofread({required String id, required String text});
  Future<String> proofreadTranscription({
    required String id,
    required String source,
    required String endpoint,
    required String model,
    required String modelPath,
    double? temperature,
    int? maxTokens,
    int? timeoutSecs,
  });
  Future<SummarySettings?> loadSummarySettings();
  Future<void> saveSummarySettings(SummarySettings settings);

  // Google Drive & Legacy Upstream Import
  Future<void> googleDriveConnect();
  Future<void> googleDriveDisconnect();
  Future<bool> googleDriveConnected();
  Future<DriveQueueStatus> googleDriveQueueStatus();
  Future<String> googleDrivePrepareFolder();
  Future<void> googleDriveUpload(String id);
  Future<void> googleDriveResolve({
    required String id,
    required List<String> parents,
  });
  Future<List<DriveRemoteFile>> googleDriveSnapshots();
  Future<List<DriveSnapshotBranch>> googleDriveBranches();
  Future<DriveSnapshotTree> googleDriveTree();
  Future<DriveSelection> googleDriveSelection();
  Future<void> googleDriveSaveSelection({
    required List<String> local,
    required List<String> remote,
  });
  Future<void> googleDriveTrashSnapshot(String fileId);
  Future<Map<String, String>> googleDriveRestoredIds(List<String> fileIds);
  Future<Map<String, DriveLineage>> googleDriveLocalLineage(List<String> ids);
  Future<String> googleDriveRestore(String fileId);
  Future<LegacyImportStatus> legacyImportStatus({String? source});
  Future<LegacyImportReport> legacyImportApply({String? source});

  // Native Desktop Shell Helpers (COM dialogs, Explorer, https URLs)
  Future<List<String>> pickMediaFiles();
  Future<String?> pickGgufFile();
  Future<String?> saveFileDialog({
    required String defaultName,
    required List<(String label, List<String> extensions)> filters,
  });
  Future<void> revealInExplorer(String path);
  Future<void> openExternalUrl(String url);
}
