import 'dart:math' as math;

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../bridge/voxsten_models.dart';
import '../l10n/strings.dart';
import '../theme/voxsten_tokens.dart';
import 'vox_icons.dart';
import 'vox_primitives.dart';

/// Persistent bottom desktop audio transport dock with play/pause, stop,
/// keyboard-reachable seek slider, tabular `00:00:00 / 00:00:00` timecodes,
/// and missing-audio notice.
class VoxPlayerDock extends StatelessWidget {
  const VoxPlayerDock({
    super.key,
    this.status,
    this.playing = false,
    this.positionSeconds = 0.0,
    this.durationSeconds = 0.0,
    this.trackTitle,
    this.missingAudio = false,
    this.missingAudioMessage,
    this.onPlayPause,
    this.onStop,
    this.onSeek,
  });

  /// Optional [PlaybackStatus] DTO directly from the backend bridge.
  final PlaybackStatus? status;

  final bool playing;
  final double positionSeconds;
  final double durationSeconds;
  final String? trackTitle;
  final bool missingAudio;
  final String? missingAudioMessage;
  final VoidCallback? onPlayPause;
  final VoidCallback? onStop;
  final ValueChanged<double>? onSeek;

  bool get _isPlaying => status?.playing ?? playing;
  double get _position => status?.positionSeconds ?? positionSeconds;
  double get _duration => status?.durationSeconds ?? durationSeconds;
  String? get _error => status?.error;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);

    final isMissing = missingAudio || (_error != null && _error!.isNotEmpty);
    final safeDuration = (_duration.isFinite && _duration > 0)
        ? _duration
        : 0.0;
    final double safePosition = _position.isFinite
        ? _position.clamp(0.0, math.max(safeDuration, _position)).toDouble()
        : 0.0;

    final formattedPos = VoxStrings.formatTimecode(safePosition);
    final formattedDur = VoxStrings.formatTimecode(safeDuration);

    return Container(
      height: 58.0,
      padding: const EdgeInsets.symmetric(horizontal: VoxstenTokens.space16),
      decoration: BoxDecoration(
        color: tokens.surface2,
        border: Border(top: BorderSide(color: tokens.border)),
      ),
      child: isMissing
          ? Row(
              children: <Widget>[
                VoxIcon(VoxIconData.warning, size: 16.0, color: tokens.warn),
                const SizedBox(width: VoxstenTokens.space8),
                Expanded(
                  child: Text(
                    missingAudioMessage ??
                        _error ??
                        strings.playerMissingAudioNotice,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(
                      fontSize: 12.5,
                      fontWeight: FontWeight.w500,
                      color: tokens.warn,
                    ),
                  ),
                ),
                Text(
                  '00:00:00 / 00:00:00',
                  style: tokens.tabularMonoStyle(
                    fontSize: 12.0,
                    color: tokens.textMuted,
                  ),
                ),
              ],
            )
          : Row(
              children: <Widget>[
                // Play / Pause primary transport trigger
                VoxIconButton(
                  icon: _isPlaying ? VoxIconData.pause : VoxIconData.play,
                  tooltip: _isPlaying
                      ? strings.playerPause
                      : strings.playerPlay,
                  variant: VoxButtonVariant.primary,
                  onPressed: onPlayPause,
                ),
                if (onStop != null) ...<Widget>[
                  const SizedBox(width: VoxstenTokens.space8),
                  VoxIconButton(
                    icon: VoxIconData.stop,
                    tooltip: strings.playerStop,
                    variant: VoxButtonVariant.secondary,
                    onPressed: onStop,
                  ),
                ],
                const SizedBox(width: VoxstenTokens.space12),
                // Tabular timecode counter: 00:00:00 / 00:00:00
                Text(
                  '$formattedPos / $formattedDur',
                  style: tokens.tabularMonoStyle(
                    fontSize: 12.5,
                    fontWeight: FontWeight.w600,
                    color: tokens.text,
                  ),
                ),
                const SizedBox(width: VoxstenTokens.space12),
                // Tactile Seek Bar
                Expanded(
                  child: _VoxSeekBar(
                    position: safePosition,
                    duration: safeDuration,
                    onSeek: onSeek,
                    semanticLabel: strings.a11ySeekSlider,
                  ),
                ),
                if (trackTitle != null && trackTitle!.isNotEmpty) ...<Widget>[
                  const SizedBox(width: VoxstenTokens.space12),
                  ConstrainedBox(
                    constraints: const BoxConstraints(maxWidth: 200.0),
                    child: Text(
                      trackTitle!,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: TextStyle(fontSize: 12.0, color: tokens.textMuted),
                    ),
                  ),
                ],
              ],
            ),
    );
  }
}

class _VoxSeekBar extends StatefulWidget {
  const _VoxSeekBar({
    required this.position,
    required this.duration,
    required this.onSeek,
    required this.semanticLabel,
  });

  final double position;
  final double duration;
  final ValueChanged<double>? onSeek;
  final String semanticLabel;

  @override
  State<_VoxSeekBar> createState() => _VoxSeekBarState();
}

class _VoxSeekBarState extends State<_VoxSeekBar> {
  bool _hovered = false;
  bool _focused = false;
  double? _dragOverride;

  bool get _isInteractive => widget.onSeek != null && widget.duration > 0;

  void _stepBy(double deltaSeconds) {
    if (!_isInteractive) {
      return;
    }
    final next = (widget.position + deltaSeconds).clamp(0.0, widget.duration);
    widget.onSeek!(next);
  }

  void _seekFromLocalDx(double dx, double width) {
    if (!_isInteractive || width <= 0) {
      return;
    }
    final ratio = (dx / width).clamp(0.0, 1.0);
    final target = ratio * widget.duration;
    setState(() => _dragOverride = target);
    widget.onSeek!(target);
  }

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final effectivePos = _dragOverride ?? widget.position;
    final progress = widget.duration > 0
        ? (effectivePos / widget.duration).clamp(0.0, 1.0)
        : 0.0;

    return Semantics(
      slider: true,
      enabled: _isInteractive,
      label: widget.semanticLabel,
      value: VoxStrings.formatTimecode(effectivePos),
      child: FocusableActionDetector(
        enabled: _isInteractive,
        mouseCursor: _isInteractive
            ? SystemMouseCursors.click
            : SystemMouseCursors.basic,
        onShowHoverHighlight: (v) => setState(() => _hovered = v),
        onShowFocusHighlight: (v) => setState(() => _focused = v),
        shortcuts: const <ShortcutActivator, Intent>{
          SingleActivator(LogicalKeyboardKey.arrowRight): _SeekStepIntent(5.0),
          SingleActivator(LogicalKeyboardKey.arrowLeft): _SeekStepIntent(-5.0),
        },
        actions: <Type, Action<Intent>>{
          _SeekStepIntent: CallbackAction<_SeekStepIntent>(
            onInvoke: (intent) {
              _stepBy(intent.deltaSeconds);
              return null;
            },
          ),
        },
        child: LayoutBuilder(
          builder: (context, constraints) {
            final width = constraints.maxWidth;
            return GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTapDown: _isInteractive
                  ? (details) =>
                        _seekFromLocalDx(details.localPosition.dx, width)
                  : null,
              onTapUp: _isInteractive
                  ? (_) => setState(() => _dragOverride = null)
                  : null,
              onHorizontalDragStart: _isInteractive
                  ? (details) =>
                        _seekFromLocalDx(details.localPosition.dx, width)
                  : null,
              onHorizontalDragUpdate: _isInteractive
                  ? (details) =>
                        _seekFromLocalDx(details.localPosition.dx, width)
                  : null,
              onHorizontalDragEnd: _isInteractive
                  ? (_) => setState(() => _dragOverride = null)
                  : null,
              child: Container(
                height: 28.0,
                alignment: Alignment.center,
                decoration: _focused
                    ? BoxDecoration(
                        borderRadius: BorderRadius.circular(tokens.radiusSm),
                        border: Border.all(color: tokens.focusRing, width: 2.0),
                      )
                    : null,
                padding: const EdgeInsets.symmetric(horizontal: 4.0),
                child: SizedBox(
                  height: 12.0,
                  width: double.infinity,
                  child: CustomPaint(
                    painter: _VoxSeekBarPainter(
                      progress: progress,
                      hovered: _hovered && _isInteractive,
                      enabled: _isInteractive,
                      tokens: tokens,
                    ),
                  ),
                ),
              ),
            );
          },
        ),
      ),
    );
  }
}

class _SeekStepIntent extends Intent {
  const _SeekStepIntent(this.deltaSeconds);
  final double deltaSeconds;
}

class _VoxSeekBarPainter extends CustomPainter {
  const _VoxSeekBarPainter({
    required this.progress,
    required this.hovered,
    required this.enabled,
    required this.tokens,
  });

  final double progress;
  final bool hovered;
  final bool enabled;
  final VoxstenTokens tokens;

  @override
  void paint(Canvas canvas, Size size) {
    if (size.isEmpty) {
      return;
    }
    final trackHeight = hovered ? 6.0 : 4.0;
    final cy = size.height * 0.5;
    final trackRect = RRect.fromRectAndRadius(
      Rect.fromLTWH(0.0, cy - trackHeight * 0.5, size.width, trackHeight),
      Radius.circular(trackHeight * 0.5),
    );

    final trackPaint = Paint()
      ..isAntiAlias = true
      ..color = tokens.border;
    canvas.drawRRect(trackRect, trackPaint);

    final fillWidth = (size.width * progress).clamp(0.0, size.width);
    if (fillWidth > 0) {
      final fillRect = RRect.fromRectAndRadius(
        Rect.fromLTWH(0.0, cy - trackHeight * 0.5, fillWidth, trackHeight),
        Radius.circular(trackHeight * 0.5),
      );
      final fillPaint = Paint()
        ..isAntiAlias = true
        ..color = enabled
            ? (hovered ? tokens.accentHover : tokens.accentFill)
            : tokens.textMuted;
      canvas.drawRRect(fillRect, fillPaint);
    }

    if (enabled) {
      final thumbRadius = hovered ? 6.0 : 4.5;
      final thumbPaint = Paint()
        ..isAntiAlias = true
        ..color = tokens.accentText;
      canvas.drawCircle(Offset(fillWidth, cy), thumbRadius, thumbPaint);
    }
  }

  @override
  bool shouldRepaint(covariant _VoxSeekBarPainter oldDelegate) {
    return oldDelegate.progress != progress ||
        oldDelegate.hovered != hovered ||
        oldDelegate.enabled != enabled ||
        oldDelegate.tokens != tokens;
  }
}
