import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:voxsten_flutter/bridge/mock_voxsten_backend.dart';
import 'package:voxsten_flutter/bridge/voxsten_models.dart';
import 'package:voxsten_flutter/screens/home_screen.dart';
import 'package:voxsten_flutter/theme/voxsten_theme.dart';

import 'consumer_fixture.dart';

/// Mock backend that actually renames so the controller's `full-text search +
/// refresh` path is exercised, mirroring the Tauri command contract.
class _RenamingBackend extends MockVoxstenBackend {
  @override
  Future<void> renameTranscription({
    required String id,
    required String name,
  }) async {
    final index = history.indexWhere((item) => item.id == id);
    if (index < 0) {
      return;
    }
    final old = history[index];
    history[index] = Transcription(
      id: old.id,
      kind: old.kind,
      sourceFilename: name,
      sourcePath: old.sourcePath,
      sourceSizeBytes: old.sourceSizeBytes,
      sourceModifiedMs: old.sourceModifiedMs,
      createdMs: old.createdMs,
      startedMs: old.startedMs,
      completedMs: old.completedMs,
      status: old.status,
      rawStatus: old.rawStatus,
      durationSeconds: old.durationSeconds,
      modelVersion: old.modelVersion,
      error: old.error,
      audioPath: old.audioPath,
      completedChunks: old.completedChunks,
      totalChunks: old.totalChunks,
      queueVisible: old.queueVisible,
    );
  }
}

Future<void> _pumpLibrary(
  WidgetTester tester,
  _RenamingBackend backend, {
  String? folderId,
}) async {
  tester.view.devicePixelRatio = 1;
  tester.view.physicalSize = const Size(1280, 900);
  addTearDown(tester.view.resetDevicePixelRatio);
  addTearDown(tester.view.resetPhysicalSize);

  if (backend.organization.isEmpty) {
    backend.organization.addAll(<OrganizationNode>[
      const OrganizationNode(
        id: 'folder-a',
        kind: 'folder',
        name: 'Meetings',
        position: 0,
      ),
      const OrganizationNode(
        id: 'folder-b',
        kind: 'folder',
        name: 'Archive',
        position: 1,
      ),
      const OrganizationNode(
        id: 'transcript-1',
        kind: 'recording',
        parentId: 'folder-a',
        name: '',
        position: 2,
      ),
    ]);
  }

  final controller = consumerController(backend);
  await controller.refreshHistory();
  controller.selectFolder(folderId);

  var disposed = false;
  Future<void> dispose() async {
    if (disposed) return;
    disposed = true;
    await tester.pumpWidget(const SizedBox.shrink());
    controller.dispose();
    await backend.dispose();
  }

  addTearDown(dispose);
  await tester.pumpWidget(
    MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: VoxstenTheme.dark(),
      home: Scaffold(
        body: ListenableBuilder(
          listenable: controller,
          builder: (context, child) => LibraryPane(controller: controller),
        ),
      ),
    ),
  );
  await tester.pump();
  await tester.pump(const Duration(milliseconds: 180));
}

void main() {
  testWidgets('Move up/down changes the user-visible interleaved order', (
    tester,
  ) async {
    final backend = _RenamingBackend();
    // Siblings share one position sequence: folder, recording, folder. The
    // Move up/down steps persist this interleaving, so the list must render it.
    backend.organization
      ..clear()
      ..addAll(<OrganizationNode>[
        const OrganizationNode(
          id: 'folder-a',
          kind: 'folder',
          name: 'Meetings',
          position: 0,
        ),
        const OrganizationNode(
          id: 'transcript-1',
          kind: 'recording',
          name: '',
          position: 1,
        ),
        const OrganizationNode(
          id: 'folder-b',
          kind: 'folder',
          name: 'Archive',
          position: 2,
        ),
      ]);
    await _pumpLibrary(tester, backend);

    List<String> visibleOrder() => tester
        .widgetList<TranscriptListTile>(find.byType(TranscriptListTile))
        .map((tile) => tile.folder?.id ?? tile.item!.id)
        .toList();

    expect(visibleOrder(), <String>['folder-a', 'transcript-1', 'folder-b']);

    Future<void> step(String id, String action) async {
      await tester.tap(find.byKey(ValueKey<String>('library-item-menu-$id')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(ValueKey<String>('library-action-$action')));
      await tester.pumpAndSettle();
    }

    // Move the recording up: it must now render above the first folder.
    await step('transcript-1', 'up');
    expect(visibleOrder(), <String>['transcript-1', 'folder-a', 'folder-b']);
    expect(
      backend.organization.firstWhere((n) => n.id == 'transcript-1').position,
      0,
    );

    // Each action moves exactly one sibling.
    await step('transcript-1', 'down');
    expect(visibleOrder(), <String>['folder-a', 'transcript-1', 'folder-b']);
    await step('transcript-1', 'down');
    expect(visibleOrder(), <String>['folder-a', 'folder-b', 'transcript-1']);
    expect(tester.takeException(), isNull);
  });

  testWidgets('library create-folder action persists via controller', (
    tester,
  ) async {
    final backend = _RenamingBackend();
    await _pumpLibrary(tester, backend, folderId: 'folder-a');

    await tester.tap(find.byKey(const ValueKey<String>('library-new-folder')));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const ValueKey<String>('prompt-field')),
      'Clients',
    );
    await tester.tap(find.byKey(const ValueKey<String>('prompt-accept')));
    await tester.pumpAndSettle();

    final created = backend.organization.where(
      (n) => n.isFolder && n.name == 'Clients',
    );
    expect(created, hasLength(1));
    expect(created.first.parentId, 'folder-a');
  });

  testWidgets('recording sheet renames through the shared confirm flow', (
    tester,
  ) async {
    final backend = _RenamingBackend();
    await _pumpLibrary(tester, backend, folderId: 'folder-a');

    await tester.tap(
      find.byKey(const ValueKey<String>('library-item-menu-transcript-1')),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const ValueKey<String>('library-action-rename')),
    );
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const ValueKey<String>('prompt-field')),
      'Quarterly planning',
    );
    await tester.tap(find.byKey(const ValueKey<String>('prompt-accept')));
    await tester.pumpAndSettle();

    expect(backend.history.single.sourceFilename, 'Quarterly planning');
    expect(tester.takeException(), isNull);
  });

  testWidgets('recording delete needs an explicit confirmation', (
    tester,
  ) async {
    final backend = _RenamingBackend();
    await _pumpLibrary(tester, backend, folderId: 'folder-a');

    await tester.tap(
      find.byKey(const ValueKey<String>('library-item-menu-transcript-1')),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const ValueKey<String>('library-action-delete')),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey<String>('confirm-cancel')));
    await tester.pumpAndSettle();
    expect(backend.history, hasLength(1));

    await tester.tap(
      find.byKey(const ValueKey<String>('library-item-menu-transcript-1')),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const ValueKey<String>('library-action-delete')),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey<String>('confirm-accept')));
    await tester.pumpAndSettle();
    expect(backend.history, isEmpty);
    await tester.pump(const Duration(seconds: 4));
  });

  testWidgets('recording moves into another folder from the sheet', (
    tester,
  ) async {
    final backend = _RenamingBackend();
    await _pumpLibrary(tester, backend, folderId: 'folder-a');

    await tester.tap(
      find.byKey(const ValueKey<String>('library-item-menu-transcript-1')),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const ValueKey<String>('library-action-move-folder-b')),
    );
    await tester.pumpAndSettle();

    final moved = backend.organization.firstWhere(
      (n) => n.id == 'transcript-1',
    );
    expect(moved.parentId, 'folder-b');
  });

  testWidgets('folder delete confirms then keeps nested recordings', (
    tester,
  ) async {
    final backend = _RenamingBackend();
    await _pumpLibrary(tester, backend);

    await tester.tap(
      find.byKey(const ValueKey<String>('library-item-menu-folder-a')),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const ValueKey<String>('library-action-delete')),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey<String>('confirm-accept')));
    await tester.pumpAndSettle();

    expect(backend.organization.where((n) => n.id == 'folder-a'), isEmpty);
    final kept = backend.organization.firstWhere((n) => n.id == 'transcript-1');
    expect(kept.parentId, isNull);
    expect(backend.history, hasLength(1));
    await tester.pump(const Duration(seconds: 4));
  });

  testWidgets('rename dialog opens for folders', (tester) async {
    final backend = _RenamingBackend();
    await _pumpLibrary(tester, backend);

    await tester.tap(
      find.byKey(const ValueKey<String>('library-item-menu-folder-b')),
    );
    await tester.pumpAndSettle();
    await tester.tap(
      find.byKey(const ValueKey<String>('library-action-rename')),
    );
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const ValueKey<String>('prompt-field')),
      'Cold storage',
    );
    await tester.tap(find.byKey(const ValueKey<String>('prompt-accept')));
    await tester.pumpAndSettle();

    expect(
      backend.organization.firstWhere((n) => n.id == 'folder-b').name,
      'Cold storage',
    );
    expect(tester.takeException(), isNull);
  });
}
