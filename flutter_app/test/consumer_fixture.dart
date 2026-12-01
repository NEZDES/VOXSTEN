import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:voxsten_flutter/bridge/mock_voxsten_backend.dart';
import 'package:voxsten_flutter/bridge/voxsten_models.dart';
import 'package:voxsten_flutter/screens/shell_screen.dart';
import 'package:voxsten_flutter/state/voxsten_controller.dart';
import 'package:voxsten_flutter/theme/voxsten_theme.dart';

const String fixtureTranscriptId = 'transcript-1';
const String fixtureSegmentId = 'segment-1';
const String fixtureTranscriptTitle = 'Research interview — product memory';
const String fixtureTranscriptText =
    'People remember the shape of a conversation when the important details are easy to find.';

Transcription consumerTranscription({
  String id = fixtureTranscriptId,
  TranscriptionStatus status = TranscriptionStatus.completed,
  String? error,
}) {
  return Transcription(
    id: id,
    kind: TranscriptionKind.live,
    sourceFilename: fixtureTranscriptTitle,
    sourcePath: '',
    sourceSizeBytes: 2480000,
    sourceModifiedMs: 1764068400000,
    createdMs: 1764068400000,
    startedMs: 1764068400000,
    completedMs: status == TranscriptionStatus.completed ? 1764068520000 : null,
    status: status,
    durationSeconds: 754.0,
    modelVersion: 'GigaAM v3 E2E',
    error: error,
    audioPath: r'C:\Voxsten\research-interview.ogg',
    completedChunks: status == TranscriptionStatus.completed ? 4 : 1,
    totalChunks: 4,
    queueVisible: true,
  );
}

List<TranscriptSegment> consumerSegments() {
  return const <TranscriptSegment>[
    TranscriptSegment(
      id: fixtureSegmentId,
      transcriptionId: fixtureTranscriptId,
      index: 0,
      startSeconds: 0.0,
      endSeconds: 7.8,
      text: fixtureTranscriptText,
      sourceTrack: SourceTrack.microphone,
      speakerId: 'Maya',
      state: SegmentState.finalized,
    ),
    TranscriptSegment(
      id: 'segment-2',
      transcriptionId: fixtureTranscriptId,
      index: 1,
      startSeconds: 8.1,
      endSeconds: 20.4,
      text:
          'A useful transcript should feel calm to read, simple to correct, and ready to share without another round of cleanup.',
      sourceTrack: SourceTrack.system,
      speakerId: 'Ilya',
      state: SegmentState.finalized,
    ),
    TranscriptSegment(
      id: 'segment-3',
      transcriptionId: fixtureTranscriptId,
      index: 2,
      startSeconds: 21.0,
      endSeconds: 31.6,
      text:
          'The original recording stays nearby, but the words become the working document.',
      sourceTrack: SourceTrack.microphone,
      speakerId: 'Maya',
      state: SegmentState.finalized,
    ),
  ];
}

VoxstenController consumerController(
  MockVoxstenBackend backend, {
  bool withTranscript = false,
  TranscriptionStatus status = TranscriptionStatus.completed,
  String locale = 'en',
  String? error,
}) {
  final item = consumerTranscription(status: status, error: error);
  final segments = consumerSegments();
  backend.history
    ..clear()
    ..add(item);
  backend.segmentsById[item.id] = List<TranscriptSegment>.of(segments);

  final controller = VoxstenController(backend: backend, autoInit: false);
  controller.uiPrefs = UiPreferences(theme: 'dark', locale: locale);
  controller.modelStatus = const ModelStatus(
    installed: true,
    downloading: false,
    downloadedBytes: 1,
    totalBytes: 1,
  );
  controller.microphones = const <String>['Studio USB microphone'];
  controller.selectedMicrophone = 'Studio USB microphone';
  controller.appCaptureSupported = true;
  controller.captureApps = const <CaptureApp>[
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
  controller.homeSource = 'microphone';
  controller.liveSource = LiveSource.microphone;
  controller.sourceChosen = true;
  controller.items = <Transcription>[item];
  if (withTranscript) {
    controller.primaryView = PrimaryView.history;
    controller.selectedId = item.id;
    controller.segments = List<TranscriptSegment>.of(segments);
    controller.sessionAudioFiles = <String>[item.audioPath!];
  }
  return controller;
}

Future<Future<void> Function()> pumpConsumerShell(
  WidgetTester tester,
  VoxstenController controller,
  MockVoxstenBackend backend, {
  Size size = const Size(1440, 900),
}) async {
  tester.view.devicePixelRatio = 1;
  tester.view.physicalSize = size;
  addTearDown(tester.view.resetDevicePixelRatio);
  addTearDown(tester.view.resetPhysicalSize);
  var disposed = false;
  Future<void> disposeShell() async {
    if (disposed) return;
    disposed = true;
    await tester.pumpWidget(const SizedBox.shrink());
    controller.dispose();
    await backend.dispose();
  }

  addTearDown(disposeShell);

  await tester.pumpWidget(
    MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: VoxstenTheme.dark(),
      home: RepaintBoundary(
        key: const ValueKey<String>('consumer-visual-frame'),
        child: ShellScreen(controller: controller),
      ),
    ),
  );
  await tester.pump();
  await tester.pump(const Duration(milliseconds: 180));
  return disposeShell;
}
