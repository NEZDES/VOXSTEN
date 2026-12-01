import '../bridge/voxsten_models.dart';

/// A single non-empty segment fragment inside a sentence group.
/// Retains reference to the source [TranscriptSegment] so no word-level
/// timestamps are invented.
class SegmentFragment {
  const SegmentFragment({
    required this.segment,
    required this.text,
    required this.key,
  });

  final TranscriptSegment segment;
  final String text;
  final String key;
}

final RegExp _sentenceEndPattern = RegExp(
  r'''[.!?…][»”"')\]]*\s*$''',
  unicode: true,
);

/// Groups consecutive [TranscriptSegment] entries into readable sentence/phrase
/// passages matching `src/lib/sentence-groups.ts`.
///
/// Grouping boundaries:
/// - Empty trimmed text is skipped.
/// - New group starts when:
///   - `previous.segment.sourceTrack != segment.sourceTrack`
///   - `(previous.segment.speakerId ?? '') != (segment.speakerId ?? '')`
///   - `gap > 2.0` seconds (`segment.startSeconds - previous.segment.endSeconds`)
///   - Current group accumulated character length `>= 240` AND previous fragment
///     ends with sentence-terminal punctuation (`/[.!?…][»”"')\]]*\s*$/u`).
List<List<SegmentFragment>> groupSentenceSegments(
  List<TranscriptSegment> segments,
) {
  final groups = <List<SegmentFragment>>[];

  for (var segmentIndex = 0; segmentIndex < segments.length; segmentIndex++) {
    final segment = segments[segmentIndex];
    final parts = <String>[segment.text];

    for (var partIndex = 0; partIndex < parts.length; partIndex++) {
      final text = parts[partIndex].trim();
      if (text.isEmpty) {
        continue;
      }

      final group = groups.isNotEmpty ? groups.last : null;
      final previous = (group != null && group.isNotEmpty) ? group.last : null;
      final item = SegmentFragment(
        segment: segment,
        text: text,
        key: '$segmentIndex:$partIndex',
      );

      final gap = previous != null
          ? segment.startSeconds - previous.segment.endSeconds
          : 0.0;

      var length = 0;
      if (group != null) {
        for (final fragment in group) {
          length += fragment.text.length + 1;
        }
      }

      final prevSpeaker = previous?.segment.speakerId ?? '';
      final currSpeaker = segment.speakerId ?? '';

      final startsNewGroup =
          group == null ||
          previous == null ||
          previous.segment.sourceTrack != segment.sourceTrack ||
          prevSpeaker != currSpeaker ||
          gap > 2.0 ||
          (length >= 240 && _sentenceEndPattern.hasMatch(previous.text));

      if (startsNewGroup) {
        groups.add(<SegmentFragment>[item]);
      } else {
        group.add(item);
      }
    }
  }

  return groups;
}

/// Organization schema version matching `src/lib/organization.ts`.
const int organizationVersion = 1;

/// Flattened tree row produced by [visibleOrganizationTree].
class VisibleOrganizationNode {
  const VisibleOrganizationNode({required this.node, required this.depth});

  final OrganizationNode node;
  final int depth;

  String get id => node.id;
  String get kind => node.kind;
  String? get parentId => node.parentId;
  String get name => node.name;
  int get position => node.position;
  bool get isFolder => node.isFolder;
}

/// Deterministic comparator for sibling [OrganizationNode] items.
int compareOrganizationNodes(OrganizationNode a, OrganizationNode b) {
  final posDiff = a.position.compareTo(b.position);
  if (posDiff != 0) {
    return posDiff;
  }
  return a.id.compareTo(b.id);
}

/// Validates folder/recording hierarchy invariants matching
/// `validateOrganization` in `src/lib/organization.ts`.
void validateOrganization(List<OrganizationNode> nodes) {
  if (nodes.length > 100000) {
    throw ArgumentError('Organization limit exceeded');
  }

  final ids = <String>{};
  final byId = <String, OrganizationNode>{};

  for (final node in nodes) {
    if (node.id.isEmpty ||
        ids.contains(node.id) ||
        node.position < 0 ||
        (node.kind != 'folder' && node.kind != 'recording')) {
      throw ArgumentError('Invalid organization node');
    }
    if (node.kind == 'folder' &&
        (node.name.trim().isEmpty || node.name.length > 256)) {
      throw ArgumentError('Invalid folder name');
    }
    ids.add(node.id);
    byId[node.id] = node;
  }

  for (final node in nodes) {
    var parent = node.parentId;
    final seen = <String>{node.id};
    while (parent != null) {
      if (seen.contains(parent)) {
        throw ArgumentError('Folder cycle');
      }
      seen.add(parent);
      final folder = byId[parent];
      if (folder == null || folder.kind != 'folder') {
        throw ArgumentError('Unknown parent folder');
      }
      parent = folder.parentId;
    }
  }
}

/// Moves node [id] under [parent] at sibling [index], preventing folder cycles
/// and normalizing sibling positions. Matches `moveNode` in
/// `src/lib/organization.ts`.
List<OrganizationNode> moveOrganizationNode(
  List<OrganizationNode> nodes,
  String id,
  String? parent,
  int index,
) {
  final targetOrig = nodes.where((n) => n.id == id).firstOrNull;
  if (targetOrig == null) {
    throw ArgumentError('Unknown item');
  }
  if (parent != null &&
      !nodes.any((node) => node.id == parent && node.kind == 'folder')) {
    throw ArgumentError('Unknown parent folder');
  }

  final visited = <String>{id};
  var ancestor = parent;
  while (ancestor != null) {
    if (visited.contains(ancestor)) {
      throw ArgumentError('Folder cycle');
    }
    visited.add(ancestor);
    ancestor = nodes.where((node) => node.id == ancestor).firstOrNull?.parentId;
  }

  final previousParent = targetOrig.parentId;
  final updatedById = <String, OrganizationNode>{
    for (final node in nodes) node.id: node,
  };

  final movedTarget = targetOrig.copyWith(
    parentId: parent,
    clearParent: parent == null,
  );
  updatedById[id] = movedTarget;

  final siblings =
      updatedById.values
          .where((node) => node.id != id && node.parentId == parent)
          .toList()
        ..sort(compareOrganizationNodes);

  final clampedIndex = index.clamp(0, siblings.length);
  siblings.insert(clampedIndex, movedTarget);

  for (var pos = 0; pos < siblings.length; pos++) {
    final sibling = siblings[pos];
    updatedById[sibling.id] = sibling.copyWith(position: pos);
  }

  if (previousParent != parent) {
    final oldSiblings =
        updatedById.values
            .where((node) => node.parentId == previousParent)
            .toList()
          ..sort(compareOrganizationNodes);
    for (var pos = 0; pos < oldSiblings.length; pos++) {
      final sibling = oldSiblings[pos];
      updatedById[sibling.id] = sibling.copyWith(position: pos);
    }
  }

  return nodes.map((n) => updatedById[n.id] ?? n).toList();
}

/// Deletes folder [id] while reparenting its direct children to the deleted
/// folder's parent. Matches `deleteFolder` in `src/lib/organization.ts`.
List<OrganizationNode> deleteOrganizationFolder(
  List<OrganizationNode> nodes,
  String id,
) {
  final folder = nodes
      .where((node) => node.id == id && node.kind == 'folder')
      .firstOrNull;
  if (folder == null) {
    throw ArgumentError('Unknown folder');
  }

  var result = List<OrganizationNode>.from(nodes);
  final children = nodes.where((node) => node.parentId == id).toList()
    ..sort(compareOrganizationNodes);

  for (final child in children) {
    result = moveOrganizationNode(
      result,
      child.id,
      folder.parentId,
      result.length,
    );
  }

  return result.where((node) => node.id != id).toList();
}

/// Renames folder [id] to [name] after trimming and validating bounds (`1..256`).
/// Matches `renameFolder` in `src/lib/organization.ts`.
List<OrganizationNode> renameOrganizationFolder(
  List<OrganizationNode> nodes,
  String id,
  String name,
) {
  final trimmed = name.trim();
  if (trimmed.isEmpty || trimmed.length > 256) {
    throw ArgumentError('Invalid folder name');
  }
  if (!nodes.any((node) => node.id == id && node.kind == 'folder')) {
    throw ArgumentError('Unknown folder');
  }
  return nodes
      .map((node) => node.id == id ? node.copyWith(name: trimmed) : node)
      .toList();
}

/// Builds the depth-annotated visible organization tree respecting [collapsed]
/// folder IDs. Matches `visibleTree` in `src/lib/organization-tree.ts`.
List<VisibleOrganizationNode> visibleOrganizationTree(
  List<OrganizationNode> nodes,
  Set<String> collapsed,
) {
  final result = <VisibleOrganizationNode>[];
  final visited = <String>{};

  void walk(String? parent, int depth) {
    final children = nodes.where((entry) => entry.parentId == parent).toList()
      ..sort(compareOrganizationNodes);
    for (final node in children) {
      if (visited.contains(node.id)) {
        continue;
      }
      visited.add(node.id);
      result.add(VisibleOrganizationNode(node: node, depth: depth));
      if (node.kind == 'folder' && !collapsed.contains(node.id)) {
        walk(node.id, depth + 1);
      }
    }
  }

  walk(null, 0);
  return result;
}

/// Classification of word tokens in [diffWords].
enum DiffKind { same, added, removed }

/// Single word diff token produced by [diffWords].
class DiffToken {
  const DiffToken({required this.word, required this.kind});

  final String word;
  final DiffKind kind;
}

final RegExp _whitespaceSplit = RegExp(r'\s+');

/// Computes case-insensitive word-level LCS diff between [baseText] and
/// [candidateText] matching `diffWords` in `src/lib/AsrCompare.svelte`.
///
/// Bounded at `a.length * b.length > 60000` to guarantee responsive UI even on
/// very long transcripts.
List<DiffToken> diffWords(String baseText, String candidateText) {
  final a = baseText
      .trim()
      .split(_whitespaceSplit)
      .where((w) => w.isNotEmpty)
      .toList();
  final b = candidateText
      .trim()
      .split(_whitespaceSplit)
      .where((w) => w.isNotEmpty)
      .toList();

  if (a.isEmpty && b.isEmpty) {
    return const <DiffToken>[];
  }

  if (a.length * b.length > 60000) {
    return b.map((word) => DiffToken(word: word, kind: DiffKind.same)).toList();
  }

  final dp = List<List<int>>.generate(
    a.length + 1,
    (_) => List<int>.filled(b.length + 1, 0),
  );

  for (var i = a.length - 1; i >= 0; i--) {
    final aLower = a[i].toLowerCase();
    for (var j = b.length - 1; j >= 0; j--) {
      if (aLower == b[j].toLowerCase()) {
        dp[i][j] = dp[i + 1][j + 1] + 1;
      } else {
        final down = dp[i + 1][j];
        final right = dp[i][j + 1];
        dp[i][j] = down >= right ? down : right;
      }
    }
  }

  final out = <DiffToken>[];
  var i = 0;
  var j = 0;
  while (i < a.length && j < b.length) {
    if (a[i].toLowerCase() == b[j].toLowerCase()) {
      out.add(DiffToken(word: b[j], kind: DiffKind.same));
      i++;
      j++;
    } else if (dp[i + 1][j] >= dp[i][j + 1]) {
      out.add(DiffToken(word: a[i], kind: DiffKind.removed));
      i++;
    } else {
      out.add(DiffToken(word: b[j], kind: DiffKind.added));
      j++;
    }
  }
  while (i < a.length) {
    out.add(DiffToken(word: a[i++], kind: DiffKind.removed));
  }
  while (j < b.length) {
    out.add(DiffToken(word: b[j++], kind: DiffKind.added));
  }
  return out;
}

/// Formats seconds into tabular `HH:MM:SS` (`00:00:00`).
String formatTimecode(double seconds) {
  if (!seconds.isFinite || seconds < 0) {
    return '00:00:00';
  }
  final totalSecs = seconds.floor();
  final hours = totalSecs ~/ 3600;
  final minutes = (totalSecs % 3600) ~/ 60;
  final secs = totalSecs % 60;
  final hh = hours.toString().padLeft(2, '0');
  final mm = minutes.toString().padLeft(2, '0');
  final ss = secs.toString().padLeft(2, '0');
  return '$hh:$mm:$ss';
}

/// Formats an optional duration in seconds into `HH:MM:SS` or `MM:SS` when `< 1h`.
String formatDurationShort(double? seconds) {
  if (seconds == null || !seconds.isFinite || seconds < 0) {
    return '00:00';
  }
  final totalSecs = seconds.floor();
  final hours = totalSecs ~/ 3600;
  final minutes = (totalSecs % 3600) ~/ 60;
  final secs = totalSecs % 60;
  final mm = minutes.toString().padLeft(2, '0');
  final ss = secs.toString().padLeft(2, '0');
  if (hours > 0) {
    final hh = hours.toString().padLeft(2, '0');
    return '$hh:$mm:$ss';
  }
  return '$mm:$ss';
}

/// Builds per-minute timeline markers from a list of passages/segments
/// matching `buildTimeline` in `src/routes/+page.svelte`.
List<TranscriptSegment> buildTimelineMarkers(List<TranscriptSegment> passages) {
  final markers = <int, TranscriptSegment>{};
  for (final passage in passages) {
    if (!passage.startSeconds.isFinite || passage.startSeconds < 0) {
      continue;
    }
    final minute = (passage.startSeconds / 60.0).floor();
    markers.putIfAbsent(minute, () => passage);
  }
  return markers.values.toList();
}

final RegExp _decisionKeywordPattern = RegExp(
  r'реш|итог|договор|сдела|нужно|задач|decid|agreed|action|todo',
  caseSensitive: false,
);

/// Checks whether a segment matches the "Решения / Key decisions" call-map filter.
bool isDecisionSegment(TranscriptSegment segment) {
  return _decisionKeywordPattern.hasMatch(segment.text);
}

/// Counts total words across [segments].
int countTranscriptWords(List<TranscriptSegment> segments) {
  var count = 0;
  for (final seg in segments) {
    final trimmed = seg.text.trim();
    if (trimmed.isEmpty) {
      continue;
    }
    count += trimmed.split(_whitespaceSplit).where((w) => w.isNotEmpty).length;
  }
  return count;
}

/// Supported audio and video extensions for file picker and drag-and-drop.
const Set<String> supportedMediaExtensions = <String>{
  'wav',
  'wave',
  'mp3',
  'mp2',
  'flac',
  'ogg',
  'oga',
  'opus',
  'webm',
  'mka',
  'mkv',
  'm4a',
  'm4b',
  'm4v',
  'mp4',
  'mov',
  'avi',
  'aac',
  'adts',
  'aif',
  'aiff',
  'aifc',
  'caf',
};

/// Returns true if [path] has a supported audio/video extension.
bool isSupportedMediaPath(String path) {
  final dot = path.lastIndexOf('.');
  if (dot < 0 || dot == path.length - 1) {
    return false;
  }
  final ext = path.substring(dot + 1).trim().toLowerCase();
  return supportedMediaExtensions.contains(ext);
}
