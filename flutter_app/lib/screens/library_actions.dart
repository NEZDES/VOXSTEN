import 'dart:async';

import 'package:flutter/material.dart';

import '../bridge/voxsten_models.dart';
import '../l10n/strings.dart';
import '../state/transcript_helpers.dart';
import '../state/voxsten_controller.dart';
import '../theme/voxsten_tokens.dart';
import '../theme/vx_type.dart';
import '../widgets/vox_icons.dart';
import '../widgets/vx_kit.dart';

/// English fallback copy for library actions that the shared string catalog
/// has not shipped yet. Prefer the catalog getter when it exists so a future
/// renaming in `lib/l10n/strings.dart` keeps both surfaces identical.
class LibraryCopy {
  const LibraryCopy(this.strings);

  final VoxStrings strings;

  String get folders => strings.tr('Папки', 'Folders');
  String get folderContents => strings.tr(
    'Папка · откройте, чтобы просмотреть',
    'Folder · open to browse',
  );
  String get newFolder => strings.tr('Новая папка', 'New folder');
  String get rename => strings.tr('Переименовать', 'Rename');
  String get renameRecording =>
      strings.tr('Переименовать запись', 'Rename recording');
  String get moveUp => strings.tr('Выше', 'Move up');
  String get moveDown => strings.tr('Ниже', 'Move down');
  String get moveToFolder => strings.tr('В папку…', 'Move to folder…');
  String get deleteFolder => strings.tr('Удалить папку', 'Delete folder');
  String get deleteRecording =>
      strings.tr('Удалить запись', 'Delete recording');
  String get itemActions => strings.tr('Действия с элементом', 'Item actions');
  String get unfiled => strings.tr('Без папки', 'Unfiled');
  String get activeTaskLocked => strings.tr(
    'Активную задачу нельзя удалить до завершения или отмены.',
    'An active task cannot be deleted before completion or cancellation.',
  );
  // Shared catalog copy; states that transcript text, segments and session
  // data are permanently deleted.
  String get confirmDeleteRecordingBody => strings.confirmDeleteRecordingBody;
  String get confirmDeleteFolderBody => strings.tr(
    'Папка будет удалена, а все вложенные записи и подпапки перейдут на уровень выше.',
    'The folder will be removed while nested recordings and subfolders are kept one level up.',
  );
}

/// Best human label for a recording: the explicit name, else the source file.
String libraryRecordingName(Transcription item, LibraryCopy copy) {
  final name = item.sourceFilename.trim();
  return name.isEmpty ? copy.strings.consumerUntitled : name;
}

/// Looks a node up in the controller's organization tree, falling back to a
/// synthesized node for unknown ids (e.g. recordings not yet persisted into
/// the tree) so actions never silently no-op.
OrganizationNode libraryNodeFor(VoxstenController controller, String id) {
  return controller.organization.where((n) => n.id == id).firstOrNull ??
      OrganizationNode(
        id: id,
        kind: 'recording',
        name: '',
        position: controller.organization.length,
      );
}

/// True when [candidateId] sits below [folderId] in the organization tree, i.e.
/// moving [folderId] into it would create a cycle.
bool _isDescendantOf(
  VoxstenController controller,
  String candidateId,
  String folderId,
) {
  final byId = <String, OrganizationNode>{
    for (final node in controller.organization) node.id: node,
  };
  var parent = byId[candidateId]?.parentId;
  final seen = <String>{candidateId};
  while (parent != null) {
    if (parent == folderId) {
      return true;
    }
    if (!seen.add(parent)) {
      return false;
    }
    parent = byId[parent]?.parentId;
  }
  return false;
}

Future<void> showLibraryCreateFolder(
  BuildContext context,
  VoxstenController controller, {
  String? parentId,
}) async {
  final copy = LibraryCopy(VoxStrings.of(context));
  final name = await vxPrompt(
    context,
    title: copy.newFolder,
    confirmLabel: VoxStrings.of(context).actionSave,
    cancelLabel: VoxStrings.of(context).actionCancel,
    hint: VoxStrings.of(context).folderNamePlaceholder,
  );
  if (name == null || name.isEmpty) {
    return;
  }
  unawaited(controller.createFolder(name, parentId: parentId));
}

Future<void> showLibraryRenameFolder(
  BuildContext context,
  VoxstenController controller,
  OrganizationNode node,
) async {
  final strings = VoxStrings.of(context);
  final name = await vxPrompt(
    context,
    title: strings.folderRenameAction,
    confirmLabel: strings.actionSave,
    cancelLabel: strings.actionCancel,
    initial: node.name,
  );
  if (name == null || name.isEmpty) {
    return;
  }
  unawaited(controller.renameFolder(node.id, name));
}

Future<void> showLibraryRenameRecording(
  BuildContext context,
  VoxstenController controller,
  Transcription item,
) async {
  final strings = VoxStrings.of(context);
  final copy = LibraryCopy(strings);
  final current = libraryRecordingName(item, copy);
  final name = await vxPrompt(
    context,
    title: copy.renameRecording,
    confirmLabel: strings.actionSave,
    cancelLabel: strings.actionCancel,
    initial: item.sourceFilename,
  );
  if (name == null || name.isEmpty || name == current) {
    return;
  }
  unawaited(controller.renameRecording(item.id, name));
}

/// Destroys the folder but keeps its recordings and subfolders (controller
/// contract: `deleteFolderKeepingRecordings`).
Future<void> showLibraryDeleteFolder(
  BuildContext context,
  VoxstenController controller,
  OrganizationNode node,
) async {
  final strings = VoxStrings.of(context);
  final copy = LibraryCopy(strings);
  final confirmed = await vxConfirm(
    context,
    title: copy.deleteFolder,
    body: '${node.name}\n\n${copy.confirmDeleteFolderBody}',
    confirmLabel: strings.folderDeleteAction,
    cancelLabel: strings.actionCancel,
  );
  if (confirmed) {
    unawaited(controller.deleteFolderKeepingRecordings(node.id));
  }
}

Future<void> showLibraryDeleteRecording(
  BuildContext context,
  VoxstenController controller,
  Transcription item,
) async {
  final strings = VoxStrings.of(context);
  final copy = LibraryCopy(strings);
  if (item.status.isActive) {
    controller.setError(copy.activeTaskLocked);
    return;
  }
  final confirmed = await vxConfirm(
    context,
    title: strings.confirmDeleteRecordingTitle,
    body:
        '${libraryRecordingName(item, copy)}\n\n${copy.confirmDeleteRecordingBody}',
    confirmLabel: strings.actionDeleteRecording,
    cancelLabel: strings.actionCancel,
  );
  if (confirmed) {
    unawaited(controller.deleteRecording(item.id));
  }
}

/// Contextual action sheet for a library node: reorder, rename, move between
/// folders, and a confirmed delete. Progressive disclosure — nothing here is
/// permanently visible in the library list.
Future<void> showLibraryNodeActions(
  BuildContext context,
  VoxstenController controller,
  OrganizationNode node,
) async {
  final strings = VoxStrings.of(context);
  final copy = LibraryCopy(strings);
  final item = node.isFolder
      ? null
      : controller.items.where((e) => e.id == node.id).firstOrNull;
  final folders =
      controller.organization
          .where(
            (n) =>
                n.isFolder &&
                n.id != node.id &&
                // Moving a folder into its own descendant is rejected by the
                // controller; don't offer the dead option at all.
                !_isDescendantOf(controller, n.id, node.id),
          )
          .toList()
        ..sort(compareOrganizationNodes);

  final action = await VxDialog.show<String>(
    context: context,
    title: copy.itemActions,
    builder: (dialogContext) {
      final tokens = dialogContext.voxTokens;
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          Text(
            node.isFolder ? node.name : libraryRecordingName(item!, copy),
            style: VxType.small(tokens, size: 12),
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
          ),
          const SizedBox(height: 14),
          VxButton.quiet(
            key: const ValueKey<String>('library-action-rename'),
            dense: true,
            icon: VoxIconData.proofread,
            label: copy.rename,
            onPressed: () => Navigator.of(dialogContext).pop('rename'),
          ),
          VxButton.quiet(
            key: const ValueKey<String>('library-action-up'),
            dense: true,
            icon: VoxIconData.chevronUp,
            label: copy.moveUp,
            onPressed: () => Navigator.of(dialogContext).pop('up'),
          ),
          VxButton.quiet(
            key: const ValueKey<String>('library-action-down'),
            dense: true,
            icon: VoxIconData.chevronDown,
            label: copy.moveDown,
            onPressed: () => Navigator.of(dialogContext).pop('down'),
          ),
          const SizedBox(height: 12),
          VxEyebrow(copy.moveToFolder),
          const SizedBox(height: 4),
          VxButton.quiet(
            key: const ValueKey<String>('library-action-unfiled'),
            dense: true,
            icon: VoxIconData.folderOpen,
            label: copy.unfiled,
            onPressed: node.parentId == null
                ? null
                : () => Navigator.of(dialogContext).pop('unfile'),
          ),
          for (final folder in folders)
            VxButton.quiet(
              key: ValueKey<String>('library-action-move-${folder.id}'),
              dense: true,
              icon: VoxIconData.folder,
              label: folder.name,
              onPressed: node.parentId == folder.id
                  ? null
                  : () => Navigator.of(dialogContext).pop('move:${folder.id}'),
            ),
          if (node.isFolder) ...<Widget>[
            const SizedBox(height: 12),
            VxButton.quiet(
              key: const ValueKey<String>('library-action-new-subfolder'),
              dense: true,
              icon: VoxIconData.folderPlus,
              label: strings.folderNewAction,
              onPressed: () => Navigator.of(dialogContext).pop('newfolder'),
            ),
          ],
        ],
      );
    },
    actions: (dialogContext) => <Widget>[
      VxButton.danger(
        key: const ValueKey<String>('library-action-delete'),
        icon: VoxIconData.trash,
        label: node.isFolder ? copy.deleteFolder : copy.deleteRecording,
        onPressed: item != null && item.status.isActive
            ? null
            : () => Navigator.of(dialogContext).pop('delete'),
      ),
      VxButton.quiet(
        label: strings.actionClose,
        onPressed: () => Navigator.of(dialogContext).pop(),
      ),
    ],
  );

  if (!context.mounted || action == null) {
    return;
  }
  switch (action) {
    case 'rename':
      if (node.isFolder) {
        await showLibraryRenameFolder(context, controller, node);
      } else {
        await showLibraryRenameRecording(context, controller, item!);
      }
    case 'up':
      unawaited(controller.moveNodeStep(node.id, -1));
    case 'down':
      unawaited(controller.moveNodeStep(node.id, 1));
    case 'unfile':
      unawaited(controller.moveNode(node.id, null));
    case 'newfolder':
      await showLibraryCreateFolder(context, controller, parentId: node.id);
    case 'delete':
      if (node.isFolder) {
        await showLibraryDeleteFolder(context, controller, node);
      } else {
        await showLibraryDeleteRecording(context, controller, item!);
      }
    default:
      if (action.startsWith('move:')) {
        unawaited(
          controller.moveNode(node.id, action.substring('move:'.length)),
        );
      }
  }
}
