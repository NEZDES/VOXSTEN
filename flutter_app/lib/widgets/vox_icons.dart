import 'dart:math' as math;

import 'package:flutter/widgets.dart';

import '../theme/voxsten_tokens.dart';

/// Geometric vector icon identifiers drawn via [CustomPainter].
///
/// Since `uses-material-design: false` omits `MaterialIcons-Regular.otf`,
/// VØXSTEN never uses `Icons.*` and instead renders crisp 1.5px stroke paths.
enum VoxIconData {
  home,
  mic,
  micOff,
  systemAudio,
  appWindow,
  fileAudio,
  folder,
  folderPlus,
  folderOpen,
  history,
  transcript,
  summary,
  proofread,
  compare,
  drive,
  settings,
  tune,
  sidebar,
  chevronLeft,
  chevronRight,
  chevronDown,
  chevronUp,
  record,
  play,
  pause,
  stop,
  volume,
  volumeMute,
  waveform,
  plus,
  close,
  check,
  search,
  refresh,
  copy,
  download,
  upload,
  trash,
  externalLink,
  folderReveal,
  merge,
  diarize,
  gpu,
  key,
  diagnostics,
  ok,
  warning,
  error,
  info,
  clock,
}

/// Ergonomic alias so callers can write `VoxIcons.mic` or `VoxIconData.mic`.
abstract final class VoxIcons {
  static const VoxIconData home = VoxIconData.home;
  static const VoxIconData mic = VoxIconData.mic;
  static const VoxIconData micOff = VoxIconData.micOff;
  static const VoxIconData systemAudio = VoxIconData.systemAudio;
  static const VoxIconData appWindow = VoxIconData.appWindow;
  static const VoxIconData fileAudio = VoxIconData.fileAudio;
  static const VoxIconData folder = VoxIconData.folder;
  static const VoxIconData folderPlus = VoxIconData.folderPlus;
  static const VoxIconData folderOpen = VoxIconData.folderOpen;
  static const VoxIconData history = VoxIconData.history;
  static const VoxIconData transcript = VoxIconData.transcript;
  static const VoxIconData summary = VoxIconData.summary;
  static const VoxIconData proofread = VoxIconData.proofread;
  static const VoxIconData compare = VoxIconData.compare;
  static const VoxIconData drive = VoxIconData.drive;
  static const VoxIconData settings = VoxIconData.settings;
  static const VoxIconData tune = VoxIconData.tune;
  static const VoxIconData sidebar = VoxIconData.sidebar;
  static const VoxIconData chevronLeft = VoxIconData.chevronLeft;
  static const VoxIconData chevronRight = VoxIconData.chevronRight;
  static const VoxIconData chevronDown = VoxIconData.chevronDown;
  static const VoxIconData chevronUp = VoxIconData.chevronUp;
  static const VoxIconData record = VoxIconData.record;
  static const VoxIconData play = VoxIconData.play;
  static const VoxIconData pause = VoxIconData.pause;
  static const VoxIconData stop = VoxIconData.stop;
  static const VoxIconData volume = VoxIconData.volume;
  static const VoxIconData volumeMute = VoxIconData.volumeMute;
  static const VoxIconData waveform = VoxIconData.waveform;
  static const VoxIconData plus = VoxIconData.plus;
  static const VoxIconData close = VoxIconData.close;
  static const VoxIconData check = VoxIconData.check;
  static const VoxIconData search = VoxIconData.search;
  static const VoxIconData refresh = VoxIconData.refresh;
  static const VoxIconData copy = VoxIconData.copy;
  static const VoxIconData download = VoxIconData.download;
  static const VoxIconData upload = VoxIconData.upload;
  static const VoxIconData trash = VoxIconData.trash;
  static const VoxIconData externalLink = VoxIconData.externalLink;
  static const VoxIconData folderReveal = VoxIconData.folderReveal;
  static const VoxIconData merge = VoxIconData.merge;
  static const VoxIconData diarize = VoxIconData.diarize;
  static const VoxIconData gpu = VoxIconData.gpu;
  static const VoxIconData key = VoxIconData.key;
  static const VoxIconData diagnostics = VoxIconData.diagnostics;
  static const VoxIconData ok = VoxIconData.ok;
  static const VoxIconData warning = VoxIconData.warning;
  static const VoxIconData error = VoxIconData.error;
  static const VoxIconData info = VoxIconData.info;
  static const VoxIconData clock = VoxIconData.clock;
}

/// Crisp 1.5px stroke geometric vector icon rendered via [CustomPainter].
class VoxIcon extends StatelessWidget {
  const VoxIcon(
    this.icon, {
    super.key,
    this.size = 16.0,
    this.color,
    this.strokeWidth = 1.5,
    this.semanticLabel,
  });

  final VoxIconData icon;
  final double size;
  final Color? color;
  final double strokeWidth;
  final String? semanticLabel;

  @override
  Widget build(BuildContext context) {
    final resolvedColor =
        color ?? IconTheme.of(context).color ?? context.voxTokens.text;
    final box = SizedBox(
      width: size,
      height: size,
      child: CustomPaint(
        painter: _VoxIconPainter(
          icon: icon,
          color: resolvedColor,
          strokeWidth: strokeWidth,
        ),
      ),
    );
    if (semanticLabel == null || semanticLabel!.isEmpty) {
      return ExcludeSemantics(child: box);
    }
    return Semantics(label: semanticLabel, image: true, child: box);
  }
}

class _VoxIconPainter extends CustomPainter {
  const _VoxIconPainter({
    required this.icon,
    required this.color,
    required this.strokeWidth,
  });

  final VoxIconData icon;
  final Color color;
  final double strokeWidth;

  @override
  void paint(Canvas canvas, Size size) {
    if (size.isEmpty) {
      return;
    }
    // Normalized 16x16 coordinate grid.
    final scale = math.min(size.width, size.height) / 16.0;
    canvas.save();
    canvas.scale(scale, scale);

    final stroke = Paint()
      ..isAntiAlias = true
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeWidth = strokeWidth
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;

    final fill = Paint()
      ..isAntiAlias = true
      ..color = color
      ..style = PaintingStyle.fill;

    switch (icon) {
      case VoxIconData.home:
        final path = Path()
          ..moveTo(2.5, 7.2)
          ..lineTo(8.0, 2.5)
          ..lineTo(13.5, 7.2)
          ..lineTo(13.5, 13.5)
          ..lineTo(2.5, 13.5)
          ..close();
        canvas.drawPath(path, stroke);
        canvas.drawLine(
          const Offset(6.5, 13.5),
          const Offset(6.5, 9.5),
          stroke,
        );
        canvas.drawLine(
          const Offset(9.5, 13.5),
          const Offset(9.5, 9.5),
          stroke,
        );

      case VoxIconData.mic:
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            const Rect.fromLTWH(5.75, 2.0, 4.5, 7.0),
            const Radius.circular(2.25),
          ),
          stroke,
        );
        canvas.drawArc(
          const Rect.fromLTWH(3.5, 4.5, 9.0, 7.0),
          0,
          math.pi,
          false,
          stroke,
        );
        canvas.drawLine(
          const Offset(8.0, 11.5),
          const Offset(8.0, 14.0),
          stroke,
        );
        canvas.drawLine(
          const Offset(5.5, 14.0),
          const Offset(10.5, 14.0),
          stroke,
        );

      case VoxIconData.micOff:
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            const Rect.fromLTWH(5.75, 2.0, 4.5, 7.0),
            const Radius.circular(2.25),
          ),
          stroke,
        );
        canvas.drawArc(
          const Rect.fromLTWH(3.5, 4.5, 9.0, 7.0),
          0,
          math.pi,
          false,
          stroke,
        );
        canvas.drawLine(
          const Offset(2.5, 2.5),
          const Offset(13.5, 13.5),
          stroke,
        );

      case VoxIconData.systemAudio:
      case VoxIconData.volume:
        final speaker = Path()
          ..moveTo(2.5, 6.2)
          ..lineTo(5.2, 6.2)
          ..lineTo(8.5, 3.5)
          ..lineTo(8.5, 12.5)
          ..lineTo(5.2, 9.8)
          ..lineTo(2.5, 9.8)
          ..close();
        canvas.drawPath(speaker, stroke);
        canvas.drawArc(
          const Rect.fromLTWH(8.5, 5.2, 3.2, 5.6),
          -math.pi / 3,
          2 * math.pi / 3,
          false,
          stroke,
        );
        canvas.drawArc(
          const Rect.fromLTWH(9.2, 3.4, 5.0, 9.2),
          -math.pi / 3,
          2 * math.pi / 3,
          false,
          stroke,
        );

      case VoxIconData.volumeMute:
        final speaker = Path()
          ..moveTo(2.5, 6.2)
          ..lineTo(5.2, 6.2)
          ..lineTo(8.5, 3.5)
          ..lineTo(8.5, 12.5)
          ..lineTo(5.2, 9.8)
          ..lineTo(2.5, 9.8)
          ..close();
        canvas.drawPath(speaker, stroke);
        canvas.drawLine(
          const Offset(10.8, 6.2),
          const Offset(13.8, 9.8),
          stroke,
        );
        canvas.drawLine(
          const Offset(13.8, 6.2),
          const Offset(10.8, 9.8),
          stroke,
        );

      case VoxIconData.appWindow:
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            const Rect.fromLTWH(2.0, 3.0, 12.0, 10.0),
            const Radius.circular(1.8),
          ),
          stroke,
        );
        canvas.drawLine(
          const Offset(2.0, 6.0),
          const Offset(14.0, 6.0),
          stroke,
        );
        canvas.drawCircle(const Offset(4.2, 4.5), 0.65, fill);
        canvas.drawCircle(const Offset(6.2, 4.5), 0.65, fill);

      case VoxIconData.fileAudio:
        final doc = Path()
          ..moveTo(3.5, 2.0)
          ..lineTo(9.8, 2.0)
          ..lineTo(12.5, 4.7)
          ..lineTo(12.5, 14.0)
          ..lineTo(3.5, 14.0)
          ..close();
        canvas.drawPath(doc, stroke);
        canvas.drawLine(
          const Offset(6.0, 9.5),
          const Offset(6.0, 11.2),
          stroke,
        );
        canvas.drawLine(
          const Offset(8.0, 7.8),
          const Offset(8.0, 11.8),
          stroke,
        );
        canvas.drawLine(
          const Offset(10.0, 9.0),
          const Offset(10.0, 11.0),
          stroke,
        );

      case VoxIconData.folder:
        final folder = Path()
          ..moveTo(2.0, 4.2)
          ..lineTo(6.2, 4.2)
          ..lineTo(7.6, 5.8)
          ..lineTo(14.0, 5.8)
          ..lineTo(14.0, 12.8)
          ..lineTo(2.0, 12.8)
          ..close();
        canvas.drawPath(folder, stroke);

      case VoxIconData.folderPlus:
        final folder = Path()
          ..moveTo(2.0, 4.2)
          ..lineTo(6.2, 4.2)
          ..lineTo(7.6, 5.8)
          ..lineTo(14.0, 5.8)
          ..lineTo(14.0, 12.8)
          ..lineTo(2.0, 12.8)
          ..close();
        canvas.drawPath(folder, stroke);
        canvas.drawLine(
          const Offset(8.0, 7.6),
          const Offset(8.0, 11.0),
          stroke,
        );
        canvas.drawLine(const Offset(6.3, 9.3), const Offset(9.7, 9.3), stroke);

      case VoxIconData.folderOpen:
      case VoxIconData.folderReveal:
        final folder = Path()
          ..moveTo(2.0, 4.2)
          ..lineTo(6.0, 4.2)
          ..lineTo(7.4, 5.6)
          ..lineTo(13.2, 5.6)
          ..lineTo(13.2, 7.2)
          ..moveTo(2.0, 12.8)
          ..lineTo(3.4, 7.4)
          ..lineTo(14.2, 7.4)
          ..lineTo(12.8, 12.8)
          ..close();
        canvas.drawPath(folder, stroke);

      case VoxIconData.history:
      case VoxIconData.clock:
        canvas.drawCircle(const Offset(8.0, 8.0), 5.6, stroke);
        canvas.drawLine(const Offset(8.0, 4.8), const Offset(8.0, 8.2), stroke);
        canvas.drawLine(
          const Offset(8.0, 8.2),
          const Offset(10.5, 9.6),
          stroke,
        );

      case VoxIconData.transcript:
        canvas.drawLine(
          const Offset(3.0, 4.0),
          const Offset(13.0, 4.0),
          stroke,
        );
        canvas.drawLine(
          const Offset(3.0, 7.0),
          const Offset(13.0, 7.0),
          stroke,
        );
        canvas.drawLine(
          const Offset(3.0, 10.0),
          const Offset(10.5, 10.0),
          stroke,
        );
        canvas.drawLine(
          const Offset(3.0, 13.0),
          const Offset(8.5, 13.0),
          stroke,
        );

      case VoxIconData.summary:
        final spark = Path()
          ..moveTo(8.0, 2.2)
          ..lineTo(9.4, 6.6)
          ..lineTo(13.8, 8.0)
          ..lineTo(9.4, 9.4)
          ..lineTo(8.0, 13.8)
          ..lineTo(6.6, 9.4)
          ..lineTo(2.2, 8.0)
          ..lineTo(6.6, 6.6)
          ..close();
        canvas.drawPath(spark, stroke);

      case VoxIconData.proofread:
        final pen = Path()
          ..moveTo(3.0, 13.0)
          ..lineTo(4.2, 9.6)
          ..lineTo(11.0, 2.8)
          ..lineTo(13.2, 5.0)
          ..lineTo(6.4, 11.8)
          ..close();
        canvas.drawPath(pen, stroke);

      case VoxIconData.compare:
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            const Rect.fromLTWH(2.2, 3.0, 4.6, 10.0),
            const Radius.circular(1.2),
          ),
          stroke,
        );
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            const Rect.fromLTWH(9.2, 3.0, 4.6, 10.0),
            const Radius.circular(1.2),
          ),
          stroke,
        );

      case VoxIconData.drive:
        final cloud = Path()
          ..moveTo(4.8, 12.2)
          ..lineTo(11.6, 12.2)
          ..arcToPoint(
            const Offset(11.8, 7.4),
            radius: const Radius.circular(2.4),
            clockwise: false,
          )
          ..arcToPoint(
            const Offset(5.2, 6.6),
            radius: const Radius.circular(3.3),
            clockwise: false,
          )
          ..arcToPoint(
            const Offset(4.8, 12.2),
            radius: const Radius.circular(2.6),
            clockwise: false,
          );
        canvas.drawPath(cloud, stroke);

      case VoxIconData.settings:
        canvas.drawCircle(const Offset(8.0, 8.0), 2.3, stroke);
        for (var i = 0; i < 8; i++) {
          final angle = i * math.pi / 4.0;
          final p1 = Offset(
            8.0 + math.cos(angle) * 4.0,
            8.0 + math.sin(angle) * 4.0,
          );
          final p2 = Offset(
            8.0 + math.cos(angle) * 5.7,
            8.0 + math.sin(angle) * 5.7,
          );
          canvas.drawLine(p1, p2, stroke);
        }

      case VoxIconData.tune:
        canvas.drawLine(
          const Offset(2.5, 4.5),
          const Offset(13.5, 4.5),
          stroke,
        );
        canvas.drawLine(
          const Offset(2.5, 8.0),
          const Offset(13.5, 8.0),
          stroke,
        );
        canvas.drawLine(
          const Offset(2.5, 11.5),
          const Offset(13.5, 11.5),
          stroke,
        );
        canvas.drawCircle(const Offset(6.0, 4.5), 1.4, fill);
        canvas.drawCircle(const Offset(10.5, 8.0), 1.4, fill);
        canvas.drawCircle(const Offset(5.0, 11.5), 1.4, fill);

      case VoxIconData.sidebar:
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            const Rect.fromLTWH(2.0, 2.5, 12.0, 11.0),
            const Radius.circular(1.8),
          ),
          stroke,
        );
        canvas.drawLine(
          const Offset(6.2, 2.5),
          const Offset(6.2, 13.5),
          stroke,
        );

      case VoxIconData.chevronLeft:
        final p = Path()
          ..moveTo(10.0, 3.5)
          ..lineTo(5.5, 8.0)
          ..lineTo(10.0, 12.5);
        canvas.drawPath(p, stroke);

      case VoxIconData.chevronRight:
        final p = Path()
          ..moveTo(6.0, 3.5)
          ..lineTo(10.5, 8.0)
          ..lineTo(6.0, 12.5);
        canvas.drawPath(p, stroke);

      case VoxIconData.chevronDown:
        final p = Path()
          ..moveTo(3.8, 6.0)
          ..lineTo(8.0, 10.2)
          ..lineTo(12.2, 6.0);
        canvas.drawPath(p, stroke);

      case VoxIconData.chevronUp:
        final p = Path()
          ..moveTo(3.8, 10.2)
          ..lineTo(8.0, 6.0)
          ..lineTo(12.2, 10.2);
        canvas.drawPath(p, stroke);

      case VoxIconData.record:
        canvas.drawCircle(const Offset(8.0, 8.0), 5.5, stroke);
        canvas.drawCircle(const Offset(8.0, 8.0), 2.8, fill);

      case VoxIconData.play:
        final p = Path()
          ..moveTo(5.0, 3.5)
          ..lineTo(12.5, 8.0)
          ..lineTo(5.0, 12.5)
          ..close();
        canvas.drawPath(p, fill);

      case VoxIconData.pause:
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            const Rect.fromLTWH(4.2, 3.5, 2.4, 9.0),
            const Radius.circular(0.8),
          ),
          fill,
        );
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            const Rect.fromLTWH(9.4, 3.5, 2.4, 9.0),
            const Radius.circular(0.8),
          ),
          fill,
        );

      case VoxIconData.stop:
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            const Rect.fromLTWH(4.0, 4.0, 8.0, 8.0),
            const Radius.circular(1.2),
          ),
          fill,
        );

      case VoxIconData.waveform:
        canvas.drawLine(const Offset(2.5, 8.0), const Offset(2.5, 8.0), stroke);
        canvas.drawLine(
          const Offset(5.0, 5.5),
          const Offset(5.0, 10.5),
          stroke,
        );
        canvas.drawLine(
          const Offset(8.0, 3.0),
          const Offset(8.0, 13.0),
          stroke,
        );
        canvas.drawLine(
          const Offset(11.0, 5.0),
          const Offset(11.0, 11.0),
          stroke,
        );
        canvas.drawLine(
          const Offset(13.5, 7.0),
          const Offset(13.5, 9.0),
          stroke,
        );

      case VoxIconData.plus:
        canvas.drawLine(
          const Offset(8.0, 3.2),
          const Offset(8.0, 12.8),
          stroke,
        );
        canvas.drawLine(
          const Offset(3.2, 8.0),
          const Offset(12.8, 8.0),
          stroke,
        );

      case VoxIconData.close:
        canvas.drawLine(
          const Offset(3.8, 3.8),
          const Offset(12.2, 12.2),
          stroke,
        );
        canvas.drawLine(
          const Offset(12.2, 3.8),
          const Offset(3.8, 12.2),
          stroke,
        );

      case VoxIconData.check:
        final p = Path()
          ..moveTo(3.2, 8.4)
          ..lineTo(6.6, 11.8)
          ..lineTo(12.8, 4.5);
        canvas.drawPath(p, stroke);

      case VoxIconData.search:
        canvas.drawCircle(const Offset(7.2, 7.2), 4.2, stroke);
        canvas.drawLine(
          const Offset(10.3, 10.3),
          const Offset(13.5, 13.5),
          stroke,
        );

      case VoxIconData.refresh:
        canvas.drawArc(
          const Rect.fromLTWH(2.8, 2.8, 10.4, 10.4),
          -math.pi * 0.75,
          math.pi * 1.45,
          false,
          stroke,
        );
        final arrow = Path()
          ..moveTo(10.5, 2.6)
          ..lineTo(13.2, 3.4)
          ..lineTo(12.2, 6.0);
        canvas.drawPath(arrow, stroke);

      case VoxIconData.copy:
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            const Rect.fromLTWH(5.5, 5.5, 8.0, 8.0),
            const Radius.circular(1.4),
          ),
          stroke,
        );
        final back = Path()
          ..moveTo(10.5, 3.5)
          ..lineTo(3.5, 3.5)
          ..lineTo(3.5, 10.5);
        canvas.drawPath(back, stroke);

      case VoxIconData.download:
        canvas.drawLine(
          const Offset(8.0, 2.8),
          const Offset(8.0, 10.5),
          stroke,
        );
        final arrow = Path()
          ..moveTo(5.0, 7.8)
          ..lineTo(8.0, 10.8)
          ..lineTo(11.0, 7.8);
        canvas.drawPath(arrow, stroke);
        canvas.drawLine(
          const Offset(3.2, 13.2),
          const Offset(12.8, 13.2),
          stroke,
        );

      case VoxIconData.upload:
        canvas.drawLine(
          const Offset(8.0, 10.8),
          const Offset(8.0, 3.2),
          stroke,
        );
        final arrow = Path()
          ..moveTo(5.0, 6.0)
          ..lineTo(8.0, 3.0)
          ..lineTo(11.0, 6.0);
        canvas.drawPath(arrow, stroke);
        canvas.drawLine(
          const Offset(3.2, 13.2),
          const Offset(12.8, 13.2),
          stroke,
        );

      case VoxIconData.trash:
        canvas.drawLine(
          const Offset(3.0, 4.5),
          const Offset(13.0, 4.5),
          stroke,
        );
        canvas.drawLine(const Offset(6.2, 2.8), const Offset(9.8, 2.8), stroke);
        final bin = Path()
          ..moveTo(4.2, 4.5)
          ..lineTo(4.8, 13.2)
          ..lineTo(11.2, 13.2)
          ..lineTo(11.8, 4.5);
        canvas.drawPath(bin, stroke);

      case VoxIconData.externalLink:
        final box = Path()
          ..moveTo(7.5, 3.5)
          ..lineTo(3.5, 3.5)
          ..lineTo(3.5, 12.5)
          ..lineTo(12.5, 12.5)
          ..lineTo(12.5, 8.5);
        canvas.drawPath(box, stroke);
        canvas.drawLine(
          const Offset(7.5, 8.5),
          const Offset(13.0, 3.0),
          stroke,
        );
        final tip = Path()
          ..moveTo(9.5, 3.0)
          ..lineTo(13.0, 3.0)
          ..lineTo(13.0, 6.5);
        canvas.drawPath(tip, stroke);

      case VoxIconData.merge:
        canvas.drawLine(const Offset(4.0, 3.2), const Offset(8.0, 8.0), stroke);
        canvas.drawLine(
          const Offset(12.0, 3.2),
          const Offset(8.0, 8.0),
          stroke,
        );
        canvas.drawLine(
          const Offset(8.0, 8.0),
          const Offset(8.0, 13.2),
          stroke,
        );

      case VoxIconData.diarize:
        canvas.drawCircle(const Offset(6.0, 5.5), 2.2, stroke);
        canvas.drawArc(
          const Rect.fromLTWH(2.5, 9.0, 7.0, 5.0),
          math.pi,
          math.pi,
          false,
          stroke,
        );
        canvas.drawCircle(const Offset(11.0, 6.0), 1.7, stroke);
        canvas.drawArc(
          const Rect.fromLTWH(8.8, 9.5, 5.0, 4.2),
          math.pi,
          math.pi,
          false,
          stroke,
        );

      case VoxIconData.gpu:
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            const Rect.fromLTWH(3.5, 3.5, 9.0, 9.0),
            const Radius.circular(1.4),
          ),
          stroke,
        );
        canvas.drawRect(const Rect.fromLTWH(6.0, 6.0, 4.0, 4.0), stroke);
        for (final pos in const <double>[5.5, 8.0, 10.5]) {
          canvas.drawLine(Offset(pos, 1.8), Offset(pos, 3.5), stroke);
          canvas.drawLine(Offset(pos, 12.5), Offset(pos, 14.2), stroke);
          canvas.drawLine(Offset(1.8, pos), Offset(3.5, pos), stroke);
          canvas.drawLine(Offset(12.5, pos), Offset(14.2, pos), stroke);
        }

      case VoxIconData.key:
        canvas.drawCircle(const Offset(5.5, 8.0), 2.6, stroke);
        canvas.drawLine(
          const Offset(8.1, 8.0),
          const Offset(13.5, 8.0),
          stroke,
        );
        canvas.drawLine(
          const Offset(11.5, 8.0),
          const Offset(11.5, 10.2),
          stroke,
        );
        canvas.drawLine(
          const Offset(13.2, 8.0),
          const Offset(13.2, 10.2),
          stroke,
        );

      case VoxIconData.diagnostics:
        canvas.drawRRect(
          RRect.fromRectAndRadius(
            const Rect.fromLTWH(2.0, 3.0, 12.0, 10.0),
            const Radius.circular(1.6),
          ),
          stroke,
        );
        final prompt = Path()
          ..moveTo(4.5, 6.2)
          ..lineTo(6.8, 8.0)
          ..lineTo(4.5, 9.8);
        canvas.drawPath(prompt, stroke);
        canvas.drawLine(
          const Offset(8.2, 9.8),
          const Offset(11.2, 9.8),
          stroke,
        );

      case VoxIconData.ok:
        canvas.drawCircle(const Offset(8.0, 8.0), 5.6, stroke);
        final p = Path()
          ..moveTo(5.4, 8.2)
          ..lineTo(7.2, 10.0)
          ..lineTo(10.8, 6.2);
        canvas.drawPath(p, stroke);

      case VoxIconData.warning:
        final tri = Path()
          ..moveTo(8.0, 2.5)
          ..lineTo(13.8, 13.0)
          ..lineTo(2.2, 13.0)
          ..close();
        canvas.drawPath(tri, stroke);
        canvas.drawLine(const Offset(8.0, 6.5), const Offset(8.0, 9.4), stroke);
        canvas.drawCircle(const Offset(8.0, 11.3), 0.7, fill);

      case VoxIconData.error:
        canvas.drawCircle(const Offset(8.0, 8.0), 5.6, stroke);
        canvas.drawLine(const Offset(8.0, 5.0), const Offset(8.0, 8.6), stroke);
        canvas.drawCircle(const Offset(8.0, 10.8), 0.75, fill);

      case VoxIconData.info:
        canvas.drawCircle(const Offset(8.0, 8.0), 5.6, stroke);
        canvas.drawCircle(const Offset(8.0, 5.2), 0.75, fill);
        canvas.drawLine(
          const Offset(8.0, 7.4),
          const Offset(8.0, 11.0),
          stroke,
        );
    }

    canvas.restore();
  }

  @override
  bool shouldRepaint(covariant _VoxIconPainter oldDelegate) {
    return oldDelegate.icon != icon ||
        oldDelegate.color != color ||
        oldDelegate.strokeWidth != strokeWidth;
  }
}

/// Reduced-motion aware technical progress spinner drawn with [CustomPainter].
class VoxSpinner extends StatefulWidget {
  const VoxSpinner({
    super.key,
    this.size = 14.0,
    this.color,
    this.strokeWidth = 1.6,
  });

  final double size;
  final Color? color;
  final double strokeWidth;

  @override
  State<VoxSpinner> createState() => _VoxSpinnerState();
}

class _VoxSpinnerState extends State<VoxSpinner>
    with SingleTickerProviderStateMixin {
  late final AnimationController _controller;

  @override
  void initState() {
    super.initState();
    _controller = AnimationController(
      vsync: this,
      duration: const Duration(milliseconds: 900),
    )..repeat();
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final disableAnimations =
        MediaQuery.maybeDisableAnimationsOf(context) ?? false;
    final resolvedColor = widget.color ?? context.voxTokens.accentText;

    if (disableAnimations) {
      return SizedBox(
        width: widget.size,
        height: widget.size,
        child: CustomPaint(
          painter: _VoxSpinnerPainter(
            progress: 0.15,
            color: resolvedColor,
            strokeWidth: widget.strokeWidth,
          ),
        ),
      );
    }

    return AnimatedBuilder(
      animation: _controller,
      builder: (context, _) {
        return SizedBox(
          width: widget.size,
          height: widget.size,
          child: CustomPaint(
            painter: _VoxSpinnerPainter(
              progress: _controller.value,
              color: resolvedColor,
              strokeWidth: widget.strokeWidth,
            ),
          ),
        );
      },
    );
  }
}

class _VoxSpinnerPainter extends CustomPainter {
  const _VoxSpinnerPainter({
    required this.progress,
    required this.color,
    required this.strokeWidth,
  });

  final double progress;
  final Color color;
  final double strokeWidth;

  @override
  void paint(Canvas canvas, Size size) {
    final rect = Offset.zero & size;
    final inset = strokeWidth * 0.75;
    final arcRect = rect.deflate(inset);

    final trackPaint = Paint()
      ..isAntiAlias = true
      ..color = color.withValues(alpha: 0.22)
      ..style = PaintingStyle.stroke
      ..strokeWidth = strokeWidth;
    canvas.drawOval(arcRect, trackPaint);

    final activePaint = Paint()
      ..isAntiAlias = true
      ..color = color
      ..style = PaintingStyle.stroke
      ..strokeCap = StrokeCap.round
      ..strokeWidth = strokeWidth;
    final startAngle = (progress * 2.0 * math.pi) - (math.pi / 2.0);
    canvas.drawArc(arcRect, startAngle, math.pi * 1.15, false, activePaint);
  }

  @override
  bool shouldRepaint(covariant _VoxSpinnerPainter oldDelegate) {
    return oldDelegate.progress != progress ||
        oldDelegate.color != color ||
        oldDelegate.strokeWidth != strokeWidth;
  }
}
