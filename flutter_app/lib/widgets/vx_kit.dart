import 'dart:math' as math;

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../theme/voxsten_tokens.dart';
import '../theme/vx_type.dart';
import 'vox_icons.dart';

/// Interaction state handed to [VxPressable] builders.
@immutable
class VxState {
  const VxState({
    required this.hovered,
    required this.pressed,
    required this.focused,
    required this.enabled,
    required this.selected,
  });

  final bool hovered;
  final bool pressed;
  final bool focused;
  final bool enabled;
  final bool selected;

  bool get lit => hovered || focused;
}

/// Base interactive surface: mouse, touch and keyboard (Enter/Space) parity,
/// visible keyboard focus, button semantics. All VØXSTEN controls build on it.
class VxPressable extends StatefulWidget {
  const VxPressable({
    super.key,
    required this.onTap,
    required this.builder,
    this.semanticLabel,
    this.tooltip,
    this.selected = false,
    this.focusNode,
    this.autofocus = false,
    this.onLongPress,
    this.onDoubleTap,
    this.toggled,
  });

  final VoidCallback? onTap;
  final VoidCallback? onLongPress;
  final VoidCallback? onDoubleTap;
  final Widget Function(BuildContext context, VxState state) builder;
  final String? semanticLabel;
  final String? tooltip;
  final bool selected;
  final bool? toggled;
  final FocusNode? focusNode;
  final bool autofocus;

  @override
  State<VxPressable> createState() => _VxPressableState();
}

class _VxPressableState extends State<VxPressable> {
  bool _hovered = false;
  bool _pressed = false;
  bool _focused = false;

  bool get _enabled => widget.onTap != null;

  @override
  Widget build(BuildContext context) {
    final state = VxState(
      hovered: _hovered && _enabled,
      pressed: _pressed && _enabled,
      focused: _focused && _enabled,
      enabled: _enabled,
      selected: widget.selected,
    );
    Widget child = FocusableActionDetector(
      enabled: _enabled,
      focusNode: widget.focusNode,
      autofocus: widget.autofocus,
      mouseCursor: _enabled ? SystemMouseCursors.click : MouseCursor.defer,
      onShowHoverHighlight: (v) => setState(() => _hovered = v),
      onShowFocusHighlight: (v) => setState(() => _focused = v),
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
        onTapDown: _enabled ? (_) => setState(() => _pressed = true) : null,
        onTapUp: _enabled ? (_) => setState(() => _pressed = false) : null,
        onTapCancel: _enabled ? () => setState(() => _pressed = false) : null,
        onTap: widget.onTap,
        onLongPress: widget.onLongPress,
        onDoubleTap: widget.onDoubleTap,
        child: widget.builder(context, state),
      ),
    );
    child = Semantics(
      button: true,
      enabled: _enabled,
      selected: widget.selected,
      toggled: widget.toggled,
      label: widget.semanticLabel,
      child: child,
    );
    if (widget.tooltip != null && widget.tooltip!.isNotEmpty) {
      child = Tooltip(message: widget.tooltip!, child: child);
    }
    return child;
  }
}

/// Keyboard focus outline drawn outside the control (no layout shift).
BoxDecoration vxFocusDecoration(
  VoxstenTokens t, {
  required bool focused,
  double radius = 6.0,
  Color? color,
  BoxBorder? border,
}) {
  return BoxDecoration(
    color: color,
    borderRadius: BorderRadius.circular(radius),
    border: focused ? Border.all(color: t.focusRing, width: 2.0) : border,
  );
}

enum VxButtonKind { primary, outline, quiet, danger }

/// Text button family. Primary is the only filled burgundy surface on screen.
class VxButton extends StatelessWidget {
  const VxButton({
    super.key,
    required this.label,
    required this.onPressed,
    this.kind = VxButtonKind.outline,
    this.icon,
    this.dense = false,
    this.large = false,
    this.tooltip,
    this.expand = false,
    this.trailing,
  });

  const VxButton.primary({
    super.key,
    required this.label,
    required this.onPressed,
    this.icon,
    this.dense = false,
    this.large = false,
    this.tooltip,
    this.expand = false,
    this.trailing,
  }) : kind = VxButtonKind.primary;

  const VxButton.quiet({
    super.key,
    required this.label,
    required this.onPressed,
    this.icon,
    this.dense = false,
    this.large = false,
    this.tooltip,
    this.expand = false,
    this.trailing,
  }) : kind = VxButtonKind.quiet;

  const VxButton.danger({
    super.key,
    required this.label,
    required this.onPressed,
    this.icon,
    this.dense = false,
    this.large = false,
    this.tooltip,
    this.expand = false,
    this.trailing,
  }) : kind = VxButtonKind.danger;

  final String label;
  final VoidCallback? onPressed;
  final VxButtonKind kind;
  final VoxIconData? icon;
  final bool dense;
  final bool large;
  final String? tooltip;
  final bool expand;
  final Widget? trailing;

  @override
  Widget build(BuildContext context) {
    final t = context.voxTokens;
    final duration = VoxstenTokens.motionDurationOf(context);
    final height = large ? 54.0 : (dense ? 34.0 : 42.0);
    return VxPressable(
      onTap: onPressed,
      tooltip: tooltip,
      semanticLabel: label,
      builder: (context, s) {
        Color bg;
        Color fg;
        Color? borderColor;
        switch (kind) {
          case VxButtonKind.primary:
            bg = s.lit || s.pressed ? t.accentHover : t.accentFill;
            fg = t.onAccentFill;
          case VxButtonKind.outline:
            bg = s.lit ? t.surfaceHover : Colors.transparent;
            fg = t.text;
            borderColor = s.lit ? t.textMuted : t.border;
          case VxButtonKind.quiet:
            bg = s.lit ? t.surfaceHover : Colors.transparent;
            fg = s.lit ? t.text : t.textMuted;
          case VxButtonKind.danger:
            bg = s.lit ? t.danger.withValues(alpha: 0.12) : Colors.transparent;
            fg = t.danger;
            borderColor = t.danger.withValues(alpha: s.lit ? 0.8 : 0.45);
        }
        final content = Row(
          mainAxisSize: expand ? MainAxisSize.max : MainAxisSize.min,
          mainAxisAlignment: MainAxisAlignment.center,
          children: <Widget>[
            if (icon != null) ...<Widget>[
              VoxIcon(icon!, size: large ? 18.0 : 16.0, color: fg),
              SizedBox(width: label.isEmpty ? 0 : 8.0),
            ],
            Flexible(
              child: Text(
                label,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: VxType.control(t, size: large ? 15.0 : 13.5, color: fg),
              ),
            ),
            if (trailing != null) ...<Widget>[
              const SizedBox(width: 8.0),
              trailing!,
            ],
          ],
        );
        return AnimatedOpacity(
          duration: duration,
          opacity: s.enabled ? 1.0 : 0.4,
          child: AnimatedContainer(
            duration: duration,
            height: height,
            padding: EdgeInsets.symmetric(
              horizontal: kind == VxButtonKind.quiet ? 10.0 : (large ? 24.0 : 16.0),
            ),
            transform: Matrix4.translationValues(0, s.pressed ? 0.5 : 0, 0),
            decoration: BoxDecoration(
              color: bg,
              borderRadius: BorderRadius.circular(large ? 8.0 : 6.0),
              border: s.focused
                  ? Border.all(color: t.focusRing, width: 2.0)
                  : (borderColor != null ? Border.all(color: borderColor) : null),
            ),
            child: Center(widthFactor: 1.0, child: content),
          ),
        );
      },
    );
  }
}

/// Icon-only action. Tooltip doubles as the accessible label.
class VxIconAction extends StatelessWidget {
  const VxIconAction({
    super.key,
    required this.icon,
    required this.tooltip,
    required this.onPressed,
    this.selected = false,
    this.size = 40.0,
    this.iconSize = 18.0,
    this.color,
  });

  final VoxIconData icon;
  final String tooltip;
  final VoidCallback? onPressed;
  final bool selected;
  final double size;
  final double iconSize;
  final Color? color;

  @override
  Widget build(BuildContext context) {
    final t = context.voxTokens;
    return VxPressable(
      onTap: onPressed,
      tooltip: tooltip,
      semanticLabel: tooltip,
      selected: selected,
      builder: (context, s) {
        final fg = color ??
            (selected ? t.accentText : (s.lit ? t.text : t.textMuted));
        return AnimatedOpacity(
          duration: VoxstenTokens.motionDurationOf(context),
          opacity: s.enabled ? 1.0 : 0.35,
          child: Container(
            width: size,
            height: size,
            decoration: vxFocusDecoration(
              t,
              focused: s.focused,
              radius: 6.0,
              color: s.hovered || selected ? t.surfaceHover : null,
            ),
            alignment: Alignment.center,
            child: VoxIcon(icon, size: iconSize, color: fg),
          ),
        );
      },
    );
  }
}

/// Uppercase tracked label in the industrial voice.
class VxEyebrow extends StatelessWidget {
  const VxEyebrow(this.text, {super.key, this.color, this.size = 11.0});

  final String text;
  final Color? color;
  final double size;

  @override
  Widget build(BuildContext context) {
    final t = context.voxTokens;
    return Semantics(
      label: text,
      excludeSemantics: true,
      child: Text(
        text.toUpperCase(),
        style: VxType.eyebrow(t, color: color, size: size),
      ),
    );
  }
}

/// Hairline rule.
class VxRule extends StatelessWidget {
  const VxRule({super.key, this.vertical = false, this.color, this.indent = 0});

  final bool vertical;
  final Color? color;
  final double indent;

  @override
  Widget build(BuildContext context) {
    final c = color ?? context.voxTokens.hairline;
    if (vertical) {
      return Container(width: 1.0, color: c);
    }
    return Container(
      height: 1.0,
      margin: EdgeInsets.only(left: indent),
      color: c,
    );
  }
}

/// One option in a [VxChoice].
@immutable
class VxOption<T> {
  const VxOption(this.value, this.label, {this.icon});

  final T value;
  final String label;
  final VoxIconData? icon;
}

/// Typographic single-choice selector: words with an underline, not pills.
class VxChoice<T> extends StatelessWidget {
  const VxChoice({
    super.key,
    required this.value,
    required this.options,
    required this.onChanged,
    this.keyPrefix,
    this.enabled = true,
  });

  final T value;
  final List<VxOption<T>> options;
  final ValueChanged<T> onChanged;
  final String? keyPrefix;
  final bool enabled;

  @override
  Widget build(BuildContext context) {
    final t = context.voxTokens;
    final duration = VoxstenTokens.motionDurationOf(context);
    return Semantics(
      container: true,
      child: Wrap(
        spacing: 4.0,
        runSpacing: 4.0,
        children: <Widget>[
          for (final option in options)
            VxPressable(
              key: keyPrefix == null
                  ? null
                  : ValueKey<String>('$keyPrefix-${option.value}'),
              onTap: enabled ? () => onChanged(option.value) : null,
              selected: option.value == value,
              semanticLabel: option.label,
              builder: (context, s) {
                final selected = option.value == value;
                return AnimatedContainer(
                  duration: duration,
                  constraints: const BoxConstraints(minHeight: 40.0),
                  padding: const EdgeInsets.symmetric(horizontal: 12.0),
                  decoration: BoxDecoration(
                    color: s.hovered ? t.surfaceHover : null,
                    borderRadius: BorderRadius.circular(4.0),
                    border: s.focused
                        ? Border.all(color: t.focusRing, width: 2.0)
                        : Border(
                            bottom: BorderSide(
                              color: selected ? t.accentHover : Colors.transparent,
                              width: 2.0,
                            ),
                          ),
                  ),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: <Widget>[
                      if (option.icon != null) ...<Widget>[
                        VoxIcon(
                          option.icon!,
                          size: 15.0,
                          color: selected ? t.accentText : t.textMuted,
                        ),
                        const SizedBox(width: 6.0),
                      ],
                      Text(
                        option.label,
                        style: VxType.control(
                          t,
                          color: selected ? t.text : t.textMuted,
                        ).copyWith(
                          fontWeight: selected ? FontWeight.w600 : FontWeight.w500,
                        ),
                      ),
                    ],
                  ),
                );
              },
            ),
        ],
      ),
    );
  }
}

/// Compact on/off switch with a label row.
class VxSwitchRow extends StatelessWidget {
  const VxSwitchRow({
    super.key,
    required this.title,
    required this.value,
    required this.onChanged,
    this.subtitle,
  });

  final String title;
  final String? subtitle;
  final bool value;
  final ValueChanged<bool>? onChanged;

  @override
  Widget build(BuildContext context) {
    final t = context.voxTokens;
    final duration = VoxstenTokens.motionDurationOf(context);
    return VxPressable(
      onTap: onChanged == null ? null : () => onChanged!(!value),
      toggled: value,
      semanticLabel: title,
      builder: (context, s) => Container(
        constraints: const BoxConstraints(minHeight: 48.0),
        padding: const EdgeInsets.symmetric(vertical: 6.0, horizontal: 4.0),
        decoration: vxFocusDecoration(t, focused: s.focused, radius: 6.0),
        child: Row(
          children: <Widget>[
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[
                  Text(title, style: VxType.body(t)),
                  if (subtitle != null)
                    Text(subtitle!, style: VxType.small(t)),
                ],
              ),
            ),
            const SizedBox(width: 12.0),
            AnimatedOpacity(
              duration: duration,
              opacity: s.enabled ? 1.0 : 0.4,
              child: AnimatedContainer(
                duration: duration,
                width: 38.0,
                height: 22.0,
                padding: const EdgeInsets.all(3.0),
                decoration: BoxDecoration(
                  color: value ? t.accentFill : t.surface2,
                  borderRadius: BorderRadius.circular(11.0),
                  border: Border.all(color: value ? t.accentFill : t.border),
                ),
                child: AnimatedAlign(
                  duration: duration,
                  alignment: value ? Alignment.centerRight : Alignment.centerLeft,
                  child: Container(
                    width: 14.0,
                    height: 14.0,
                    decoration: BoxDecoration(
                      shape: BoxShape.circle,
                      color: value ? t.onAccentFill : t.textMuted,
                    ),
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Minimal text field: quiet fill, hairline, burgundy focus.
class VxTextField extends StatelessWidget {
  const VxTextField({
    super.key,
    this.controller,
    this.hint,
    this.label,
    this.onChanged,
    this.onSubmitted,
    this.focusNode,
    this.prefixIcon,
    this.suffix,
    this.maxLines = 1,
    this.minLines,
    this.autofocus = false,
    this.style,
    this.dense = false,
    this.enabled = true,
  });

  final TextEditingController? controller;
  final String? hint;
  final String? label;
  final ValueChanged<String>? onChanged;
  final ValueChanged<String>? onSubmitted;
  final FocusNode? focusNode;
  final VoxIconData? prefixIcon;
  final Widget? suffix;
  final int? maxLines;
  final int? minLines;
  final bool autofocus;
  final TextStyle? style;
  final bool dense;
  final bool enabled;

  @override
  Widget build(BuildContext context) {
    final t = context.voxTokens;
    OutlineInputBorder border(Color c, [double w = 1.0]) => OutlineInputBorder(
      borderRadius: BorderRadius.circular(6.0),
      borderSide: BorderSide(color: c, width: w),
    );
    return TextField(
      controller: controller,
      focusNode: focusNode,
      autofocus: autofocus,
      enabled: enabled,
      maxLines: maxLines,
      minLines: minLines,
      onChanged: onChanged,
      onSubmitted: onSubmitted,
      style: style ?? VxType.body(t),
      cursorColor: t.accentText,
      decoration: InputDecoration(
        isDense: true,
        hintText: hint,
        labelText: label,
        labelStyle: VxType.small(t),
        floatingLabelStyle: VxType.small(t, color: t.accentText),
        hintStyle: VxType.body(t, color: t.textFaint),
        filled: true,
        fillColor: t.surface2,
        contentPadding: EdgeInsets.symmetric(
          horizontal: 12.0,
          vertical: dense ? 10.0 : 13.0,
        ),
        prefixIcon: prefixIcon == null
            ? null
            : Padding(
                padding: const EdgeInsets.only(left: 12.0, right: 8.0),
                child: VoxIcon(prefixIcon!, size: 16.0, color: t.textMuted),
              ),
        prefixIconConstraints: const BoxConstraints(minWidth: 36.0),
        suffixIcon: suffix,
        enabledBorder: border(t.border),
        disabledBorder: border(t.border.withValues(alpha: 0.5)),
        focusedBorder: border(t.accentHover, 1.5),
        border: border(t.border),
      ),
    );
  }
}

/// Thin progress line. `null` value renders a static, motion-free busy band.
class VxProgressLine extends StatelessWidget {
  const VxProgressLine({super.key, this.value, this.height = 2.0, this.label});

  final double? value;
  final double height;
  final String? label;

  @override
  Widget build(BuildContext context) {
    final t = context.voxTokens;
    final v = value?.clamp(0.0, 1.0);
    return Semantics(
      label: label,
      value: v == null ? null : '${(v * 100).round()}%',
      child: LayoutBuilder(
        builder: (context, c) {
          final w = c.maxWidth.isFinite ? c.maxWidth : 200.0;
          return Container(
            height: height,
            width: w,
            color: t.border,
            alignment: Alignment.centerLeft,
            child: v == null
                ? Row(
                    children: <Widget>[
                      for (var i = 0; i < 3; i++) ...<Widget>[
                        Container(
                          width: w * 0.12,
                          height: height,
                          color: t.accentHover.withValues(alpha: 1.0 - i * 0.3),
                        ),
                        SizedBox(width: w * 0.04),
                      ],
                    ],
                  )
                : AnimatedContainer(
                    duration: VoxstenTokens.motionDurationOf(context),
                    width: w * v,
                    height: height,
                    color: t.accentHover,
                  ),
          );
        },
      ),
    );
  }
}

/// Segmented audio level meter (no ticker; follows controller polling).
class VxLevelMeter extends StatelessWidget {
  const VxLevelMeter({
    super.key,
    required this.level,
    required this.label,
    this.segments = 28,
    this.active = true,
  });

  final double level;
  final String label;
  final int segments;
  final bool active;

  @override
  Widget build(BuildContext context) {
    final t = context.voxTokens;
    final normalized = active ? math.sqrt(level.clamp(0.0, 1.0)) : 0.0;
    final lit = (normalized * segments).round();
    return Semantics(
      label: label,
      value: '${(level.clamp(0.0, 1.0) * 100).round()}%',
      excludeSemantics: true,
      child: Row(
        children: <Widget>[
          SizedBox(width: 96.0, child: VxEyebrow(label, size: 10.0)),
          Expanded(
            child: Row(
              children: <Widget>[
                for (var i = 0; i < segments; i++)
                  Expanded(
                    child: Container(
                      height: 14.0,
                      margin: const EdgeInsets.symmetric(horizontal: 1.0),
                      decoration: BoxDecoration(
                        borderRadius: BorderRadius.circular(1.0),
                        color: i < lit
                            ? (i >= segments - 2
                                  ? t.danger
                                  : (i >= segments * 0.7
                                        ? t.accentText
                                        : t.accentHover))
                            : t.border.withValues(alpha: 0.55),
                      ),
                    ),
                  ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

enum VxTone { neutral, ok, warn, danger, accent }

Color vxToneColor(VoxstenTokens t, VxTone tone) => switch (tone) {
  VxTone.neutral => t.textMuted,
  VxTone.ok => t.ok,
  VxTone.warn => t.warn,
  VxTone.danger => t.danger,
  VxTone.accent => t.accentText,
};

/// Inline status strip: hairline accent bar, plain message, optional details.
class VxNotice extends StatefulWidget {
  const VxNotice({
    super.key,
    required this.message,
    this.tone = VxTone.neutral,
    this.details,
    this.actionLabel,
    this.onAction,
    this.onDismiss,
    this.dismissLabel = 'Dismiss',
    this.detailsLabel = 'Details',
  });

  final String message;
  final VxTone tone;
  final String? details;
  final String? actionLabel;
  final VoidCallback? onAction;
  final VoidCallback? onDismiss;
  final String dismissLabel;
  final String detailsLabel;

  @override
  State<VxNotice> createState() => _VxNoticeState();
}

class _VxNoticeState extends State<VxNotice> {
  bool _open = false;

  @override
  Widget build(BuildContext context) {
    final t = context.voxTokens;
    final c = vxToneColor(t, widget.tone);
    final hasDetails = widget.details != null && widget.details!.trim().isNotEmpty;
    return Semantics(
      liveRegion: true,
      container: true,
      child: Container(
        decoration: BoxDecoration(
          color: c.withValues(alpha: 0.08),
          border: Border(left: BorderSide(color: c, width: 2.0)),
        ),
        padding: const EdgeInsets.fromLTRB(14.0, 8.0, 6.0, 8.0),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            Row(
              children: <Widget>[
                Expanded(
                  child: Text(widget.message, style: VxType.body(t, size: 13.5)),
                ),
                if (hasDetails)
                  VxButton.quiet(
                    dense: true,
                    label: widget.detailsLabel,
                    onPressed: () => setState(() => _open = !_open),
                  ),
                if (widget.actionLabel != null && widget.onAction != null)
                  VxButton.quiet(
                    dense: true,
                    label: widget.actionLabel!,
                    onPressed: widget.onAction,
                  ),
                if (widget.onDismiss != null)
                  VxIconAction(
                    icon: VoxIconData.close,
                    tooltip: widget.dismissLabel,
                    size: 32.0,
                    iconSize: 14.0,
                    onPressed: widget.onDismiss,
                  ),
              ],
            ),
            if (_open && hasDetails)
              Padding(
                padding: const EdgeInsets.only(top: 6.0, right: 8.0),
                child: SelectableText(
                  widget.details!,
                  style: VxType.mono(t, size: 11.5),
                ),
              ),
          ],
        ),
      ),
    );
  }
}

/// A menu entry for [VxMenu].
@immutable
class VxMenuItem {
  const VxMenuItem({
    required this.label,
    this.onTap,
    this.icon,
    this.danger = false,
    this.key,
    this.children,
  });

  final String label;
  final VoidCallback? onTap;
  final VoxIconData? icon;
  final bool danger;
  final Key? key;
  final List<VxMenuItem>? children;
}

/// Keyboard-navigable popup menu anchored to an icon action.
class VxMenu extends StatelessWidget {
  const VxMenu({
    super.key,
    required this.items,
    required this.tooltip,
    this.icon = VoxIconData.chevronDown,
    this.label,
    this.dense = false,
  });

  final List<VxMenuItem> items;
  final String tooltip;
  final VoxIconData icon;
  final String? label;
  final bool dense;

  Widget _build(BuildContext context, VxMenuItem item) {
    final t = context.voxTokens;
    final color = item.danger ? t.danger : t.text;
    final leading = item.icon == null
        ? null
        : VoxIcon(item.icon!, size: 15.0, color: item.danger ? t.danger : t.textMuted);
    if (item.children != null) {
      return SubmenuButton(
        key: item.key,
        leadingIcon: leading,
        menuChildren: <Widget>[
          for (final child in item.children!) _build(context, child),
        ],
        child: Text(item.label, style: VxType.body(t, size: 13.5, color: color)),
      );
    }
    return MenuItemButton(
      key: item.key,
      leadingIcon: leading,
      onPressed: item.onTap,
      child: Text(item.label, style: VxType.body(t, size: 13.5, color: color)),
    );
  }

  @override
  Widget build(BuildContext context) {
    return MenuAnchor(
      menuChildren: <Widget>[for (final item in items) _build(context, item)],
      builder: (context, controller, _) {
        void toggle() => controller.isOpen ? controller.close() : controller.open();
        if (label != null) {
          return VxButton(
            label: label!,
            dense: dense,
            tooltip: tooltip,
            onPressed: toggle,
            trailing: VoxIcon(
              VoxIconData.chevronDown,
              size: 14.0,
              color: context.voxTokens.textMuted,
            ),
            icon: icon == VoxIconData.chevronDown ? null : icon,
          );
        }
        return VxIconAction(
          icon: icon,
          tooltip: tooltip,
          onPressed: toggle,
          size: dense ? 34.0 : 40.0,
        );
      },
    );
  }
}

/// VØXSTEN wordmark; the Ø carries the burgundy signal.
class VxWordmark extends StatelessWidget {
  const VxWordmark({super.key, this.size = 15.0, this.showVendor = false});

  final double size;
  final bool showVendor;

  @override
  Widget build(BuildContext context) {
    final t = context.voxTokens;
    final style = TextStyle(
      fontFamily: VoxstenTokens.labelFontFamily,
      fontFamilyFallback: VoxstenTokens.labelFontFamilyFallback,
      fontSize: size,
      fontWeight: FontWeight.w600,
      letterSpacing: size * 0.22,
      color: t.text,
      height: 1.0,
    );
    return Semantics(
      label: 'VØXSTEN',
      excludeSemantics: true,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          Text.rich(
            TextSpan(
              style: style,
              children: <InlineSpan>[
                const TextSpan(text: 'V'),
                TextSpan(text: 'Ø', style: style.copyWith(color: t.accentText)),
                const TextSpan(text: 'XSTEN'),
              ],
            ),
          ),
          if (showVendor) ...<Widget>[
            SizedBox(height: size * 0.45),
            Text(
              'NZDS/SOFTWARE',
              style: VxType.eyebrow(t, size: math.max(8.5, size * 0.58)),
            ),
          ],
        ],
      ),
    );
  }
}

/// Editorial modal: serif title, plain body, right-aligned actions.
class VxDialog extends StatelessWidget {
  const VxDialog({
    super.key,
    required this.title,
    required this.child,
    required this.actions,
    this.maxWidth = 460.0,
  });

  final String title;
  final Widget child;
  final List<Widget> actions;
  final double maxWidth;

  static Future<T?> show<T>({
    required BuildContext context,
    required String title,
    required Widget Function(BuildContext dialogContext) builder,
    required List<Widget> Function(BuildContext dialogContext) actions,
    double maxWidth = 460.0,
  }) async {
    final route = RawDialogRoute<T>(
      barrierDismissible: true,
      barrierLabel: title,
      barrierColor: const Color(0xA0060508),
      transitionDuration: VoxstenTokens.motionDurationOf(context),
      pageBuilder: (dialogContext, _, _) => VxDialog(
        title: title,
        maxWidth: maxWidth,
        actions: actions(dialogContext),
        child: builder(dialogContext),
      ),
    );
    final result = await Navigator.of(context, rootNavigator: true).push(route);
    // Text fields still use their controllers during the exit transition.
    await route.completed;
    return result;
  }

  @override
  Widget build(BuildContext context) {
    final t = context.voxTokens;
    return CallbackShortcuts(
      bindings: <ShortcutActivator, VoidCallback>{
        const SingleActivator(LogicalKeyboardKey.escape): () =>
            Navigator.of(context).maybePop(),
      },
      child: FocusScope(
        autofocus: true,
        child: Center(
          child: Material(
            type: MaterialType.transparency,
            child: Semantics(
              scopesRoute: true,
              namesRoute: true,
              explicitChildNodes: true,
              label: title,
              child: Container(
                constraints: BoxConstraints(maxWidth: maxWidth),
                margin: const EdgeInsets.all(20.0),
                padding: const EdgeInsets.fromLTRB(28.0, 26.0, 28.0, 20.0),
                decoration: BoxDecoration(
                  color: t.surface,
                  borderRadius: BorderRadius.circular(10.0),
                  border: Border.all(color: t.border),
                  boxShadow: const <BoxShadow>[
                    BoxShadow(color: Color(0x80000000), blurRadius: 40.0),
                  ],
                ),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    Text(title, style: VxType.headline(t, size: 22.0)),
                    const SizedBox(height: 14.0),
                    Flexible(child: SingleChildScrollView(child: child)),
                    const SizedBox(height: 22.0),
                    Wrap(
                      alignment: WrapAlignment.end,
                      spacing: 8.0,
                      runSpacing: 8.0,
                      children: actions,
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Destructive/consequential confirmation. Resolves `true` only on confirm.
Future<bool> vxConfirm(
  BuildContext context, {
  required String title,
  required String body,
  required String confirmLabel,
  required String cancelLabel,
  bool danger = true,
}) async {
  final t = context.voxTokens;
  final result = await VxDialog.show<bool>(
    context: context,
    title: title,
    builder: (_) => Text(body, style: VxType.body(t, color: t.textMuted)),
    actions: (dialogContext) => <Widget>[
      VxButton.quiet(
        key: const ValueKey<String>('confirm-cancel'),
        label: cancelLabel,
        onPressed: () => Navigator.of(dialogContext).pop(false),
      ),
      danger
          ? VxButton.danger(
              key: const ValueKey<String>('confirm-accept'),
              label: confirmLabel,
              onPressed: () => Navigator.of(dialogContext).pop(true),
            )
          : VxButton.primary(
              key: const ValueKey<String>('confirm-accept'),
              label: confirmLabel,
              onPressed: () => Navigator.of(dialogContext).pop(true),
            ),
    ],
  );
  return result == true;
}

/// Single-line text prompt (rename, new folder). Returns trimmed text or null.
Future<String?> vxPrompt(
  BuildContext context, {
  required String title,
  required String confirmLabel,
  required String cancelLabel,
  String initial = '',
  String? hint,
}) async {
  final controller = TextEditingController(text: initial);
  controller.selection = TextSelection(baseOffset: 0, extentOffset: initial.length);
  try {
    final result = await VxDialog.show<String>(
      context: context,
      title: title,
      builder: (dialogContext) => VxTextField(
        key: const ValueKey<String>('prompt-field'),
        controller: controller,
        autofocus: true,
        hint: hint,
        onSubmitted: (v) => Navigator.of(dialogContext).pop(v),
      ),
      actions: (dialogContext) => <Widget>[
        VxButton.quiet(
          label: cancelLabel,
          onPressed: () => Navigator.of(dialogContext).pop(),
        ),
        VxButton.primary(
          key: const ValueKey<String>('prompt-accept'),
          label: confirmLabel,
          onPressed: () => Navigator.of(dialogContext).pop(controller.text),
        ),
      ],
    );
    final trimmed = result?.trim();
    return (trimmed == null || trimmed.isEmpty) ? null : trimmed;
  } finally {
    controller.dispose();
  }
}

/// Section header used across screens: eyebrow + optional trailing action.
class VxSectionHeader extends StatelessWidget {
  const VxSectionHeader(this.label, {super.key, this.trailing});

  final String label;
  final Widget? trailing;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.only(bottom: 10.0),
      child: Row(
        children: <Widget>[
          Expanded(child: VxEyebrow(label)),
          ?trailing,
        ],
      ),
    );
  }
}
