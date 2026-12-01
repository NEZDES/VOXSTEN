import 'dart:math' as math;

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../l10n/strings.dart';
import '../theme/voxsten_tokens.dart';
import 'vox_icons.dart';

/// Descriptor for a single segment inside [VoxSegmented].
@immutable
class VoxSegmentOption<T> {
  const VoxSegmentOption({
    required this.value,
    required this.label,
    this.icon,
    this.tooltip,
    this.enabled = true,
  });

  final T value;
  final String label;
  final VoxIconData? icon;
  final String? tooltip;
  final bool enabled;
}

/// Tactile segmented switcher with arrow-key navigation, focus ring, and
/// `0.5px` press offset.
class VoxSegmented<T> extends StatelessWidget {
  const VoxSegmented({
    super.key,
    required this.options,
    required this.value,
    required this.onChanged,
    this.height = VoxstenTokens.controlHeight,
    this.expand = false,
  });

  final List<VoxSegmentOption<T>> options;
  final T value;
  final ValueChanged<T>? onChanged;
  final double height;
  final bool expand;

  void _moveSelection(int delta) {
    if (onChanged == null || options.isEmpty) {
      return;
    }
    final currentIndex = options.indexWhere((o) => o.value == value);
    final start = currentIndex < 0 ? 0 : currentIndex;
    for (var step = 1; step <= options.length; step++) {
      final idx = (start + delta * step) % options.length;
      final normalizedIdx = idx < 0 ? idx + options.length : idx;
      final candidate = options[normalizedIdx];
      if (candidate.enabled) {
        onChanged!(candidate.value);
        return;
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;

    return CallbackShortcuts(
      bindings: <ShortcutActivator, VoidCallback>{
        const SingleActivator(LogicalKeyboardKey.arrowRight): () =>
            _moveSelection(1),
        const SingleActivator(LogicalKeyboardKey.arrowLeft): () =>
            _moveSelection(-1),
      },
      child: Container(
        height: height,
        padding: const EdgeInsets.all(2.0),
        decoration: BoxDecoration(
          color: tokens.surface2,
          borderRadius: BorderRadius.circular(tokens.radiusSm),
          border: Border.all(color: tokens.border),
        ),
        child: Row(
          mainAxisSize: expand ? MainAxisSize.max : MainAxisSize.min,
          children: <Widget>[
            for (final option in options)
              if (expand)
                Expanded(
                  child: _VoxSegmentButton<T>(
                    option: option,
                    selected: option.value == value,
                    onTap: (onChanged != null && option.enabled)
                        ? () => onChanged!(option.value)
                        : null,
                  ),
                )
              else
                _VoxSegmentButton<T>(
                  option: option,
                  selected: option.value == value,
                  onTap: (onChanged != null && option.enabled)
                      ? () => onChanged!(option.value)
                      : null,
                ),
          ],
        ),
      ),
    );
  }
}

class _VoxSegmentButton<T> extends StatefulWidget {
  const _VoxSegmentButton({
    required this.option,
    required this.selected,
    required this.onTap,
  });

  final VoxSegmentOption<T> option;
  final bool selected;
  final VoidCallback? onTap;

  @override
  State<_VoxSegmentButton<T>> createState() => _VoxSegmentButtonState<T>();
}

class _VoxSegmentButtonState<T> extends State<_VoxSegmentButton<T>> {
  bool _hovered = false;
  bool _focused = false;
  bool _pressed = false;

  bool get _isInteractive => widget.onTap != null && widget.option.enabled;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final duration = tokens.motionDuration(context);

    final bgColor = widget.selected
        ? tokens.accentFill
        : (_hovered && _isInteractive
              ? tokens.surfaceHover
              : Colors.transparent);
    final fgColor = widget.selected
        ? tokens.onAccentFill
        : (_hovered && _isInteractive ? tokens.text : tokens.textMuted);

    Widget pill = Semantics(
      button: true,
      selected: widget.selected,
      enabled: _isInteractive,
      label: widget.option.label,
      child: FocusableActionDetector(
        enabled: _isInteractive,
        mouseCursor: _isInteractive
            ? SystemMouseCursors.click
            : SystemMouseCursors.basic,
        onShowHoverHighlight: (v) => setState(() => _hovered = v),
        onShowFocusHighlight: (v) => setState(() => _focused = v),
        shortcuts: const <ShortcutActivator, Intent>{
          SingleActivator(LogicalKeyboardKey.enter): ActivateIntent(),
          SingleActivator(LogicalKeyboardKey.space): ActivateIntent(),
        },
        actions: <Type, Action<Intent>>{
          ActivateIntent: CallbackAction<ActivateIntent>(
            onInvoke: (_) {
              widget.onTap?.call();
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
          onTap: _isInteractive ? widget.onTap : null,
          child: AnimatedContainer(
            duration: duration,
            padding: const EdgeInsets.symmetric(
              horizontal: VoxstenTokens.space12,
            ),
            alignment: Alignment.center,
            decoration: BoxDecoration(
              color: bgColor,
              borderRadius: BorderRadius.circular(tokens.radiusSm - 1.5),
              border: _focused
                  ? Border.all(color: tokens.focusRing, width: 2.0)
                  : null,
            ),
            child: Opacity(
              opacity: widget.option.enabled ? 1.0 : 0.45,
              child: Transform.translate(
                offset: Offset(
                  0.0,
                  (_pressed && _isInteractive)
                      ? VoxstenTokens.pressOffsetY
                      : 0.0,
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  mainAxisAlignment: MainAxisAlignment.center,
                  children: <Widget>[
                    if (widget.option.icon != null) ...<Widget>[
                      VoxIcon(widget.option.icon!, size: 14.0, color: fgColor),
                      const SizedBox(width: VoxstenTokens.space4),
                    ],
                    Flexible(
                      child: Text(
                        widget.option.label,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                          fontSize: 12.5,
                          fontWeight: widget.selected
                              ? FontWeight.w600
                              : FontWeight.w500,
                          color: fgColor,
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );

    if (widget.option.tooltip != null && widget.option.tooltip!.isNotEmpty) {
      pill = Tooltip(message: widget.option.tooltip!, child: pill);
    }
    return pill;
  }
}

/// Tactile desktop toggle switch with non-color-only state glyph, focus ring,
/// and reduced-motion discipline.
class VoxToggle extends StatefulWidget {
  const VoxToggle({
    super.key,
    required this.value,
    required this.onChanged,
    this.label,
    this.subtitle,
    this.semanticLabel,
    this.enabled = true,
  });

  final bool value;
  final ValueChanged<bool>? onChanged;
  final String? label;
  final String? subtitle;
  final String? semanticLabel;
  final bool enabled;

  @override
  State<VoxToggle> createState() => _VoxToggleState();
}

class _VoxToggleState extends State<VoxToggle> {
  bool _hovered = false;
  bool _focused = false;

  bool get _isInteractive => widget.enabled && widget.onChanged != null;

  void _toggle() {
    if (_isInteractive) {
      widget.onChanged!(!widget.value);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final duration = tokens.motionDuration(context);

    final trackColor = widget.value
        ? (_hovered && _isInteractive ? tokens.accentHover : tokens.accentFill)
        : (_hovered && _isInteractive ? tokens.surfaceHover : tokens.surface2);

    final switchTrack = AnimatedContainer(
      duration: duration,
      width: 40.0,
      height: 22.0,
      padding: const EdgeInsets.symmetric(horizontal: 2.0),
      decoration: BoxDecoration(
        color: trackColor,
        borderRadius: BorderRadius.circular(11.0),
        border: Border.all(
          color: _focused
              ? tokens.focusRing
              : (widget.value ? tokens.accentFill : tokens.border),
          width: _focused ? 2.0 : 1.0,
        ),
      ),
      child: AnimatedAlign(
        duration: duration,
        alignment: widget.value ? Alignment.centerRight : Alignment.centerLeft,
        child: Container(
          width: 16.0,
          height: 16.0,
          alignment: Alignment.center,
          decoration: BoxDecoration(
            color: widget.value ? tokens.onAccentFill : tokens.textMuted,
            shape: BoxShape.circle,
          ),
          child: widget.value
              ? VoxIcon(
                  VoxIconData.check,
                  size: 10.0,
                  strokeWidth: 2.0,
                  color: tokens.accentFill,
                )
              : null,
        ),
      ),
    );

    return Semantics(
      toggled: widget.value,
      enabled: _isInteractive,
      label:
          widget.semanticLabel ??
          widget.label ??
          (widget.value ? strings.a11yToggleOn : strings.a11yToggleOff),
      child: FocusableActionDetector(
        enabled: _isInteractive,
        mouseCursor: _isInteractive
            ? SystemMouseCursors.click
            : SystemMouseCursors.basic,
        onShowHoverHighlight: (v) => setState(() => _hovered = v),
        onShowFocusHighlight: (v) => setState(() => _focused = v),
        shortcuts: const <ShortcutActivator, Intent>{
          SingleActivator(LogicalKeyboardKey.enter): ActivateIntent(),
          SingleActivator(LogicalKeyboardKey.space): ActivateIntent(),
        },
        actions: <Type, Action<Intent>>{
          ActivateIntent: CallbackAction<ActivateIntent>(
            onInvoke: (_) {
              _toggle();
              return null;
            },
          ),
        },
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: _isInteractive ? _toggle : null,
          child: Opacity(
            opacity: _isInteractive ? 1.0 : 0.45,
            child: widget.label == null
                ? switchTrack
                : Row(
                    mainAxisSize: MainAxisSize.min,
                    children: <Widget>[
                      switchTrack,
                      const SizedBox(width: VoxstenTokens.space8),
                      Flexible(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          mainAxisSize: MainAxisSize.min,
                          children: <Widget>[
                            Text(
                              widget.label!,
                              style: TextStyle(
                                fontSize: 13.0,
                                fontWeight: FontWeight.w500,
                                color: tokens.text,
                              ),
                            ),
                            if (widget.subtitle != null)
                              Text(
                                widget.subtitle!,
                                style: TextStyle(
                                  fontSize: 11.5,
                                  color: tokens.textMuted,
                                ),
                              ),
                          ],
                        ),
                      ),
                    ],
                  ),
          ),
        ),
      ),
    );
  }
}

/// Tactile desktop checkbox with custom vector checkmark and `2px` focus ring.
class VoxCheckbox extends StatefulWidget {
  const VoxCheckbox({
    super.key,
    required this.value,
    required this.onChanged,
    this.label,
    this.subtitle,
    this.semanticLabel,
    this.enabled = true,
  });

  final bool value;
  final ValueChanged<bool>? onChanged;
  final String? label;
  final String? subtitle;
  final String? semanticLabel;
  final bool enabled;

  @override
  State<VoxCheckbox> createState() => _VoxCheckboxState();
}

class _VoxCheckboxState extends State<VoxCheckbox> {
  bool _hovered = false;
  bool _focused = false;

  bool get _isInteractive => widget.enabled && widget.onChanged != null;

  void _toggle() {
    if (_isInteractive) {
      widget.onChanged!(!widget.value);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final duration = tokens.motionDuration(context);

    final box = AnimatedContainer(
      duration: duration,
      width: 18.0,
      height: 18.0,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        color: widget.value
            ? (_hovered && _isInteractive
                  ? tokens.accentHover
                  : tokens.accentFill)
            : (_hovered && _isInteractive
                  ? tokens.surfaceHover
                  : tokens.surface2),
        borderRadius: BorderRadius.circular(4.0),
        border: Border.all(
          color: _focused
              ? tokens.focusRing
              : (widget.value ? tokens.accentFill : tokens.border),
          width: _focused ? 2.0 : 1.0,
        ),
      ),
      child: widget.value
          ? VoxIcon(
              VoxIconData.check,
              size: 12.0,
              strokeWidth: 2.0,
              color: tokens.onAccentFill,
            )
          : null,
    );

    return Semantics(
      checked: widget.value,
      enabled: _isInteractive,
      label:
          widget.semanticLabel ??
          widget.label ??
          (widget.value ? strings.a11yChecked : strings.a11yUnchecked),
      child: FocusableActionDetector(
        enabled: _isInteractive,
        mouseCursor: _isInteractive
            ? SystemMouseCursors.click
            : SystemMouseCursors.basic,
        onShowHoverHighlight: (v) => setState(() => _hovered = v),
        onShowFocusHighlight: (v) => setState(() => _focused = v),
        shortcuts: const <ShortcutActivator, Intent>{
          SingleActivator(LogicalKeyboardKey.enter): ActivateIntent(),
          SingleActivator(LogicalKeyboardKey.space): ActivateIntent(),
        },
        actions: <Type, Action<Intent>>{
          ActivateIntent: CallbackAction<ActivateIntent>(
            onInvoke: (_) {
              _toggle();
              return null;
            },
          ),
        },
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: _isInteractive ? _toggle : null,
          child: Opacity(
            opacity: _isInteractive ? 1.0 : 0.45,
            child: widget.label == null
                ? box
                : Row(
                    mainAxisSize: MainAxisSize.min,
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: <Widget>[
                      Padding(
                        padding: const EdgeInsets.only(top: 1.0),
                        child: box,
                      ),
                      const SizedBox(width: VoxstenTokens.space8),
                      Flexible(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          mainAxisSize: MainAxisSize.min,
                          children: <Widget>[
                            Text(
                              widget.label!,
                              style: TextStyle(
                                fontSize: 13.0,
                                fontWeight: FontWeight.w500,
                                color: tokens.text,
                              ),
                            ),
                            if (widget.subtitle != null)
                              Text(
                                widget.subtitle!,
                                style: TextStyle(
                                  fontSize: 11.5,
                                  color: tokens.textMuted,
                                ),
                              ),
                          ],
                        ),
                      ),
                    ],
                  ),
          ),
        ),
      ),
    );
  }
}

/// Tactile radio option control with `2px` focus ring and exclusive semantics.
class VoxRadio<T> extends StatefulWidget {
  const VoxRadio({
    super.key,
    required this.value,
    required this.groupValue,
    required this.onChanged,
    this.label,
    this.subtitle,
    this.semanticLabel,
    this.enabled = true,
  });

  final T value;
  final T groupValue;
  final ValueChanged<T>? onChanged;
  final String? label;
  final String? subtitle;
  final String? semanticLabel;
  final bool enabled;

  @override
  State<VoxRadio<T>> createState() => _VoxRadioState<T>();
}

class _VoxRadioState<T> extends State<VoxRadio<T>> {
  bool _hovered = false;
  bool _focused = false;

  bool get _isSelected => widget.value == widget.groupValue;
  bool get _isInteractive => widget.enabled && widget.onChanged != null;

  void _select() {
    if (_isInteractive) {
      widget.onChanged!(widget.value);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final duration = tokens.motionDuration(context);

    final circle = AnimatedContainer(
      duration: duration,
      width: 18.0,
      height: 18.0,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        color: _hovered && _isInteractive
            ? tokens.surfaceHover
            : tokens.surface2,
        shape: BoxShape.circle,
        border: Border.all(
          color: _focused
              ? tokens.focusRing
              : (_isSelected ? tokens.accentHover : tokens.border),
          width: _focused || _isSelected ? 2.0 : 1.0,
        ),
      ),
      child: _isSelected
          ? Container(
              width: 8.0,
              height: 8.0,
              decoration: BoxDecoration(
                color: tokens.accentText,
                shape: BoxShape.circle,
              ),
            )
          : null,
    );

    return Semantics(
      inMutuallyExclusiveGroup: true,
      checked: _isSelected,
      enabled: _isInteractive,
      label:
          widget.semanticLabel ??
          widget.label ??
          (_isSelected ? strings.a11ySelected : strings.a11yNotSelected),
      child: FocusableActionDetector(
        enabled: _isInteractive,
        mouseCursor: _isInteractive
            ? SystemMouseCursors.click
            : SystemMouseCursors.basic,
        onShowHoverHighlight: (v) => setState(() => _hovered = v),
        onShowFocusHighlight: (v) => setState(() => _focused = v),
        shortcuts: const <ShortcutActivator, Intent>{
          SingleActivator(LogicalKeyboardKey.enter): ActivateIntent(),
          SingleActivator(LogicalKeyboardKey.space): ActivateIntent(),
        },
        actions: <Type, Action<Intent>>{
          ActivateIntent: CallbackAction<ActivateIntent>(
            onInvoke: (_) {
              _select();
              return null;
            },
          ),
        },
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: _isInteractive ? _select : null,
          child: Opacity(
            opacity: _isInteractive ? 1.0 : 0.45,
            child: widget.label == null
                ? circle
                : Row(
                    mainAxisSize: MainAxisSize.min,
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: <Widget>[
                      Padding(
                        padding: const EdgeInsets.only(top: 1.0),
                        child: circle,
                      ),
                      const SizedBox(width: VoxstenTokens.space8),
                      Flexible(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          mainAxisSize: MainAxisSize.min,
                          children: <Widget>[
                            Text(
                              widget.label!,
                              style: TextStyle(
                                fontSize: 13.0,
                                fontWeight: FontWeight.w500,
                                color: tokens.text,
                              ),
                            ),
                            if (widget.subtitle != null)
                              Text(
                                widget.subtitle!,
                                style: TextStyle(
                                  fontSize: 11.5,
                                  color: tokens.textMuted,
                                ),
                              ),
                          ],
                        ),
                      ),
                    ],
                  ),
          ),
        ),
      ),
    );
  }
}

/// Structured desktop settings row pairing a label/description on the left
/// with an interactive control on the right.
class VoxSettingsRow extends StatelessWidget {
  const VoxSettingsRow({
    super.key,
    required this.title,
    this.subtitle,
    this.leadingIcon,
    this.badge,
    required this.trailing,
    this.showDivider = false,
    this.padding = const EdgeInsets.symmetric(
      horizontal: VoxstenTokens.space16,
      vertical: VoxstenTokens.space12,
    ),
  });

  final String title;
  final String? subtitle;
  final VoxIconData? leadingIcon;
  final Widget? badge;
  final Widget trailing;
  final bool showDivider;
  final EdgeInsetsGeometry padding;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;

    return Container(
      padding: padding,
      decoration: showDivider
          ? BoxDecoration(
              border: Border(bottom: BorderSide(color: tokens.border)),
            )
          : null,
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.center,
        children: <Widget>[
          if (leadingIcon != null) ...<Widget>[
            VoxIcon(leadingIcon!, size: 16.0, color: tokens.textMuted),
            const SizedBox(width: VoxstenTokens.space12),
          ],
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: <Widget>[
                Row(
                  children: <Widget>[
                    Flexible(
                      child: Text(
                        title,
                        style: TextStyle(
                          fontSize: 13.5,
                          fontWeight: FontWeight.w600,
                          color: tokens.text,
                        ),
                      ),
                    ),
                    if (badge != null) ...<Widget>[
                      const SizedBox(width: VoxstenTokens.space8),
                      badge!,
                    ],
                  ],
                ),
                if (subtitle != null && subtitle!.isNotEmpty) ...<Widget>[
                  const SizedBox(height: 2.0),
                  Text(
                    subtitle!,
                    style: TextStyle(
                      fontSize: 12.0,
                      color: tokens.textMuted,
                      height: 1.35,
                    ),
                  ),
                ],
              ],
            ),
          ),
          const SizedBox(width: VoxstenTokens.space16),
          trailing,
        ],
      ),
    );
  }
}

/// High-density selectable desktop list row for History, Folders, Queue, and
/// Application Picker.
class VoxListRow extends StatefulWidget {
  const VoxListRow({
    super.key,
    required this.title,
    this.subtitle,
    this.leading,
    this.leadingIcon,
    this.trailing,
    this.badges = const <Widget>[],
    this.selected = false,
    this.onTap,
    this.onSecondaryTap,
    this.compact = false,
    this.semanticLabel,
  });

  final String title;
  final String? subtitle;
  final Widget? leading;
  final VoxIconData? leadingIcon;
  final Widget? trailing;
  final List<Widget> badges;
  final bool selected;
  final VoidCallback? onTap;
  final VoidCallback? onSecondaryTap;
  final bool compact;
  final String? semanticLabel;

  @override
  State<VoxListRow> createState() => _VoxListRowState();
}

class _VoxListRowState extends State<VoxListRow> {
  bool _hovered = false;
  bool _focused = false;

  bool get _isInteractive => widget.onTap != null;

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final duration = tokens.motionDuration(context);

    final bgColor = widget.selected
        ? tokens.accentFill.withValues(alpha: tokens.isDark ? 0.22 : 0.10)
        : (_hovered && _isInteractive
              ? tokens.surfaceHover
              : Colors.transparent);

    final borderColor = _focused
        ? tokens.focusRing
        : (widget.selected
              ? tokens.accentFill.withValues(alpha: 0.7)
              : Colors.transparent);

    return Semantics(
      button: _isInteractive,
      selected: widget.selected,
      label: widget.semanticLabel ?? widget.title,
      child: FocusableActionDetector(
        enabled: _isInteractive,
        mouseCursor: _isInteractive
            ? SystemMouseCursors.click
            : SystemMouseCursors.basic,
        onShowHoverHighlight: (v) => setState(() => _hovered = v),
        onShowFocusHighlight: (v) => setState(() => _focused = v),
        shortcuts: const <ShortcutActivator, Intent>{
          SingleActivator(LogicalKeyboardKey.enter): ActivateIntent(),
          SingleActivator(LogicalKeyboardKey.space): ActivateIntent(),
        },
        actions: <Type, Action<Intent>>{
          ActivateIntent: CallbackAction<ActivateIntent>(
            onInvoke: (_) {
              widget.onTap?.call();
              return null;
            },
          ),
        },
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTap: widget.onTap,
          onSecondaryTap: widget.onSecondaryTap,
          child: AnimatedContainer(
            duration: duration,
            padding: EdgeInsets.symmetric(
              horizontal: VoxstenTokens.space12,
              vertical: widget.compact
                  ? VoxstenTokens.space8
                  : VoxstenTokens.space12,
            ),
            decoration: BoxDecoration(
              color: bgColor,
              borderRadius: BorderRadius.circular(tokens.radiusSm),
              border: Border.all(
                color: borderColor,
                width: _focused ? 2.0 : 1.0,
              ),
            ),
            child: Row(
              children: <Widget>[
                if (widget.selected) ...<Widget>[
                  Container(
                    width: 3.0,
                    height: widget.compact ? 18.0 : 26.0,
                    decoration: BoxDecoration(
                      color: tokens.accentHover,
                      borderRadius: BorderRadius.circular(1.5),
                    ),
                  ),
                  const SizedBox(width: VoxstenTokens.space8),
                ],
                if (widget.leading != null) ...<Widget>[
                  widget.leading!,
                  const SizedBox(width: VoxstenTokens.space8),
                ] else if (widget.leadingIcon != null) ...<Widget>[
                  VoxIcon(
                    widget.leadingIcon!,
                    size: 16.0,
                    color: widget.selected
                        ? tokens.accentText
                        : tokens.textMuted,
                  ),
                  const SizedBox(width: VoxstenTokens.space8),
                ],
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    mainAxisSize: MainAxisSize.min,
                    children: <Widget>[
                      Text(
                        widget.title,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                          fontSize: 13.0,
                          fontWeight: widget.selected
                              ? FontWeight.w600
                              : FontWeight.w500,
                          color: widget.selected
                              ? tokens.accentText
                              : tokens.text,
                        ),
                      ),
                      if (widget.subtitle != null &&
                          widget.subtitle!.isNotEmpty) ...<Widget>[
                        const SizedBox(height: 2.0),
                        Text(
                          widget.subtitle!,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: TextStyle(
                            fontSize: 11.5,
                            color: tokens.textMuted,
                          ),
                        ),
                      ],
                      if (widget.badges.isNotEmpty) ...<Widget>[
                        const SizedBox(height: VoxstenTokens.space4),
                        Wrap(
                          spacing: VoxstenTokens.space4,
                          runSpacing: VoxstenTokens.space4,
                          children: widget.badges,
                        ),
                      ],
                    ],
                  ),
                ),
                if (widget.trailing != null) ...<Widget>[
                  const SizedBox(width: VoxstenTokens.space8),
                  widget.trailing!,
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// Option descriptor for [VoxCombo].
@immutable
class VoxComboItem<T> {
  const VoxComboItem({
    required this.value,
    required this.label,
    this.subtitle,
    this.icon,
    this.enabled = true,
  });

  final T value;
  final String label;
  final String? subtitle;
  final VoxIconData? icon;
  final bool enabled;
}

/// Tactile desktop combo dropdown with keyboard arrow navigation, `Enter`
/// selection, `Escape` dismissal, and focus restoration.
class VoxCombo<T> extends StatefulWidget {
  const VoxCombo({
    super.key,
    required this.items,
    required this.value,
    required this.onChanged,
    this.placeholder,
    this.width,
    this.height = VoxstenTokens.controlHeight,
    this.enabled = true,
    this.semanticLabel,
    this.tooltip,
  });

  final List<VoxComboItem<T>> items;
  final T? value;
  final ValueChanged<T>? onChanged;
  final String? placeholder;
  final double? width;
  final double height;
  final bool enabled;
  final String? semanticLabel;
  final String? tooltip;

  @override
  State<VoxCombo<T>> createState() => _VoxComboState<T>();
}

class _VoxComboState<T> extends State<VoxCombo<T>> {
  final LayerLink _layerLink = LayerLink();
  final FocusNode _triggerFocusNode = FocusNode(debugLabel: 'VoxComboTrigger');
  final FocusNode _menuFocusNode = FocusNode(debugLabel: 'VoxComboMenu');

  OverlayEntry? _overlayEntry;
  bool _hovered = false;
  bool _focused = false;
  int _highlightedIndex = 0;

  bool get _isOpen => _overlayEntry != null;
  bool get _isInteractive =>
      widget.enabled && widget.onChanged != null && widget.items.isNotEmpty;

  @override
  void dispose() {
    _removeOverlay(restoreFocus: false);
    _triggerFocusNode.dispose();
    _menuFocusNode.dispose();
    super.dispose();
  }

  VoxComboItem<T>? get _selectedItem {
    for (final item in widget.items) {
      if (item.value == widget.value) {
        return item;
      }
    }
    return null;
  }

  void _toggleDropdown() {
    if (!_isInteractive) {
      return;
    }
    if (_isOpen) {
      _removeOverlay(restoreFocus: true);
    } else {
      _openDropdown();
    }
  }

  void _openDropdown() {
    if (!_isInteractive || _isOpen) {
      return;
    }
    final selectedIdx = widget.items.indexWhere(
      (item) => item.value == widget.value,
    );
    _highlightedIndex = selectedIdx >= 0 ? selectedIdx : 0;

    final renderBox = context.findRenderObject() as RenderBox?;
    final triggerWidth = renderBox?.size.width ?? widget.width ?? 220.0;

    _overlayEntry = OverlayEntry(
      builder: (overlayContext) {
        final tokens = context.voxTokens;
        return Stack(
          children: <Widget>[
            Positioned.fill(
              child: GestureDetector(
                behavior: HitTestBehavior.translucent,
                onTap: () => _removeOverlay(restoreFocus: true),
              ),
            ),
            CompositedTransformFollower(
              link: _layerLink,
              showWhenUnlinked: false,
              offset: Offset(0.0, widget.height + 4.0),
              child: Material(
                color: Colors.transparent,
                child: Focus(
                  focusNode: _menuFocusNode,
                  autofocus: true,
                  onKeyEvent: (node, event) {
                    if (event is! KeyDownEvent && event is! KeyRepeatEvent) {
                      return KeyEventResult.ignored;
                    }
                    if (event.logicalKey == LogicalKeyboardKey.escape) {
                      _removeOverlay(restoreFocus: true);
                      return KeyEventResult.handled;
                    }
                    if (event.logicalKey == LogicalKeyboardKey.arrowDown) {
                      _stepHighlight(1);
                      return KeyEventResult.handled;
                    }
                    if (event.logicalKey == LogicalKeyboardKey.arrowUp) {
                      _stepHighlight(-1);
                      return KeyEventResult.handled;
                    }
                    if (event.logicalKey == LogicalKeyboardKey.home) {
                      _setHighlight(0);
                      return KeyEventResult.handled;
                    }
                    if (event.logicalKey == LogicalKeyboardKey.end) {
                      _setHighlight(widget.items.length - 1);
                      return KeyEventResult.handled;
                    }
                    if (event.logicalKey == LogicalKeyboardKey.enter ||
                        event.logicalKey == LogicalKeyboardKey.space) {
                      _commitHighlighted();
                      return KeyEventResult.handled;
                    }
                    return KeyEventResult.ignored;
                  },
                  child: Container(
                    width: math.max(triggerWidth, 180.0),
                    constraints: const BoxConstraints(maxHeight: 280.0),
                    padding: const EdgeInsets.all(VoxstenTokens.space4),
                    decoration: BoxDecoration(
                      color: tokens.surface,
                      borderRadius: BorderRadius.circular(tokens.radiusMd),
                      border: Border.all(color: tokens.border),
                    ),
                    child: ListView.builder(
                      padding: EdgeInsets.zero,
                      shrinkWrap: true,
                      itemCount: widget.items.length,
                      itemBuilder: (context, index) {
                        final item = widget.items[index];
                        final isSelected = item.value == widget.value;
                        final isHighlighted = index == _highlightedIndex;

                        return GestureDetector(
                          behavior: HitTestBehavior.opaque,
                          onTap: item.enabled ? () => _selectItem(item) : null,
                          child: MouseRegion(
                            cursor: item.enabled
                                ? SystemMouseCursors.click
                                : SystemMouseCursors.basic,
                            onEnter: (_) {
                              if (item.enabled) {
                                _setHighlight(index);
                              }
                            },
                            child: Container(
                              padding: const EdgeInsets.symmetric(
                                horizontal: VoxstenTokens.space8,
                                vertical: 7.0,
                              ),
                              decoration: BoxDecoration(
                                color: isHighlighted
                                    ? tokens.surfaceHover
                                    : (isSelected
                                          ? tokens.accentFill.withValues(
                                              alpha: tokens.isDark
                                                  ? 0.22
                                                  : 0.10,
                                            )
                                          : Colors.transparent),
                                borderRadius: BorderRadius.circular(
                                  tokens.radiusSm,
                                ),
                              ),
                              child: Opacity(
                                opacity: item.enabled ? 1.0 : 0.45,
                                child: Row(
                                  children: <Widget>[
                                    if (item.icon != null) ...<Widget>[
                                      VoxIcon(
                                        item.icon!,
                                        size: 14.0,
                                        color: isSelected
                                            ? tokens.accentText
                                            : tokens.textMuted,
                                      ),
                                      const SizedBox(
                                        width: VoxstenTokens.space8,
                                      ),
                                    ],
                                    Expanded(
                                      child: Column(
                                        crossAxisAlignment:
                                            CrossAxisAlignment.start,
                                        mainAxisSize: MainAxisSize.min,
                                        children: <Widget>[
                                          Text(
                                            item.label,
                                            maxLines: 1,
                                            overflow: TextOverflow.ellipsis,
                                            style: TextStyle(
                                              fontSize: 13.0,
                                              fontWeight: isSelected
                                                  ? FontWeight.w600
                                                  : FontWeight.w500,
                                              color: isSelected
                                                  ? tokens.accentText
                                                  : tokens.text,
                                            ),
                                          ),
                                          if (item.subtitle != null &&
                                              item.subtitle!.isNotEmpty)
                                            Text(
                                              item.subtitle!,
                                              maxLines: 1,
                                              overflow: TextOverflow.ellipsis,
                                              style: TextStyle(
                                                fontSize: 11.0,
                                                color: tokens.textMuted,
                                              ),
                                            ),
                                        ],
                                      ),
                                    ),
                                    if (isSelected) ...<Widget>[
                                      const SizedBox(
                                        width: VoxstenTokens.space8,
                                      ),
                                      VoxIcon(
                                        VoxIconData.check,
                                        size: 14.0,
                                        color: tokens.accentText,
                                      ),
                                    ],
                                  ],
                                ),
                              ),
                            ),
                          ),
                        );
                      },
                    ),
                  ),
                ),
              ),
            ),
          ],
        );
      },
    );

    Overlay.of(context).insert(_overlayEntry!);
    setState(() {});
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && _isOpen) {
        _menuFocusNode.requestFocus();
      }
    });
  }

  void _stepHighlight(int delta) {
    if (widget.items.isEmpty) {
      return;
    }
    var next = (_highlightedIndex + delta) % widget.items.length;
    if (next < 0) {
      next += widget.items.length;
    }
    _setHighlight(next);
  }

  void _setHighlight(int index) {
    if (index < 0 || index >= widget.items.length) {
      return;
    }
    _highlightedIndex = index;
    _overlayEntry?.markNeedsBuild();
  }

  void _commitHighlighted() {
    if (_highlightedIndex >= 0 && _highlightedIndex < widget.items.length) {
      final candidate = widget.items[_highlightedIndex];
      if (candidate.enabled) {
        _selectItem(candidate);
      }
    }
  }

  void _selectItem(VoxComboItem<T> item) {
    _removeOverlay(restoreFocus: true);
    widget.onChanged?.call(item.value);
  }

  void _removeOverlay({required bool restoreFocus}) {
    final entry = _overlayEntry;
    if (entry != null) {
      entry.remove();
      _overlayEntry = null;
      if (mounted) {
        setState(() {});
        if (restoreFocus) {
          _triggerFocusNode.requestFocus();
        }
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final duration = tokens.motionDuration(context);
    final selected = _selectedItem;

    Widget trigger = Semantics(
      button: true,
      enabled: _isInteractive,
      expanded: _isOpen,
      label:
          widget.semanticLabel ??
          selected?.label ??
          widget.placeholder ??
          strings.a11yOpenDropdown,
      child: CompositedTransformTarget(
        link: _layerLink,
        child: FocusableActionDetector(
          focusNode: _triggerFocusNode,
          enabled: _isInteractive,
          mouseCursor: _isInteractive
              ? SystemMouseCursors.click
              : SystemMouseCursors.basic,
          onShowHoverHighlight: (v) => setState(() => _hovered = v),
          onShowFocusHighlight: (v) => setState(() => _focused = v),
          shortcuts: const <ShortcutActivator, Intent>{
            SingleActivator(LogicalKeyboardKey.enter): ActivateIntent(),
            SingleActivator(LogicalKeyboardKey.space): ActivateIntent(),
            SingleActivator(LogicalKeyboardKey.arrowDown): ActivateIntent(),
            SingleActivator(LogicalKeyboardKey.arrowUp): ActivateIntent(),
          },
          actions: <Type, Action<Intent>>{
            ActivateIntent: CallbackAction<ActivateIntent>(
              onInvoke: (_) {
                _toggleDropdown();
                return null;
              },
            ),
          },
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: _isInteractive ? _toggleDropdown : null,
            child: AnimatedContainer(
              duration: duration,
              width: widget.width,
              height: widget.height,
              padding: const EdgeInsets.symmetric(
                horizontal: VoxstenTokens.space12,
              ),
              decoration: BoxDecoration(
                color: _hovered && _isInteractive
                    ? tokens.surfaceHover
                    : tokens.surface,
                borderRadius: BorderRadius.circular(tokens.radiusSm),
                border: Border.all(
                  color: (_focused || _isOpen)
                      ? tokens.focusRing
                      : tokens.border,
                  width: (_focused || _isOpen) ? 2.0 : 1.0,
                ),
              ),
              child: Opacity(
                opacity: _isInteractive ? 1.0 : 0.45,
                child: Row(
                  mainAxisSize: widget.width != null
                      ? MainAxisSize.max
                      : MainAxisSize.min,
                  children: <Widget>[
                    if (selected?.icon != null) ...<Widget>[
                      VoxIcon(
                        selected!.icon!,
                        size: 14.0,
                        color: tokens.textMuted,
                      ),
                      const SizedBox(width: VoxstenTokens.space8),
                    ],
                    Flexible(
                      fit: widget.width != null ? FlexFit.tight : FlexFit.loose,
                      child: Text(
                        selected?.label ?? widget.placeholder ?? '',
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(
                          fontSize: 13.0,
                          fontWeight: FontWeight.w500,
                          color: selected != null
                              ? tokens.text
                              : tokens.textMuted,
                        ),
                      ),
                    ),
                    const SizedBox(width: VoxstenTokens.space8),
                    VoxIcon(
                      _isOpen ? VoxIconData.chevronUp : VoxIconData.chevronDown,
                      size: 14.0,
                      color: tokens.textMuted,
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );

    if (widget.tooltip != null && widget.tooltip!.isNotEmpty) {
      trigger = Tooltip(message: widget.tooltip!, child: trigger);
    }

    return trigger;
  }
}
