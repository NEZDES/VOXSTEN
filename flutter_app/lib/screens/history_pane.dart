import 'package:flutter/material.dart';

import '../bridge/voxsten_models.dart';
import '../l10n/strings.dart';
import '../state/transcript_helpers.dart';
import '../state/voxsten_controller.dart';
import '../theme/voxsten_tokens.dart';
import '../widgets/vox_dialogs.dart';
import '../widgets/vox_icons.dart';
import '../widgets/vox_primitives.dart';

/// Left editorial archive & organization tree rail (`HistoryPane`).
///
/// Supports:
/// - Full-text & filename search
/// - Hierarchical folders (`visibleOrganizationTree`) with expand/collapse
/// - Drag-and-drop AND keyboard/dialog move (`Переместить в папку…`, `Выше`, `Ниже`)
/// - Rename folder / recording, delete folder keeping children, delete recording
/// - Non-color-only status indicators (icon + text) & chunk progress
class HistoryPane extends StatefulWidget {
  const HistoryPane({
    super.key,
    required this.controller,
    this.searchFocusNode,
  });

  final VoxstenController controller;
  final FocusNode? searchFocusNode;

  @override
  State<HistoryPane> createState() => _HistoryPaneState();
}

class _HistoryPaneState extends State<HistoryPane> {
  final TextEditingController _searchController = TextEditingController();

  VoxstenController get _ctrl => widget.controller;

  @override
  void initState() {
    super.initState();
    _searchController.text = _ctrl.historyQuery;
  }

  @override
  void dispose() {
    _searchController.dispose();
    super.dispose();
  }

  Future<void> _showCreateFolderDialog() async {
    final strings = VoxStrings.of(context);
    final tokens = context.voxTokens;
    final nameCtrl = TextEditingController();

    final createdName = await VoxDialog.show<String>(
      context: context,
      title: strings.folderNewAction,
      icon: VoxIconData.folderPlus,
      child: TextField(
        controller: nameCtrl,
        autofocus: true,
        style: TextStyle(fontSize: 13.5, color: tokens.text),
        decoration: InputDecoration(
          hintText: strings.folderNamePlaceholder,
          hintStyle: TextStyle(color: tokens.textMuted),
          filled: true,
          fillColor: tokens.surface2,
          enabledBorder: OutlineInputBorder(
            borderRadius: BorderRadius.circular(tokens.radiusSm),
            borderSide: BorderSide(color: tokens.border),
          ),
          focusedBorder: OutlineInputBorder(
            borderRadius: BorderRadius.circular(tokens.radiusSm),
            borderSide: BorderSide(color: tokens.focusRing, width: 2.0),
          ),
        ),
        onSubmitted: (val) => Navigator.of(context).pop(val),
      ),
      actions: <Widget>[
        VoxButton.secondary(
          label: strings.actionCancel,
          onPressed: () => Navigator.of(context).pop(),
        ),
        VoxButton.primary(
          label: strings.actionSave,
          icon: VoxIconData.check,
          onPressed: () => Navigator.of(context).pop(nameCtrl.text),
        ),
      ],
    );

    if (createdName != null && createdName.trim().isNotEmpty) {
      await _ctrl.createFolder(createdName);
    }
  }

  Future<void> _showRenameNodeDialog(OrganizationNode node) async {
    final strings = VoxStrings.of(context);
    final tokens = context.voxTokens;
    final item = node.isFolder
        ? null
        : _ctrl.items.where((e) => e.id == node.id).firstOrNull;
    final currentName = node.isFolder
        ? node.name
        : (item?.sourceFilename ?? node.name);
    final nameCtrl = TextEditingController(text: currentName);

    final nextName = await VoxDialog.show<String>(
      context: context,
      title: node.isFolder
          ? strings.folderRenameAction
          : strings.transcriptRenameAction,
      icon: node.isFolder ? VoxIconData.folder : VoxIconData.transcript,
      child: TextField(
        controller: nameCtrl,
        autofocus: true,
        style: TextStyle(fontSize: 13.5, color: tokens.text),
        decoration: InputDecoration(
          filled: true,
          fillColor: tokens.surface2,
          enabledBorder: OutlineInputBorder(
            borderRadius: BorderRadius.circular(tokens.radiusSm),
            borderSide: BorderSide(color: tokens.border),
          ),
          focusedBorder: OutlineInputBorder(
            borderRadius: BorderRadius.circular(tokens.radiusSm),
            borderSide: BorderSide(color: tokens.focusRing, width: 2.0),
          ),
        ),
        onSubmitted: (val) => Navigator.of(context).pop(val),
      ),
      actions: <Widget>[
        VoxButton.secondary(
          label: strings.actionCancel,
          onPressed: () => Navigator.of(context).pop(),
        ),
        VoxButton.primary(
          label: strings.actionSave,
          icon: VoxIconData.check,
          onPressed: () => Navigator.of(context).pop(nameCtrl.text),
        ),
      ],
    );

    if (nextName != null && nextName.trim().isNotEmpty) {
      if (node.isFolder) {
        await _ctrl.renameFolder(node.id, nextName);
      } else {
        await _ctrl.renameRecording(node.id, nextName);
      }
    }
  }

  Future<void> _showMoveNodeDialog(OrganizationNode node) async {
    final strings = VoxStrings.of(context);
    final tokens = context.voxTokens;
    final folders =
        _ctrl.organization.where((n) => n.isFolder && n.id != node.id).toList()
          ..sort(compareOrganizationNodes);

    await VoxDialog.show<void>(
      context: context,
      title: _ctrl.tr('Действия с элементом', 'Item Actions'),
      subtitle: node.name,
      icon: node.isFolder ? VoxIconData.folder : VoxIconData.fileAudio,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          Row(
            children: <Widget>[
              Expanded(
                child: VoxButton.secondary(
                  icon: VoxIconData.chevronUp,
                  label: _ctrl.tr('Выше', 'Move Up'),
                  onPressed: () {
                    Navigator.of(context).pop();
                    _ctrl.moveNodeStep(node.id, -1);
                  },
                ),
              ),
              const SizedBox(width: VoxstenTokens.space8),
              Expanded(
                child: VoxButton.secondary(
                  icon: VoxIconData.chevronDown,
                  label: _ctrl.tr('Ниже', 'Move Down'),
                  onPressed: () {
                    Navigator.of(context).pop();
                    _ctrl.moveNodeStep(node.id, 1);
                  },
                ),
              ),
            ],
          ),
          const SizedBox(height: VoxstenTokens.space8),
          VoxButton.secondary(
            icon: VoxIconData.proofread,
            label: _ctrl.tr('Переименовать…', 'Rename…'),
            onPressed: () {
              Navigator.of(context).pop();
              _showRenameNodeDialog(node);
            },
          ),
          const SizedBox(height: VoxstenTokens.space12),
          Text(
            _ctrl.tr('Переместить в папку…', 'Move to folder…'),
            style: TextStyle(
              fontSize: 12.0,
              fontWeight: FontWeight.w600,
              color: tokens.textMuted,
            ),
          ),
          const SizedBox(height: VoxstenTokens.space4),
          VoxButton.ghost(
            icon: VoxIconData.folderOpen,
            label: strings.folderUnfiled,
            onPressed: node.parentId == null
                ? null
                : () {
                    Navigator.of(context).pop();
                    _ctrl.moveNode(node.id, null);
                  },
          ),
          for (final folder in folders)
            VoxButton.ghost(
              icon: VoxIconData.folder,
              label: folder.name,
              onPressed: node.parentId == folder.id
                  ? null
                  : () {
                      Navigator.of(context).pop();
                      _ctrl.moveNode(node.id, folder.id);
                    },
            ),
        ],
      ),
      actions: <Widget>[
        if (node.isFolder)
          VoxButton.destructive(
            icon: VoxIconData.trash,
            label: strings.folderDeleteAction,
            onPressed: () {
              Navigator.of(context).pop();
              _confirmDeleteFolder(node);
            },
          )
        else
          VoxButton.destructive(
            icon: VoxIconData.trash,
            label: strings.actionDeleteRecording,
            onPressed: () {
              Navigator.of(context).pop();
              final rec = _ctrl.items.where((e) => e.id == node.id).firstOrNull;
              if (rec != null) {
                _confirmDeleteRecording(rec);
              }
            },
          ),
        VoxButton.secondary(
          label: strings.actionClose,
          onPressed: () => Navigator.of(context).pop(),
        ),
      ],
    );
  }

  Future<void> _confirmDeleteFolder(OrganizationNode folder) async {
    final strings = VoxStrings.of(context);
    final tokens = context.voxTokens;
    final confirmed = await VoxDialog.show<bool>(
      context: context,
      title: strings.folderDeleteAction,
      subtitle: folder.name,
      icon: VoxIconData.trash,
      child: Text(
        _ctrl.tr(
          'Папка будет удалена, а все вложенные записи и подпапки перейдут на уровень выше.',
          'The folder will be removed while all nested recordings and subfolders are preserved in the parent level.',
        ),
        style: TextStyle(fontSize: 13.0, color: tokens.text, height: 1.4),
      ),
      actions: <Widget>[
        VoxButton.secondary(
          label: strings.actionCancel,
          onPressed: () => Navigator.of(context).pop(false),
        ),
        VoxButton.destructive(
          label: strings.folderDeleteAction,
          icon: VoxIconData.trash,
          onPressed: () => Navigator.of(context).pop(true),
        ),
      ],
    );
    if (confirmed == true) {
      await _ctrl.deleteFolderKeepingRecordings(folder.id);
    }
  }

  Future<void> _confirmDeleteRecording(Transcription item) async {
    if (item.status.isActive) {
      _ctrl.setError(
        _ctrl.tr(
          'Активную задачу нельзя удалить.',
          'An active task cannot be deleted.',
        ),
      );
      return;
    }
    final strings = VoxStrings.of(context);
    final tokens = context.voxTokens;
    final confirmed = await VoxDialog.show<bool>(
      context: context,
      title: strings.confirmDeleteRecordingTitle,
      subtitle: item.sourceFilename,
      icon: VoxIconData.trash,
      child: Text(
        strings.confirmDeleteRecordingBody,
        style: TextStyle(fontSize: 13.0, color: tokens.text, height: 1.4),
      ),
      actions: <Widget>[
        VoxButton.secondary(
          label: strings.actionCancel,
          onPressed: () => Navigator.of(context).pop(false),
        ),
        VoxButton.destructive(
          label: strings.actionDeleteRecording,
          icon: VoxIconData.trash,
          onPressed: () => Navigator.of(context).pop(true),
        ),
      ],
    );
    if (confirmed == true) {
      await _ctrl.deleteRecording(item.id);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);

    final itemById = <String, Transcription>{
      for (final item in _ctrl.items) item.id: item,
    };

    final queryActive = _ctrl.historyQuery.trim().isNotEmpty;
    final visibleRows =
        visibleOrganizationTree(
          _ctrl.organization,
          _ctrl.collapsedFolders,
        ).where((row) {
          if (row.isFolder) {
            return true;
          }
          return itemById.containsKey(row.id);
        }).toList();

    return Container(
      color: tokens.surface2,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          // Search Bar + Create Folder Button
          Padding(
            padding: const EdgeInsets.all(VoxstenTokens.space12),
            child: Row(
              children: <Widget>[
                Expanded(
                  child: SizedBox(
                    height: VoxstenTokens.controlHeight,
                    child: TextField(
                      controller: _searchController,
                      focusNode: widget.searchFocusNode,
                      onChanged: _ctrl.setHistoryQuery,
                      style: TextStyle(fontSize: 13.0, color: tokens.text),
                      decoration: InputDecoration(
                        hintText: strings.historySearchPlaceholder,
                        hintStyle: TextStyle(
                          fontSize: 12.0,
                          color: tokens.textMuted,
                        ),
                        prefixIcon: Padding(
                          padding: const EdgeInsets.all(9.0),
                          child: VoxIcon(
                            VoxIconData.search,
                            size: 14.0,
                            color: tokens.textMuted,
                          ),
                        ),
                        prefixIconConstraints: const BoxConstraints(
                          minWidth: 32.0,
                          minHeight: 32.0,
                        ),
                        suffixIcon: queryActive
                            ? GestureDetector(
                                onTap: () {
                                  _searchController.clear();
                                  _ctrl.setHistoryQuery('');
                                },
                                child: Padding(
                                  padding: const EdgeInsets.all(9.0),
                                  child: VoxIcon(
                                    VoxIconData.close,
                                    size: 13.0,
                                    color: tokens.textMuted,
                                  ),
                                ),
                              )
                            : null,
                        filled: true,
                        fillColor: tokens.surface,
                        contentPadding: const EdgeInsets.symmetric(
                          horizontal: VoxstenTokens.space8,
                          vertical: 6.0,
                        ),
                        enabledBorder: OutlineInputBorder(
                          borderRadius: BorderRadius.circular(tokens.radiusSm),
                          borderSide: BorderSide(color: tokens.border),
                        ),
                        focusedBorder: OutlineInputBorder(
                          borderRadius: BorderRadius.circular(tokens.radiusSm),
                          borderSide: BorderSide(
                            color: tokens.focusRing,
                            width: 2.0,
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
                const SizedBox(width: VoxstenTokens.space8),
                VoxIconButton(
                  icon: VoxIconData.folderPlus,
                  variant: VoxButtonVariant.secondary,
                  tooltip: strings.folderNewAction,
                  onPressed: _showCreateFolderDialog,
                ),
              ],
            ),
          ),

          // Root folder drop target & Tree List
          Expanded(
            child: DragTarget<String>(
              onWillAcceptWithDetails: (details) => details.data.isNotEmpty,
              onAcceptWithDetails: (details) =>
                  _ctrl.moveNode(details.data, null),
              builder: (context, candidateData, rejectedData) {
                if (visibleRows.isEmpty) {
                  return Padding(
                    padding: const EdgeInsets.all(VoxstenTokens.space16),
                    child: VoxEmptyState(
                      compact: true,
                      icon: VoxIconData.history,
                      title: strings.emptyHistoryTitle,
                      subtitle: strings.emptyHistorySubtitle,
                    ),
                  );
                }

                return ListView.builder(
                  padding: const EdgeInsets.symmetric(
                    horizontal: VoxstenTokens.space8,
                    vertical: VoxstenTokens.space4,
                  ),
                  itemCount: visibleRows.length,
                  itemBuilder: (context, index) {
                    final row = visibleRows[index];
                    if (row.isFolder) {
                      return _buildFolderTreeRow(row, tokens, strings);
                    }
                    final item = itemById[row.id];
                    if (item == null) {
                      return const SizedBox.shrink();
                    }
                    return _buildRecordingTreeRow(row, item, tokens, strings);
                  },
                );
              },
            ),
          ),

          // Footer Open Files Action
          Container(
            padding: const EdgeInsets.all(VoxstenTokens.space12),
            decoration: BoxDecoration(
              border: Border(top: BorderSide(color: tokens.border)),
            ),
            child: VoxButton.secondary(
              expand: true,
              icon: VoxIconData.folderOpen,
              label: strings.homeOpenFilesButton,
              onPressed: _ctrl.pickAndEnqueueMediaFiles,
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildFolderTreeRow(
    VisibleOrganizationNode row,
    VoxstenTokens tokens,
    VoxStrings strings,
  ) {
    final isCollapsed = _ctrl.collapsedFolders.contains(row.id);
    final isSelected = _ctrl.currentFolder == row.id;
    final indent = (row.depth * 14.0).clamp(0.0, 84.0);

    return DragTarget<String>(
      onWillAcceptWithDetails: (details) =>
          details.data.isNotEmpty && details.data != row.id,
      onAcceptWithDetails: (details) => _ctrl.moveNode(details.data, row.id),
      builder: (context, candidateData, _) {
        final isDropHover = candidateData.isNotEmpty;
        return Draggable<String>(
          data: row.id,
          feedback: Material(
            color: Colors.transparent,
            child: Container(
              padding: const EdgeInsets.symmetric(
                horizontal: VoxstenTokens.space12,
                vertical: VoxstenTokens.space8,
              ),
              decoration: BoxDecoration(
                color: tokens.surface,
                borderRadius: BorderRadius.circular(tokens.radiusSm),
                border: Border.all(color: tokens.accentFill),
              ),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[
                  VoxIcon(
                    VoxIconData.folder,
                    size: 14.0,
                    color: tokens.accentText,
                  ),
                  const SizedBox(width: 6.0),
                  Text(
                    row.name,
                    style: TextStyle(
                      fontSize: 12.5,
                      fontWeight: FontWeight.w600,
                      color: tokens.text,
                    ),
                  ),
                ],
              ),
            ),
          ),
          child: Padding(
            padding: EdgeInsets.only(left: indent, bottom: 2.0),
            child: Container(
              decoration: isDropHover
                  ? BoxDecoration(
                      borderRadius: BorderRadius.circular(tokens.radiusSm),
                      border: Border.all(color: tokens.accentHover, width: 1.5),
                    )
                  : null,
              child: GestureDetector(
                behavior: HitTestBehavior.opaque,
                onTap: () => _ctrl.selectFolder(row.id),
                onDoubleTap: () => _showRenameNodeDialog(row.node),
                onSecondaryTap: () => _showMoveNodeDialog(row.node),
                child: Container(
                  padding: const EdgeInsets.symmetric(
                    horizontal: VoxstenTokens.space8,
                    vertical: 6.0,
                  ),
                  decoration: BoxDecoration(
                    color: isSelected
                        ? tokens.accentFill.withValues(
                            alpha: tokens.isDark ? 0.18 : 0.10,
                          )
                        : Colors.transparent,
                    borderRadius: BorderRadius.circular(tokens.radiusSm),
                  ),
                  child: Row(
                    children: <Widget>[
                      VoxIconButton(
                        size: 24.0,
                        iconSize: 12.0,
                        icon: isCollapsed
                            ? VoxIconData.chevronRight
                            : VoxIconData.chevronDown,
                        tooltip: isCollapsed
                            ? _ctrl.tr('Развернуть папку', 'Expand folder')
                            : _ctrl.tr('Свернуть папку', 'Collapse folder'),
                        onPressed: () => _ctrl.toggleFolderCollapsed(row.id),
                      ),
                      const SizedBox(width: 4.0),
                      VoxIcon(
                        isCollapsed
                            ? VoxIconData.folder
                            : VoxIconData.folderOpen,
                        size: 15.0,
                        color: isSelected
                            ? tokens.accentText
                            : tokens.textMuted,
                      ),
                      const SizedBox(width: 6.0),
                      Expanded(
                        child: Text(
                          row.name,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: TextStyle(
                            fontSize: 12.5,
                            fontWeight: FontWeight.w600,
                            color: isSelected ? tokens.accentText : tokens.text,
                          ),
                        ),
                      ),
                      VoxIconButton(
                        size: 24.0,
                        iconSize: 12.0,
                        icon: VoxIconData.tune,
                        tooltip: strings.folderMoveToLabel,
                        onPressed: () => _showMoveNodeDialog(row.node),
                      ),
                      VoxIconButton(
                        size: 24.0,
                        iconSize: 12.0,
                        icon: VoxIconData.trash,
                        tooltip: strings.folderDeleteAction,
                        onPressed: () => _confirmDeleteFolder(row.node),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          ),
        );
      },
    );
  }

  Widget _buildRecordingTreeRow(
    VisibleOrganizationNode row,
    Transcription item,
    VoxstenTokens tokens,
    VoxStrings strings,
  ) {
    final isSelected = _ctrl.selectedId == item.id;
    final indent = (row.depth * 14.0).clamp(0.0, 84.0);
    final (statusBadge, progressRatio) = _buildStatusBadgeAndProgress(
      item,
      strings,
    );
    final createdDate = DateTime.fromMillisecondsSinceEpoch(item.createdMs);
    final dateStr =
        '${createdDate.day.toString().padLeft(2, '0')}.${createdDate.month.toString().padLeft(2, '0')}.${createdDate.year}';

    return DragTarget<String>(
      onWillAcceptWithDetails: (details) =>
          details.data.isNotEmpty && details.data != item.id,
      onAcceptWithDetails: (details) =>
          _ctrl.moveNode(details.data, row.parentId, index: row.position),
      builder: (context, candidateData, _) {
        return Draggable<String>(
          data: item.id,
          feedback: Material(
            color: Colors.transparent,
            child: Container(
              padding: const EdgeInsets.symmetric(
                horizontal: VoxstenTokens.space12,
                vertical: VoxstenTokens.space8,
              ),
              decoration: BoxDecoration(
                color: tokens.surface,
                borderRadius: BorderRadius.circular(tokens.radiusSm),
                border: Border.all(color: tokens.accentFill),
              ),
              child: Text(
                item.sourceFilename,
                style: TextStyle(
                  fontSize: 12.5,
                  fontWeight: FontWeight.w600,
                  color: tokens.text,
                ),
              ),
            ),
          ),
          child: Padding(
            padding: EdgeInsets.only(left: indent, bottom: 3.0),
            child: GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTap: () => _ctrl.selectRecording(item.id),
              onDoubleTap: () => _showRenameNodeDialog(row.node),
              onSecondaryTap: () => _showMoveNodeDialog(row.node),
              child: Container(
                padding: const EdgeInsets.symmetric(
                  horizontal: VoxstenTokens.space8,
                  vertical: 7.0,
                ),
                decoration: BoxDecoration(
                  color: isSelected
                      ? tokens.accentFill.withValues(
                          alpha: tokens.isDark ? 0.22 : 0.10,
                        )
                      : Colors.transparent,
                  borderRadius: BorderRadius.circular(tokens.radiusSm),
                  border: Border.all(
                    color: isSelected
                        ? tokens.accentFill.withValues(alpha: 0.7)
                        : Colors.transparent,
                  ),
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  mainAxisSize: MainAxisSize.min,
                  children: <Widget>[
                    Row(
                      children: <Widget>[
                        if (isSelected) ...<Widget>[
                          Container(
                            width: 3.0,
                            height: 22.0,
                            decoration: BoxDecoration(
                              color: tokens.accentHover,
                              borderRadius: BorderRadius.circular(1.5),
                            ),
                          ),
                          const SizedBox(width: 6.0),
                        ],
                        VoxIcon(
                          item.kind == TranscriptionKind.live
                              ? VoxIconData.mic
                              : VoxIconData.fileAudio,
                          size: 14.0,
                          color: isSelected
                              ? tokens.accentText
                              : tokens.textMuted,
                        ),
                        const SizedBox(width: 6.0),
                        Expanded(
                          child: Text(
                            item.sourceFilename,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: TextStyle(
                              fontSize: 12.5,
                              fontWeight: isSelected
                                  ? FontWeight.w600
                                  : FontWeight.w500,
                              color: isSelected
                                  ? tokens.accentText
                                  : tokens.text,
                            ),
                          ),
                        ),
                        VoxIconButton(
                          size: 24.0,
                          iconSize: 12.0,
                          icon: VoxIconData.tune,
                          tooltip: strings.folderMoveToLabel,
                          onPressed: () => _showMoveNodeDialog(row.node),
                        ),
                        VoxIconButton(
                          size: 24.0,
                          iconSize: 12.0,
                          icon: VoxIconData.trash,
                          tooltip: strings.actionDeleteRecording,
                          onPressed: () => _confirmDeleteRecording(item),
                        ),
                      ],
                    ),
                    const SizedBox(height: 4.0),
                    Row(
                      mainAxisAlignment: MainAxisAlignment.spaceBetween,
                      children: <Widget>[
                        Flexible(child: statusBadge),
                        const SizedBox(width: 6.0),
                        Text(
                          dateStr,
                          style: tokens.tabularMonoStyle(
                            fontSize: 10.5,
                            color: tokens.textMuted,
                          ),
                        ),
                      ],
                    ),
                    if (progressRatio != null) ...<Widget>[
                      const SizedBox(height: 4.0),
                      ClipRRect(
                        borderRadius: BorderRadius.circular(2.0),
                        child: LinearProgressIndicator(
                          value: progressRatio,
                          minHeight: 3.0,
                          backgroundColor: tokens.border,
                          color: tokens.accentHover,
                        ),
                      ),
                    ],
                  ],
                ),
              ),
            ),
          ),
        );
      },
    );
  }

  (Widget badge, double? progress) _buildStatusBadgeAndProgress(
    Transcription item,
    VoxStrings strings,
  ) {
    switch (item.status) {
      case TranscriptionStatus.completed:
        return (
          VoxBadge(
            label:
                '${strings.statusCompleted} · ${formatDurationShort(item.durationSeconds)}',
            tone: VoxBadgeTone.ok,
            icon: VoxIconData.ok,
            monospace: true,
          ),
          null,
        );
      case TranscriptionStatus.queued:
        return (
          VoxBadge(
            label: strings.statusQueued,
            tone: VoxBadgeTone.neutral,
            icon: VoxIconData.clock,
          ),
          null,
        );
      case TranscriptionStatus.preparing:
        return (
          VoxBadge(
            label: strings.statusPreparing,
            tone: VoxBadgeTone.accent,
            icon: VoxIconData.waveform,
          ),
          null,
        );
      case TranscriptionStatus.transcribing:
        final total = item.totalChunks ?? 0;
        final done = item.completedChunks;
        final progress = total > 0 ? (done / total).clamp(0.0, 1.0) : null;
        final label = total > 0
            ? '${strings.statusTranscribing} $done/$total'
            : strings.statusTranscribing;
        return (
          VoxBadge(
            label: label,
            tone: VoxBadgeTone.accent,
            icon: VoxIconData.waveform,
          ),
          progress,
        );
      case TranscriptionStatus.failed:
        return (
          VoxBadge(
            label: strings.statusFailed,
            tone: VoxBadgeTone.danger,
            icon: VoxIconData.error,
          ),
          null,
        );
      case TranscriptionStatus.cancelled:
        return (
          VoxBadge(
            label: strings.statusCancelled,
            tone: VoxBadgeTone.warn,
            icon: VoxIconData.warning,
          ),
          null,
        );
      case TranscriptionStatus.interrupted:
        return (
          VoxBadge(
            label: strings.statusInterrupted,
            tone: VoxBadgeTone.warn,
            icon: VoxIconData.warning,
          ),
          null,
        );
      case TranscriptionStatus.unknown:
        return (
          VoxBadge(
            label: item.rawStatus ?? strings.statusUnknown,
            tone: VoxBadgeTone.neutral,
            icon: VoxIconData.info,
          ),
          null,
        );
    }
  }
}
