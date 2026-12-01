import 'dart:math' as math;

import 'package:flutter/widgets.dart';

/// Exact reproduction of `src-tauri/icons/voxsten.svg` (`1024×1024` viewBox).
///
/// SVG specification:
/// - `<rect x="0" y="0" width="1024" height="1024" rx="208" fill="#121014"/>`
/// - `<rect x="8" y="8" width="1008" height="1008" rx="200" fill="none" stroke="#38323E" stroke-width="8"/>`
/// - `<circle cx="512" cy="512" r="316" fill="none" stroke="#8F2445" stroke-width="84"/>`
/// - `<g transform="rotate(-45 512 512)" fill="none" stroke="#B63B60" stroke-linecap="butt">`
///   - `M142 512h132` (`stroke-width="26"`)
///   - `M294 512h132` (`stroke-width="60"`)
///   - `M446 512h132` (`stroke-width="88"`)
///   - `M598 512h132` (`stroke-width="60"`)
///   - `M750 512h132` (`stroke-width="26"`)
class VoxstenLogo extends StatelessWidget {
  const VoxstenLogo({
    super.key,
    this.size = 28.0,
    this.semanticLabel = 'VØXSTEN — Sound into substance',
  });

  final double size;
  final String semanticLabel;

  @override
  Widget build(BuildContext context) {
    return Semantics(
      label: semanticLabel,
      image: true,
      child: SizedBox(
        width: size,
        height: size,
        child: const CustomPaint(painter: VoxstenLogoPainter()),
      ),
    );
  }
}

class VoxstenLogoPainter extends CustomPainter {
  const VoxstenLogoPainter();

  static const Color containerFill = Color(0xFF121014);
  static const Color containerStroke = Color(0xFF38323E);
  static const Color ringStroke = Color(0xFF8F2445);
  static const Color barStroke = Color(0xFFB63B60);

  static const List<(double x, double width, double strokeWidth)> _bars =
      <(double, double, double)>[
        (142.0, 132.0, 26.0),
        (294.0, 132.0, 60.0),
        (446.0, 132.0, 88.0),
        (598.0, 132.0, 60.0),
        (750.0, 132.0, 26.0),
      ];

  @override
  void paint(Canvas canvas, Size size) {
    if (size.isEmpty) {
      return;
    }
    final scaleX = size.width / 1024.0;
    final scaleY = size.height / 1024.0;
    final scale = math.min(scaleX, scaleY);

    canvas.save();
    // Center in case non-square bounds are passed.
    final dx = (size.width - 1024.0 * scale) * 0.5;
    final dy = (size.height - 1024.0 * scale) * 0.5;
    canvas.translate(dx, dy);
    canvas.scale(scale, scale);

    // 1. Outer rounded container: x=0, y=0, w=1024, h=1024, rx=208, fill=#121014
    final outerRect = RRect.fromRectAndRadius(
      const Rect.fromLTWH(0.0, 0.0, 1024.0, 1024.0),
      const Radius.circular(208.0),
    );
    final fillPaint = Paint()
      ..isAntiAlias = true
      ..style = PaintingStyle.fill
      ..color = containerFill;
    canvas.drawRRect(outerRect, fillPaint);

    // 2. Inner border: x=8, y=8, w=1008, h=1008, rx=200, stroke=#38323E, stroke-width=8
    final borderRect = RRect.fromRectAndRadius(
      const Rect.fromLTWH(8.0, 8.0, 1008.0, 1008.0),
      const Radius.circular(200.0),
    );
    final borderPaint = Paint()
      ..isAntiAlias = true
      ..style = PaintingStyle.stroke
      ..strokeWidth = 8.0
      ..color = containerStroke;
    canvas.drawRRect(borderRect, borderPaint);

    // 3. Emblem ring: cx=512, cy=512, r=316, stroke=#8F2445, stroke-width=84
    final ringPaint = Paint()
      ..isAntiAlias = true
      ..style = PaintingStyle.stroke
      ..strokeWidth = 84.0
      ..color = ringStroke;
    canvas.drawCircle(const Offset(512.0, 512.0), 316.0, ringPaint);

    // 4. Waveform bars rotated -45 deg around (512, 512), stroke=#B63B60, butt caps
    canvas.save();
    canvas.translate(512.0, 512.0);
    canvas.rotate(-math.pi / 4.0);
    canvas.translate(-512.0, -512.0);

    final barPaint = Paint()
      ..isAntiAlias = true
      ..style = PaintingStyle.stroke
      ..strokeCap = StrokeCap.butt
      ..color = barStroke;

    for (final (x, w, strokeWidth) in _bars) {
      barPaint.strokeWidth = strokeWidth;
      canvas.drawLine(Offset(x, 512.0), Offset(x + w, 512.0), barPaint);
    }

    canvas.restore();
    canvas.restore();
  }

  @override
  bool shouldRepaint(covariant VoxstenLogoPainter oldDelegate) => false;
}
