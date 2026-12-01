import 'dart:math' as math;

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../l10n/strings.dart';
import '../theme/voxsten_tokens.dart';
import 'vox_icons.dart';

/// Visual hierarchy variants for [VoxButton] and [VoxIconButton].
enum VoxButtonVariant { primary, secondary, destructive, ghost }

/// Semantic tones for [VoxBadge] and [VoxToast].
enum VoxBadgeTone { neutral, accent, ok, warn, danger }

/// Tactile desktop button with fixed `34px` default height, stable outer hitbox,
/// `0.5px` inner Y-offset on active press, focus-visible `2px` ring, tooltip,
/// loading spinner, and explicit [Semantics].
class VoxButton extends StatefulWidget {
  const VoxButton({
    super.key,
    this.label,
    this.child,
    this.icon,
    this.trailingIcon,
    this.onPressed,
    this.variant = VoxButtonVariant.secondary,
    this.loading = false,
    this.tooltip,
    this.semanticLabel,
    this.expand = false,
    this.height = VoxstenTokens.controlHeight,
    this.padding,
    this.autofocus = false,
  });

  const VoxButton.primary({
    super.key,
    this.label,
    this.child,
    this.icon,
    this.trailingIcon,
    this.onPressed,
    this.loading = false,
    this.tooltip,
    this.semanticLabel,
    this.expand = false,
    this.height = VoxstenTokens.controlHeight,
    this.padding,
    this.autofocus = false,
  }) : variant = VoxButtonVariant.primary;

  const VoxButton.secondary({
    super.key,
    this.label,
    this.child,
    this.icon,
    this.trailingIcon,
    this.onPressed,
    this.loading = false,
    this.tooltip,
    this.semanticLabel,
    this.expand = false,
    this.height = VoxstenTokens.controlHeight,
    this.padding,
    this.autofocus = false,
  }) : variant = VoxButtonVariant.secondary;

  const VoxButton.destructive({
    super.key,
    this.label,
    this.child,
    this.icon,
    this.trailingIcon,
    this.onPressed,
    this.loading = false,
    this.tooltip,
    this.semanticLabel,
    this.expand = false,
    this.height = VoxstenTokens.controlHeight,
    this.padding,
    this.autofocus = false,
  }) : variant = VoxButtonVariant.destructive;

  const VoxButton.ghost({
    super.key,
    this.label,
    this.child,
    this.icon,
    this.trailingIcon,
    this.onPressed,
    this.loading = false,
    this.tooltip,
    this.semanticLabel,
    this.expand = false,
    this.height = VoxstenTokens.controlHeight,
    this.padding,
    this.autofocus = false,
  }) : variant = VoxButtonVariant.ghost;

  final String? label;
  final Widget? child;
  final VoxIconData? icon;
  final VoxIconData? trailingIcon;
  final VoidCallback? onPressed;
  final VoxButtonVariant variant;
  final bool loading;
  final String? tooltip;
  final String? semanticLabel;
  final bool expand;
  final double height;
  final EdgeInsetsGeometry? padding;
  final bool autofocus;

  @override
  State<VoxButton> createState() => _VoxButtonState();
}

class _VoxButtonState extends State<VoxButton> {
  bool _hovered = false;
  bool _focused = false;
  bool _pressed = false;

  bool get _isInteractive => widget.onPressed != null && !widget.loading;

  void _trigger() {
    if (_isInteractive) {
      widget.onPressed?.call();
    }
  }

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final duration = tokens.motionDuration(context);

    final (bgColor, fgColor, borderColor) = _resolveColors(tokens);

    final innerContent = Row(
      mainAxisSize: widget.expand ? MainAxisSize.max : MainAxisSize.min,
      mainAxisAlignment: MainAxisAlignment.center,
      children: <Widget>[
        if (widget.loading) ...<Widget>[
          VoxSpinner(size: 14.0, color: fgColor),
          if (widget.label != null || widget.child != null)
            const SizedBox(width: VoxstenTokens.space8),
        ] else if (widget.icon != null) ...<Widget>[
          VoxIcon(widget.icon!, size: 15.0, color: fgColor),
          if (widget.label != null || widget.child != null)
            const SizedBox(width: VoxstenTokens.space8),
        ],
        if (widget.child != null)
          Flexible(child: widget.child!)
        else if (widget.label != null)
          Flexible(
            child: Text(
              widget.label!,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: TextStyle(
                fontFamily: VoxstenTokens.fontFamily,
                fontFamilyFallback: VoxstenTokens.fontFamilyFallback,
                fontSize: 13.0,
                fontWeight: FontWeight.w600,
                color: fgColor,
                height: 1.15,
              ),
            ),
          ),
        if (widget.trailingIcon != null && !widget.loading) ...<Widget>[
          const SizedBox(width: VoxstenTokens.space8),
          VoxIcon(widget.trailingIcon!, size: 14.0, color: fgColor),
        ],
      ],
    );

    Widget buttonBody = Semantics(
      button: true,
      enabled: _isInteractive,
      label: widget.semanticLabel ?? widget.label ?? widget.tooltip,
      child: FocusableActionDetector(
        enabled: _isInteractive,
        autofocus: widget.autofocus,
        mouseCursor: _isInteractive
            ? SystemMouseCursors.click
            : SystemMouseCursors.basic,
        onShowHoverHighlight: (value) => setState(() => _hovered = value),
        onShowFocusHighlight: (value) => setState(() => _focused = value),
        shortcuts: const <ShortcutActivator, Intent>{
          SingleActivator(LogicalKeyboardKey.enter): ActivateIntent(),
          SingleActivator(LogicalKeyboardKey.space): ActivateIntent(),
        },
        actions: <Type, Action<Intent>>{
          ActivateIntent: CallbackAction<ActivateIntent>(
            onInvoke: (_) {
              _trigger();
              return null;
            },
          ),
        },
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTapDown: _isInteractive
              ? (_) => setState(() => _pressed = true)
              : null,
          onTapUp: _isInteractive
              ? (_) => setState(() => _pressed = false)
              : null,
          onTapCancel: _isInteractive
              ? () => setState(() => _pressed = false)
              : null,
          onTap: _isInteractive ? _trigger : null,
          child: AnimatedContainer(
            duration: duration,
            height: widget.height,
            width: widget.expand ? double.infinity : null,
            padding:
                widget.padding ??
                const EdgeInsets.symmetric(horizontal: VoxstenTokens.space12),
            decoration: BoxDecoration(
              color: bgColor,
              borderRadius: BorderRadius.circular(tokens.radiusSm),
              border: Border.all(
                color: _focused ? tokens.focusRing : borderColor,
                width: _focused ? 2.0 : 1.0,
              ),
            ),
            child: Opacity(
              opacity: _isInteractive || widget.loading ? 1.0 : 0.45,
              child: Transform.translate(
                offset: Offset(
                  0.0,
                  (_pressed && _isInteractive)
                      ? VoxstenTokens.pressOffsetY
                      : 0.0,
                ),
                child: innerContent,
              ),
            ),
          ),
        ),
      ),
    );

    if (widget.tooltip != null && widget.tooltip!.isNotEmpty) {
      buttonBody = Tooltip(message: widget.tooltip!, child: buttonBody);
    }

    return buttonBody;
  }

  (Color bg, Color fg, Color border) _resolveColors(VoxstenTokens tokens) {
    final activeHover = _hovered && _isInteractive;
    switch (widget.variant) {
      case VoxButtonVariant.primary:
        return (
          activeHover ? tokens.accentHover : tokens.accentFill,
          tokens.onAccentFill,
          activeHover ? tokens.accentHover : tokens.accentFill,
        );
      case VoxButtonVariant.secondary:
        return (
          activeHover ? tokens.surfaceHover : tokens.surface,
          tokens.text,
          tokens.border,
        );
      case VoxButtonVariant.destructive:
        return (
          activeHover
              ? tokens.danger.withValues(alpha: 0.22)
              : tokens.danger.withValues(alpha: 0.14),
          tokens.danger,
          tokens.danger.withValues(alpha: 0.55),
        );
      case VoxButtonVariant.ghost:
        return (
          activeHover ? tokens.surfaceHover : Colors.transparent,
          tokens.text,
          Colors.transparent,
        );
    }
  }
}

/// Square tactile icon-only desktop button (`34×34`) with mandatory tooltip
/// and semantic label.
class VoxIconButton extends StatefulWidget {
  const VoxIconButton({
    super.key,
    required this.icon,
    required this.tooltip,
    this.onPressed,
    this.variant = VoxButtonVariant.ghost,
    this.size = VoxstenTokens.controlHeight,
    this.iconSize = 16.0,
    this.selected = false,
    this.loading = false,
    this.semanticLabel,
  });

  final VoxIconData icon;
  final String tooltip;
  final VoidCallback? onPressed;
  final VoxButtonVariant variant;
  final double size;
  final double iconSize;
  final bool selected;
  final bool loading;
  final String? semanticLabel;

  @override
  State<VoxIconButton> createState() => _VoxIconButtonState();
}

class _VoxIconButtonState extends State<VoxIconButton> {
  bool _hovered = false;
  bool _focused = false;
  bool _pressed = false;

  bool get _isInteractive => widget.onPressed != null && !widget.loading;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final duration = tokens.motionDuration(context);

    final (bgColor, fgColor, borderColor) = _resolveColors(tokens);

    return Tooltip(
      message: widget.tooltip,
      child: Semantics(
        button: true,
        enabled: _isInteractive,
        selected: widget.selected,
        label: widget.semanticLabel ?? widget.tooltip,
        child: FocusableActionDetector(
          enabled: _isInteractive,
          mouseCursor: _isInteractive
              ? SystemMouseCursors.click
              : SystemMouseCursors.basic,
          onShowHoverHighlight: (value) => setState(() => _hovered = value),
          onShowFocusHighlight: (value) => setState(() => _focused = value),
          shortcuts: const <ShortcutActivator, Intent>{
            SingleActivator(LogicalKeyboardKey.enter): ActivateIntent(),
            SingleActivator(LogicalKeyboardKey.space): ActivateIntent(),
          },
          actions: <Type, Action<Intent>>{
            ActivateIntent: CallbackAction<ActivateIntent>(
              onInvoke: (_) {
                if (_isInteractive) {
                  widget.onPressed?.call();
                }
                return null;
              },
            ),
          },
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTapDown: _isInteractive
                ? (_) => setState(() => _pressed = true)
                : null,
            onTapUp: _isInteractive
                ? (_) => setState(() => _pressed = false)
                : null,
            onTapCancel: _isInteractive
                ? () => setState(() => _pressed = false)
                : null,
            onTap: _isInteractive ? widget.onPressed : null,
            child: AnimatedContainer(
              duration: duration,
              width: widget.size,
              height: widget.size,
              alignment: Alignment.center,
              decoration: BoxDecoration(
                color: bgColor,
                borderRadius: BorderRadius.circular(tokens.radiusSm),
                border: Border.all(
                  color: _focused ? tokens.focusRing : borderColor,
                  width: _focused ? 2.0 : 1.0,
                ),
              ),
              child: Opacity(
                opacity: _isInteractive || widget.loading ? 1.0 : 0.45,
                child: Transform.translate(
                  offset: Offset(
                    0.0,
                    (_pressed && _isInteractive)
                        ? VoxstenTokens.pressOffsetY
                        : 0.0,
                  ),
                  child: widget.loading
                      ? VoxSpinner(size: widget.iconSize, color: fgColor)
                      : VoxIcon(
                          widget.icon,
                          size: widget.iconSize,
                          color: fgColor,
                        ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }

  (Color bg, Color fg, Color border) _resolveColors(VoxstenTokens tokens) {
    final activeHover = _hovered && _isInteractive;
    if (widget.selected) {
      return (
        tokens.accentFill.withValues(alpha: tokens.isDark ? 0.28 : 0.14),
        tokens.accentText,
        tokens.accentFill,
      );
    }
    switch (widget.variant) {
      case VoxButtonVariant.primary:
        return (
          activeHover ? tokens.accentHover : tokens.accentFill,
          tokens.onAccentFill,
          activeHover ? tokens.accentHover : tokens.accentFill,
        );
      case VoxButtonVariant.secondary:
        return (
          activeHover ? tokens.surfaceHover : tokens.surface,
          tokens.text,
          tokens.border,
        );
      case VoxButtonVariant.destructive:
        return (
          activeHover
              ? tokens.danger.withValues(alpha: 0.22)
              : tokens.danger.withValues(alpha: 0.12),
          tokens.danger,
          tokens.danger.withValues(alpha: 0.45),
        );
      case VoxButtonVariant.ghost:
        return (
          activeHover ? tokens.surfaceHover : Colors.transparent,
          activeHover ? tokens.text : tokens.textMuted,
          Colors.transparent,
        );
    }
  }
}

/// Accessible status pill that is NEVER color-only: always pairs an explicit
/// geometric [VoxIcon] (or semantic default icon) with a readable text label.
class VoxBadge extends StatelessWidget {
  const VoxBadge({
    super.key,
    required this.label,
    this.tone = VoxBadgeTone.neutral,
    this.icon,
    this.monospace = false,
  });

  final String label;
  final VoxBadgeTone tone;
  final VoxIconData? icon;
  final bool monospace;

  VoxIconData? get _resolvedIcon {
    if (icon != null) {
      return icon;
    }
    return switch (tone) {
      VoxBadgeTone.ok => VoxIconData.ok,
      VoxBadgeTone.warn => VoxIconData.warning,
      VoxBadgeTone.danger => VoxIconData.error,
      VoxBadgeTone.accent => VoxIconData.waveform,
      VoxBadgeTone.neutral => VoxIconData.info,
    };
  }

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final (bg, fg, border) = switch (tone) {
      VoxBadgeTone.neutral => (
        tokens.surface2,
        tokens.textMuted,
        tokens.border,
      ),
      VoxBadgeTone.accent => (
        tokens.accentFill.withValues(alpha: tokens.isDark ? 0.24 : 0.12),
        tokens.accentText,
        tokens.accentFill.withValues(alpha: 0.65),
      ),
      VoxBadgeTone.ok => (
        tokens.ok.withValues(alpha: 0.16),
        tokens.ok,
        tokens.ok.withValues(alpha: 0.45),
      ),
      VoxBadgeTone.warn => (
        tokens.warn.withValues(alpha: 0.16),
        tokens.warn,
        tokens.warn.withValues(alpha: 0.45),
      ),
      VoxBadgeTone.danger => (
        tokens.danger.withValues(alpha: 0.16),
        tokens.danger,
        tokens.danger.withValues(alpha: 0.45),
      ),
    };

    final glyph = _resolvedIcon;

    return Semantics(
      label: label,
      child: Container(
        padding: const EdgeInsets.symmetric(
          horizontal: VoxstenTokens.space8,
          vertical: 3.0,
        ),
        decoration: BoxDecoration(
          color: bg,
          borderRadius: BorderRadius.circular(tokens.radiusSm),
          border: Border.all(color: border),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            if (glyph != null) ...<Widget>[
              VoxIcon(glyph, size: 12.0, color: fg),
              const SizedBox(width: VoxstenTokens.space4),
            ],
            Text(
              label,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: monospace
                  ? tokens.tabularMonoStyle(
                      fontSize: 11.0,
                      fontWeight: FontWeight.w600,
                      color: fg,
                    )
                  : TextStyle(
                      fontFamily: VoxstenTokens.fontFamily,
                      fontFamilyFallback: VoxstenTokens.fontFamilyFallback,
                      fontSize: 11.5,
                      fontWeight: FontWeight.w600,
                      color: fg,
                      height: 1.15,
                    ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Segmented hardware-style RMS VU meter with tabular dB readout.
class VoxVuMeter extends StatelessWidget {
  const VoxVuMeter({
    super.key,
    required this.level,
    this.peakLevel,
    this.label,
    this.segments = 24,
    this.barHeight = 10.0,
    this.muted = false,
    this.showDbReadout = true,
  });

  /// Normalized RMS signal level (`0.0` to `1.0`).
  final double level;

  /// Optional normalized peak hold level (`0.0` to `1.0`).
  final double? peakLevel;

  final String? label;
  final int segments;
  final double barHeight;
  final bool muted;
  final bool showDbReadout;

  String _formatDb(double normalized) {
    final clamped = normalized.clamp(0.0, 1.0);
    if (muted || clamped <= 0.0005) {
      return '-∞ dB';
    }
    final db = (20.0 * (math.log(clamped) / math.ln10)).clamp(-60.0, 0.0);
    return '${db.toStringAsFixed(1)} dB';
  }

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final clampedLevel = muted ? 0.0 : level.clamp(0.0, 1.0);
    final pct = (clampedLevel * 100).round();

    return Semantics(
      label: '${label ?? strings.a11yVuMeter}: $pct%',
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          if (label != null || showDbReadout) ...<Widget>[
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: <Widget>[
                if (label != null)
                  Flexible(
                    child: Text(
                      label!,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: TextStyle(
                        fontSize: 12.0,
                        fontWeight: FontWeight.w500,
                        color: tokens.textMuted,
                      ),
                    ),
                  ),
                if (showDbReadout)
                  Text(
                    _formatDb(clampedLevel),
                    style: tokens.tabularMonoStyle(
                      fontSize: 11.5,
                      color: clampedLevel > 0.88
                          ? tokens.danger
                          : tokens.textMuted,
                    ),
                  ),
              ],
            ),
            const SizedBox(height: VoxstenTokens.space4),
          ],
          SizedBox(
            height: barHeight,
            width: double.infinity,
            child: CustomPaint(
              painter: _VoxVuMeterPainter(
                level: clampedLevel,
                peakLevel: peakLevel?.clamp(0.0, 1.0),
                segments: math.max(6, segments),
                tokens: tokens,
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _VoxVuMeterPainter extends CustomPainter {
  const _VoxVuMeterPainter({
    required this.level,
    required this.peakLevel,
    required this.segments,
    required this.tokens,
  });

  final double level;
  final double? peakLevel;
  final int segments;
  final VoxstenTokens tokens;

  @override
  void paint(Canvas canvas, Size size) {
    if (size.isEmpty) {
      return;
    }
    const gap = 2.0;
    final totalGap = gap * (segments - 1);
    final segWidth = math.max(2.0, (size.width - totalGap) / segments);
    final activeCount = (level * segments).ceil();
    final peakIndex = peakLevel != null
        ? ((peakLevel! * segments).ceil() - 1)
        : -1;

    final paint = Paint()
      ..isAntiAlias = true
      ..style = PaintingStyle.fill;

    for (var i = 0; i < segments; i++) {
      final ratio = (i + 1) / segments;
      final bandColor = ratio > 0.88
          ? tokens.danger
          : (ratio > 0.70 ? tokens.warn : tokens.ok);
      final isActive = i < activeCount || i == peakIndex;
      paint.color = isActive
          ? bandColor
          : tokens.border.withValues(alpha: tokens.isDark ? 0.55 : 0.75);

      final left = i * (segWidth + gap);
      final rrect = RRect.fromRectAndRadius(
        Rect.fromLTWH(left, 0.0, segWidth, size.height),
        const Radius.circular(1.5),
      );
      canvas.drawRRect(rrect, paint);
    }
  }

  @override
  bool shouldRepaint(covariant _VoxVuMeterPainter oldDelegate) {
    return oldDelegate.level != level ||
        oldDelegate.peakLevel != peakLevel ||
        oldDelegate.segments != segments ||
        oldDelegate.tokens != tokens;
  }
}

/// Top desktop toolbar strip with title, optional breadcrumb/subtitle, and
/// right-aligned action cluster.
class VoxToolbar extends StatelessWidget {
  const VoxToolbar({
    super.key,
    this.leading,
    this.title,
    this.titleWidget,
    this.subtitle,
    this.actions = const <Widget>[],
    this.height = 52.0,
    this.padding = const EdgeInsets.symmetric(
      horizontal: VoxstenTokens.space16,
    ),
  });

  final Widget? leading;
  final String? title;
  final Widget? titleWidget;
  final String? subtitle;
  final List<Widget> actions;
  final double height;
  final EdgeInsetsGeometry padding;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;

    return Container(
      height: height,
      padding: padding,
      decoration: BoxDecoration(
        color: tokens.surface2,
        border: Border(bottom: BorderSide(color: tokens.border)),
      ),
      child: Row(
        children: <Widget>[
          if (leading != null) ...<Widget>[
            leading!,
            const SizedBox(width: VoxstenTokens.space12),
          ],
          Expanded(
            child: Column(
              mainAxisAlignment: MainAxisAlignment.center,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                if (titleWidget != null)
                  titleWidget!
                else if (title != null)
                  Text(
                    title!,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(
                      fontSize: 15.0,
                      fontWeight: FontWeight.w600,
                      color: tokens.text,
                    ),
                  ),
                if (subtitle != null && subtitle!.isNotEmpty)
                  Text(
                    subtitle!,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(fontSize: 11.5, color: tokens.textMuted),
                  ),
              ],
            ),
          ),
          if (actions.isNotEmpty) ...<Widget>[
            const SizedBox(width: VoxstenTokens.space12),
            Row(
              mainAxisSize: MainAxisSize.min,
              children: <Widget>[
                for (var i = 0; i < actions.length; i++) ...<Widget>[
                  if (i > 0) const SizedBox(width: VoxstenTokens.space8),
                  actions[i],
                ],
              ],
            ),
          ],
        ],
      ),
    );
  }
}

/// Editorial empty-state card with crisp vector icon, title, description,
/// and optional primary action.
class VoxEmptyState extends StatelessWidget {
  const VoxEmptyState({
    super.key,
    required this.title,
    this.subtitle,
    this.icon = VoxIconData.transcript,
    this.action,
    this.compact = false,
  });

  final String title;
  final String? subtitle;
  final VoxIconData icon;
  final Widget? action;
  final bool compact;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;

    return Center(
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 420.0),
        child: Container(
          padding: EdgeInsets.all(
            compact ? VoxstenTokens.space16 : VoxstenTokens.space24,
          ),
          decoration: BoxDecoration(
            color: tokens.surface,
            borderRadius: BorderRadius.circular(tokens.radiusMd),
            border: Border.all(color: tokens.border),
          ),
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              Container(
                width: compact ? 36.0 : 44.0,
                height: compact ? 36.0 : 44.0,
                alignment: Alignment.center,
                decoration: BoxDecoration(
                  color: tokens.surface2,
                  borderRadius: BorderRadius.circular(tokens.radiusMd),
                  border: Border.all(color: tokens.border),
                ),
                child: VoxIcon(
                  icon,
                  size: compact ? 18.0 : 22.0,
                  color: tokens.accentText,
                ),
              ),
              SizedBox(
                height: compact ? VoxstenTokens.space8 : VoxstenTokens.space12,
              ),
              Text(
                title,
                textAlign: TextAlign.center,
                style: TextStyle(
                  fontSize: compact ? 13.5 : 15.0,
                  fontWeight: FontWeight.w600,
                  color: tokens.text,
                ),
              ),
              if (subtitle != null && subtitle!.isNotEmpty) ...<Widget>[
                const SizedBox(height: VoxstenTokens.space4),
                Text(
                  subtitle!,
                  textAlign: TextAlign.center,
                  style: TextStyle(
                    fontSize: 12.5,
                    color: tokens.textMuted,
                    height: 1.4,
                  ),
                ),
              ],
              if (action != null) ...<Widget>[
                const SizedBox(height: VoxstenTokens.space16),
                action!,
              ],
            ],
          ),
        ),
      ),
    );
  }
}

/// Structured error or warning banner with optional technical diagnostics
/// drawer and retry/dismiss actions.
class VoxErrorBanner extends StatefulWidget {
  const VoxErrorBanner({
    super.key,
    required this.message,
    this.title,
    this.diagnostics,
    this.isWarning = false,
    this.onRetry,
    this.onDismiss,
  });

  final String message;
  final String? title;
  final String? diagnostics;
  final bool isWarning;
  final VoidCallback? onRetry;
  final VoidCallback? onDismiss;

  @override
  State<VoxErrorBanner> createState() => _VoxErrorBannerState();
}

class _VoxErrorBannerState extends State<VoxErrorBanner> {
  bool _showDiagnostics = false;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final accent = widget.isWarning ? tokens.warn : tokens.danger;
    final titleText =
        widget.title ??
        (widget.isWarning
            ? strings.warningBannerTitle
            : strings.errorBannerTitle);

    return Semantics(
      liveRegion: true,
      child: Container(
        padding: const EdgeInsets.all(VoxstenTokens.space12),
        decoration: BoxDecoration(
          color: accent.withValues(alpha: 0.12),
          borderRadius: BorderRadius.circular(tokens.radiusMd),
          border: Border.all(color: accent.withValues(alpha: 0.5)),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Padding(
                  padding: const EdgeInsets.only(top: 2.0),
                  child: VoxIcon(
                    widget.isWarning ? VoxIconData.warning : VoxIconData.error,
                    size: 16.0,
                    color: accent,
                  ),
                ),
                const SizedBox(width: VoxstenTokens.space8),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: <Widget>[
                      Text(
                        titleText,
                        style: TextStyle(
                          fontSize: 13.0,
                          fontWeight: FontWeight.w600,
                          color: tokens.text,
                        ),
                      ),
                      const SizedBox(height: 2.0),
                      SelectableText(
                        widget.message,
                        style: TextStyle(
                          fontSize: 12.5,
                          color: tokens.text,
                          height: 1.35,
                        ),
                      ),
                    ],
                  ),
                ),
                if (widget.onRetry != null) ...<Widget>[
                  const SizedBox(width: VoxstenTokens.space8),
                  VoxButton.secondary(
                    label: strings.actionRetry,
                    icon: VoxIconData.refresh,
                    onPressed: widget.onRetry,
                  ),
                ],
                if (widget.onDismiss != null) ...<Widget>[
                  const SizedBox(width: VoxstenTokens.space4),
                  VoxIconButton(
                    icon: VoxIconData.close,
                    tooltip: strings.actionDismiss,
                    onPressed: widget.onDismiss,
                  ),
                ],
              ],
            ),
            if (widget.diagnostics != null &&
                widget.diagnostics!.trim().isNotEmpty) ...<Widget>[
              const SizedBox(height: VoxstenTokens.space8),
              Row(
                children: <Widget>[
                  VoxButton.ghost(
                    height: 28.0,
                    padding: const EdgeInsets.symmetric(
                      horizontal: VoxstenTokens.space8,
                    ),
                    icon: _showDiagnostics
                        ? VoxIconData.chevronUp
                        : VoxIconData.chevronDown,
                    label: strings.diagnosticsShowLabel,
                    onPressed: () =>
                        setState(() => _showDiagnostics = !_showDiagnostics),
                  ),
                  const SizedBox(width: VoxstenTokens.space8),
                  VoxButton.ghost(
                    height: 28.0,
                    padding: const EdgeInsets.symmetric(
                      horizontal: VoxstenTokens.space8,
                    ),
                    icon: VoxIconData.copy,
                    label: strings.copyDiagnosticsAction,
                    onPressed: () {
                      Clipboard.setData(
                        ClipboardData(text: widget.diagnostics!),
                      );
                    },
                  ),
                ],
              ),
              if (_showDiagnostics) ...<Widget>[
                const SizedBox(height: VoxstenTokens.space8),
                Container(
                  width: double.infinity,
                  padding: const EdgeInsets.all(VoxstenTokens.space8),
                  decoration: BoxDecoration(
                    color: tokens.bg,
                    borderRadius: BorderRadius.circular(tokens.radiusSm),
                    border: Border.all(color: tokens.border),
                  ),
                  child: SelectableText(
                    widget.diagnostics!,
                    style: tokens.tabularMonoStyle(
                      fontSize: 11.5,
                      color: tokens.textMuted,
                    ),
                  ),
                ),
              ],
            ],
          ],
        ),
      ),
    );
  }
}
