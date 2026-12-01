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
import 'capture_console.dart';
import 'library_actions.dart';

/// Consumer landing workspace: the capture desk beside recent transcripts.
/// Searchable history lives in [LibraryPane], hosted by the shell.
class HomeScreen extends StatelessWidget {
  const HomeScreen({super.key, required this.controller, this.onOpenSettings});

  final VoxstenController controller;

  final void Function(SettingsSection? section)? onOpenSettings;

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (context, constraints) {
        final compact = constraints.maxWidth < 600;
        final wide = constraints.maxWidth >= 1040;
        final pad = compact ? 20.0 : (wide ? 44.0 : 32.0);
        final recent = _RecentTranscripts(controller: controller);
        final capture = _CaptureStory(
          controller: controller,
          compact: compact,
          onOpenSettings: onOpenSettings,
        );
        return SingleChildScrollView(
          key: const ValueKey<String>('home-scroll'),
          padding: EdgeInsets.fromLTRB(pad, compact ? 20 : 32, pad, 40),
          child: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 1240),
              child: wide
                  ? Row(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: <Widget>[
                        Expanded(flex: 7, child: capture),
                        const SizedBox(width: 48),
                        Expanded(
                          flex: 4,
                          child: Padding(
                            padding: const EdgeInsets.only(top: 54),
                            child: recent,
                          ),
                        ),
                      ],
                    )
                  : Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: <Widget>[
                        capture,
                        const SizedBox(height: 38),
                        recent,
                      ],
                    ),
            ),
          ),
        );
      },
    );
  }
}

/// Hero copy plus the capture console; the first thing a new user sees.
class _CaptureStory extends StatelessWidget {
  const _CaptureStory({
    required this.controller,
    required this.compact,
    required this.onOpenSettings,
  });

  final VoxstenController controller;
  final bool compact;
  final void Function(SettingsSection? section)? onOpenSettings;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Row(
          children: <Widget>[
            Container(width: 28, height: 2, color: tokens.accentFill),
            const SizedBox(width: 12),
            Expanded(
              child: Text(
                controller.externalSttConfig.enabled
                    ? strings.tr(
                        'ЛОКАЛЬНАЯ ЗАПИСЬ · ВНЕШНЯЯ STT',
                        'LOCAL CAPTURE · EXTERNAL STT',
                      )
                    : strings.consumerHeroEyebrow,
                style: VxType.eyebrow(tokens, color: tokens.accentText),
              ),
            ),
          ],
        ),
        const SizedBox(height: 14),
        Text(
          strings.consumerHeroTitle,
          style: VxType.display(tokens, size: compact ? 36 : 48),
        ),
        const SizedBox(height: 12),
        ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 620),
          child: Text(
            strings.consumerHeroBody,
            style: VxType.body(
              tokens,
              size: compact ? 13 : 15,
              color: tokens.textMuted,
            ),
          ),
        ),
        const SizedBox(height: 22),
        CaptureConsole(controller: controller, onOpenSettings: onOpenSettings),
        const SizedBox(height: 14),
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            VoxIcon(
              controller.externalSttConfig.enabled
                  ? VoxIconData.upload
                  : VoxIconData.ok,
              size: 16,
              color: controller.externalSttConfig.enabled
                  ? tokens.warn
                  : tokens.ok,
            ),
            const SizedBox(width: 8),
            Expanded(
              child: Text(
                capturePrivacyDetail(
                  strings,
                  controller.externalSttConfig.enabled,
                ),
                style: VxType.small(tokens, size: 11.5),
              ),
            ),
          ],
        ),
      ],
    );
  }
}

class _RecentTranscripts extends StatelessWidget {
  const _RecentTranscripts({required this.controller});

  final VoxstenController controller;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final items = List<Transcription>.of(controller.items)
      ..sort((a, b) => b.createdMs.compareTo(a.createdMs));
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Row(
          children: <Widget>[
            Expanded(
              child: Text(
                strings.consumerRecent,
                style: VxType.headline(tokens, size: 21),
              ),
            ),
            if (items.isNotEmpty)
              VxButton.quiet(
                key: const ValueKey<String>('home-view-library'),
                dense: true,
                label: strings.consumerViewLibrary,
                onPressed: () => controller.navigateTo(PrimaryView.history),
              ),
          ],
        ),
        const SizedBox(height: 16),
        const VxRule(),
        if (items.isEmpty)
          const Padding(
            padding: EdgeInsets.symmetric(vertical: 30),
            child: _EmptyLibrary(compact: true),
          )
        else
          for (final item in items.take(5))
            TranscriptListTile(
              key: ValueKey<String>('recent-item-${item.id}'),
              item: item,
              selected: item.id == controller.selectedId,
              onTap: () => unawaited(controller.selectRecording(item.id)),
            ),
        const SizedBox(height: 18),
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            VoxIcon(
              controller.externalSttConfig.enabled
                  ? VoxIconData.upload
                  : VoxIconData.ok,
              size: 16,
              color: controller.externalSttConfig.enabled
                  ? tokens.warn
                  : tokens.ok,
            ),
            const SizedBox(width: 8),
            Expanded(
              child: Text(
                items.isEmpty
                    ? capturePrivacyDetail(
                        strings,
                        controller.externalSttConfig.enabled,
                      )
                    : capturePrivacyLabel(
                        strings,
                        controller.externalSttConfig.enabled,
                      ),
                style: VxType.small(tokens, size: 11.5),
              ),
            ),
          ],
        ),
      ],
    );
  }
}

/// Full local history with search, queue status, and direct document selection.
class LibraryPane extends StatefulWidget {
  const LibraryPane({
    super.key,
    required this.controller,
    this.showHeader = true,
  });

  final VoxstenController controller;
  final bool showHeader;

  @override
  State<LibraryPane> createState() => _LibraryPaneState();
}

class _LibraryPaneState extends State<LibraryPane> {
  late final TextEditingController _searchController;

  @override
  void initState() {
    super.initState();
    _searchController = TextEditingController(
      text: widget.controller.historyQuery,
    );
  }

  @override
  void dispose() {
    _searchController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final copy = LibraryCopy(strings);
    final controller = widget.controller;
    final searching = controller.historyQuery.trim().isNotEmpty;
    final folderId = controller.currentFolder;
    final openFolder = folderId == null
        ? null
        : controller.organization
              .where((n) => n.isFolder && n.id == folderId)
              .firstOrNull;
    if (folderId != null && openFolder == null) {
      // Folder vanished (deleted on another surface); fall back to root.
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted && controller.currentFolder == folderId) {
          controller.selectFolder(null);
        }
      });
    }
    // Search results stay global (recency order); browsing is scoped to the
    // open folder and follows the persisted sibling positions, which interleave
    // folders and recordings. ListView.builder needs a flat random-access list.
    final libraryIds = controller.items.map((item) => item.id).toSet();
    final entries = <OrganizationNode>[];
    final listedIds = <String>{};
    if (!searching) {
      final siblings =
          controller.organization.where((n) => n.parentId == folderId).toList()
            ..sort(compareOrganizationNodes);
      for (final node in siblings) {
        if (node.isFolder || libraryIds.contains(node.id)) {
          entries.add(node);
          listedIds.add(node.id);
        }
      }
    }
    final records = <Transcription>[];
    for (final item in controller.items) {
      if (listedIds.contains(item.id)) {
        continue;
      }
      // Recordings absent from the organization tree sort newest-first after
      // the positioned siblings.
      if (!searching &&
          libraryNodeFor(controller, item.id).parentId != folderId) {
        continue;
      }
      records.add(item);
    }
    records.sort((a, b) => b.createdMs.compareTo(a.createdMs));
    final recordCount = searching
        ? records.length
        : entries.where((n) => !n.isFolder).length + records.length;
    final listCount = entries.length + records.length;
    return Container(
      key: const ValueKey<String>('library-pane'),
      color: tokens.surface2,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          if (widget.showHeader) ...<Widget>[
            Padding(
              padding: const EdgeInsets.fromLTRB(22, 26, 16, 12),
              child: Row(
                children: <Widget>[
                  if (openFolder != null)
                    VxIconAction(
                      key: const ValueKey<String>('library-up'),
                      icon: VoxIconData.chevronLeft,
                      tooltip: copy.folders,
                      onPressed: () {
                        final parentId = openFolder.parentId;
                        final parentExists = controller.organization.any(
                          (n) => n.isFolder && n.id == parentId,
                        );
                        controller.selectFolder(parentExists ? parentId : null);
                      },
                    ),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: <Widget>[
                        Text(
                          openFolder?.name ?? strings.consumerLibraryTitle,
                          style: VxType.headline(tokens, size: 22),
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                        ),
                        const SizedBox(height: 5),
                        Text(
                          strings.consumerLibraryCount(recordCount),
                          style: VxType.small(tokens),
                        ),
                      ],
                    ),
                  ),
                  VxIconAction(
                    key: const ValueKey<String>('library-new-folder'),
                    icon: VoxIconData.folderPlus,
                    tooltip: copy.newFolder,
                    onPressed: () =>
                        unawaited(showLibraryCreateFolder(context, controller)),
                  ),
                  VxIconAction(
                    key: const ValueKey<String>('library-new-recording'),
                    icon: VoxIconData.plus,
                    tooltip: strings.consumerNewRecording,
                    onPressed: () => controller.navigateTo(PrimaryView.home),
                  ),
                ],
              ),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(18, 4, 18, 16),
              child: TextField(
                key: const ValueKey<String>('library-search'),
                controller: _searchController,
                onChanged: (value) =>
                    unawaited(controller.setHistoryQuery(value)),
                decoration: InputDecoration(
                  hintText: strings.consumerLibrarySearch,
                  prefixIcon: const VoxIcon(VoxIconData.search, size: 17),
                  suffixIcon: _searchController.text.isEmpty
                      ? null
                      : VxIconAction(
                          icon: VoxIconData.close,
                          tooltip: strings.actionCancel,
                          onPressed: () {
                            _searchController.clear();
                            unawaited(controller.setHistoryQuery(''));
                            setState(() {});
                          },
                        ),
                ),
              ),
            ),
            const VxRule(),
          ],
          Expanded(
            child: listCount == 0
                ? SingleChildScrollView(
                    padding: const EdgeInsets.all(24),
                    child: _EmptyLibrary(searched: searching),
                  )
                : ListView.builder(
                    key: const ValueKey<String>('library-list'),
                    padding: const EdgeInsets.symmetric(
                      horizontal: 10,
                      vertical: 12,
                    ),
                    itemCount: listCount,
                    itemBuilder: (context, index) {
                      if (index < entries.length) {
                        final node = entries[index];
                        final folder = node.isFolder ? node : null;
                        final item = folder == null
                            ? controller.items
                                  .where((e) => e.id == node.id)
                                  .firstOrNull
                            : null;
                        if (folder == null && item == null) {
                          return const SizedBox.shrink();
                        }
                        return TranscriptListTile(
                          key: ValueKey<String>('library-item-${node.id}'),
                          folder: folder,
                          item: item,
                          selected:
                              item != null && item.id == controller.selectedId,
                          onOpenFolder: folder == null
                              ? null
                              : () => controller.selectFolder(folder.id),
                          onTap: item == null
                              ? null
                              : () => unawaited(
                                  controller.selectRecording(item.id),
                                ),
                          onActions: () => unawaited(
                            showLibraryNodeActions(context, controller, node),
                          ),
                        );
                      }
                      final item = records[index - entries.length];
                      return TranscriptListTile(
                        key: ValueKey<String>('library-item-${item.id}'),
                        item: item,
                        selected: item.id == controller.selectedId,
                        onTap: () =>
                            unawaited(controller.selectRecording(item.id)),
                        onActions: () => unawaited(
                          showLibraryNodeActions(
                            context,
                            controller,
                            libraryNodeFor(controller, item.id),
                          ),
                        ),
                      );
                    },
                  ),
          ),
        ],
      ),
    );
  }
}

class TranscriptListTile extends StatelessWidget {
  const TranscriptListTile({
    super.key,
    this.item,
    this.folder,
    this.selected = false,
    this.onTap,
    this.onOpenFolder,
    this.onActions,
  }) : assert(item != null || folder != null);

  final Transcription? item;
  final OrganizationNode? folder;
  final bool selected;
  final VoidCallback? onTap;
  final VoidCallback? onOpenFolder;
  final VoidCallback? onActions;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final copy = LibraryCopy(strings);
    final node = folder;
    final activeItem = item;
    final isFolder = node != null;
    final status = activeItem == null
        ? null
        : _statusLabel(activeItem.status, strings);
    final createdMs = activeItem?.createdMs;
    final date = createdMs == null
        ? null
        : DateTime.fromMillisecondsSinceEpoch(createdMs);
    final dateLabel = date == null
        ? null
        : (strings.isRu
              ? '${date.day.toString().padLeft(2, '0')}.${date.month.toString().padLeft(2, '0')}.${date.year}'
              : '${date.month.toString().padLeft(2, '0')}/${date.day.toString().padLeft(2, '0')}/${date.year}');
    return VxPressable(
      onTap: isFolder ? (onOpenFolder ?? onTap) : onTap,
      selected: selected,
      builder: (context, state) => AnimatedContainer(
        duration: tokens.motionDuration(context),
        margin: const EdgeInsets.symmetric(vertical: 2),
        padding: const EdgeInsets.fromLTRB(14, 16, 10, 16),
        decoration: BoxDecoration(
          color: selected ? tokens.accentWash : Colors.transparent,
          borderRadius: BorderRadius.circular(10),
          border: Border(
            left: BorderSide(
              color: state.focused
                  ? tokens.focusRing
                  : (selected ? tokens.accentFill : Colors.transparent),
              width: 2,
            ),
          ),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Padding(
                  padding: const EdgeInsets.only(top: 2),
                  child: VoxIcon(
                    node != null
                        ? VoxIconData.folder
                        : (activeItem!.kind == TranscriptionKind.live
                              ? VoxIconData.mic
                              : VoxIconData.fileAudio),
                    size: 17,
                    color: selected ? tokens.accentText : tokens.textMuted,
                  ),
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: Text(
                    node != null
                        ? node.name
                        : libraryRecordingName(activeItem!, copy),
                    style: VxType.title(tokens, size: 13.5),
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                  ),
                ),
                if (onActions != null)
                  VxIconAction(
                    key: ValueKey<String>(
                      'library-item-menu-${node?.id ?? activeItem!.id}',
                    ),
                    icon: VoxIconData.chevronDown,
                    size: 30,
                    iconSize: 15,
                    tooltip: copy.itemActions,
                    onPressed: onActions,
                  )
                else
                  VoxIcon(
                    VoxIconData.chevronRight,
                    size: 15,
                    color: tokens.textFaint,
                  ),
              ],
            ),
            const SizedBox(height: 10),
            Padding(
              padding: const EdgeInsets.only(left: 27),
              child: Wrap(
                spacing: 9,
                runSpacing: 6,
                crossAxisAlignment: WrapCrossAlignment.center,
                children: <Widget>[
                  if (node != null)
                    Text(
                      copy.folderContents,
                      style: VxType.small(tokens, size: 11),
                    )
                  else ...<Widget>[
                    Text(
                      '$dateLabel · ${VoxStrings.formatTimecode(activeItem!.durationSeconds ?? 0)}',
                      style: VxType.small(tokens, size: 11),
                    ),
                    Text(
                      status!,
                      style: VxType.small(
                        tokens,
                        size: 11,
                        color: _statusColor(tokens, activeItem.status),
                      ),
                    ),
                  ],
                ],
              ),
            ),
            if (node == null &&
                activeItem!.status.isActive &&
                activeItem.totalChunks != null &&
                activeItem.totalChunks! > 0) ...<Widget>[
              const SizedBox(height: 10),
              Padding(
                padding: const EdgeInsets.only(left: 27),
                child: VxProgressLine(
                  value: activeItem.completedChunks / activeItem.totalChunks!,
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }
}

class _EmptyLibrary extends StatelessWidget {
  const _EmptyLibrary({this.compact = false, this.searched = false});

  final bool compact;
  final bool searched;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    return Column(
      crossAxisAlignment: compact
          ? CrossAxisAlignment.start
          : CrossAxisAlignment.center,
      children: <Widget>[
        VoxIcon(
          searched ? VoxIconData.search : VoxIconData.waveform,
          size: 30,
          color: tokens.textFaint,
        ),
        const SizedBox(height: 16),
        Text(
          searched
              ? strings.consumerNoSearchResults
              : strings.consumerEmptyLibraryTitle,
          style: VxType.title(tokens),
          textAlign: compact ? TextAlign.start : TextAlign.center,
        ),
        if (!searched) ...<Widget>[
          const SizedBox(height: 9),
          Text(
            strings.consumerEmptyLibraryBody,
            style: VxType.small(tokens),
            textAlign: compact ? TextAlign.start : TextAlign.center,
          ),
        ],
      ],
    );
  }
}

String _statusLabel(TranscriptionStatus status, VoxStrings strings) {
  return strings.statusText(status.wire);
}

Color _statusColor(VoxstenTokens tokens, TranscriptionStatus status) {
  return switch (status) {
    TranscriptionStatus.completed => tokens.ok,
    TranscriptionStatus.failed => tokens.danger,
    TranscriptionStatus.cancelled => tokens.textMuted,
    _ => tokens.warn,
  };
}

String transcriptPlainText(List<TranscriptSegment> segments) {
  return segments
      .map((segment) => segment.text.trim())
      .where((text) => text.isNotEmpty)
      .join('\n\n');
}

int transcriptWordCount(List<TranscriptSegment> segments) {
  return countTranscriptWords(segments);
}
