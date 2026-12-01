import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../l10n/strings.dart';
import '../theme/voxsten_tokens.dart';
import 'vox_icons.dart';
import 'vox_primitives.dart';

/// Focus-trapping, Escape-dismissible desktop modal dialog that restores keyboard
/// focus to the previously focused control on close.
class VoxDialog extends StatelessWidget {
  const VoxDialog({
    super.key,
    required this.title,
    this.subtitle,
    this.icon,
    required this.child,
    this.actions = const <Widget>[],
    this.maxWidth = 520.0,
    this.onClose,
  });

  final String title;
  final String? subtitle;
  final VoxIconData? icon;
  final Widget child;
  final List<Widget> actions;
  final double maxWidth;
  final VoidCallback? onClose;

  /// Shows a modal [VoxDialog] and restores focus to the previously active
  /// [FocusNode] when dismissed.
  static Future<T?> show<T>({
    required BuildContext context,
    required String title,
    String? subtitle,
    VoxIconData? icon,
    required Widget child,
    List<Widget> actions = const <Widget>[],
    double maxWidth = 520.0,
    bool barrierDismissible = true,
  }) async {
    final previousFocus = FocusManager.instance.primaryFocus;
    final duration = VoxstenTokens.motionDurationOf(context);

    try {
      return await showGeneralDialog<T>(
        context: context,
        barrierDismissible: barrierDismissible,
        barrierLabel: VoxStrings.of(context).a11yCloseDialog,
        barrierColor: const Color(0x99000000),
        transitionDuration: duration,
        pageBuilder: (dialogContext, animation, secondaryAnimation) {
          return VoxDialog(
            title: title,
            subtitle: subtitle,
            icon: icon,
            maxWidth: maxWidth,
            actions: actions,
            onClose: () => Navigator.of(dialogContext).maybePop(),
            child: child,
          );
        },
      );
    } finally {
      if (previousFocus != null && previousFocus.canRequestFocus) {
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (previousFocus.canRequestFocus) {
            previousFocus.requestFocus();
          }
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);
    final closeHandler = onClose ?? () => Navigator.of(context).maybePop();

    return FocusTraversalGroup(
      policy: OrderedTraversalPolicy(),
      child: CallbackShortcuts(
        bindings: <ShortcutActivator, VoidCallback>{
          const SingleActivator(LogicalKeyboardKey.escape): closeHandler,
        },
        child: FocusScope(
          autofocus: true,
          child: Center(
            child: Material(
              color: Colors.transparent,
              child: ConstrainedBox(
                constraints: BoxConstraints(
                  maxWidth: maxWidth,
                  maxHeight: MediaQuery.sizeOf(context).height * 0.86,
                ),
                child: Semantics(
                  namesRoute: true,
                  scopesRoute: true,
                  explicitChildNodes: true,
                  label: title,
                  child: Container(
                    margin: const EdgeInsets.all(VoxstenTokens.space24),
                    decoration: BoxDecoration(
                      color: tokens.surface,
                      borderRadius: BorderRadius.circular(tokens.radiusLg),
                      border: Border.all(color: tokens.border),
                    ),
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: <Widget>[
                        // Header
                        Container(
                          padding: const EdgeInsets.symmetric(
                            horizontal: VoxstenTokens.space16,
                            vertical: VoxstenTokens.space12,
                          ),
                          decoration: BoxDecoration(
                            color: tokens.surface2,
                            borderRadius: BorderRadius.vertical(
                              top: Radius.circular(tokens.radiusLg - 1.0),
                            ),
                            border: Border(
                              bottom: BorderSide(color: tokens.border),
                            ),
                          ),
                          child: Row(
                            children: <Widget>[
                              if (icon != null) ...<Widget>[
                                VoxIcon(
                                  icon!,
                                  size: 18.0,
                                  color: tokens.accentText,
                                ),
                                const SizedBox(width: VoxstenTokens.space8),
                              ],
                              Expanded(
                                child: Column(
                                  crossAxisAlignment: CrossAxisAlignment.start,
                                  mainAxisSize: MainAxisSize.min,
                                  children: <Widget>[
                                    Text(
                                      title,
                                      style: TextStyle(
                                        fontSize: 15.0,
                                        fontWeight: FontWeight.w600,
                                        color: tokens.text,
                                      ),
                                    ),
                                    if (subtitle != null &&
                                        subtitle!.isNotEmpty) ...<Widget>[
                                      const SizedBox(height: 2.0),
                                      Text(
                                        subtitle!,
                                        style: TextStyle(
                                          fontSize: 12.0,
                                          color: tokens.textMuted,
                                        ),
                                      ),
                                    ],
                                  ],
                                ),
                              ),
                              VoxIconButton(
                                icon: VoxIconData.close,
                                tooltip: strings.a11yCloseDialog,
                                onPressed: closeHandler,
                              ),
                            ],
                          ),
                        ),
                        // Body
                        Flexible(
                          child: SingleChildScrollView(
                            padding: const EdgeInsets.all(
                              VoxstenTokens.space16,
                            ),
                            child: child,
                          ),
                        ),
                        // Footer actions
                        if (actions.isNotEmpty)
                          Container(
                            padding: const EdgeInsets.symmetric(
                              horizontal: VoxstenTokens.space16,
                              vertical: VoxstenTokens.space12,
                            ),
                            decoration: BoxDecoration(
                              color: tokens.surface2,
                              borderRadius: BorderRadius.vertical(
                                bottom: Radius.circular(tokens.radiusLg - 1.0),
                              ),
                              border: Border(
                                top: BorderSide(color: tokens.border),
                              ),
                            ),
                            child: Row(
                              mainAxisAlignment: MainAxisAlignment.end,
                              children: <Widget>[
                                for (
                                  var i = 0;
                                  i < actions.length;
                                  i++
                                ) ...<Widget>[
                                  if (i > 0)
                                    const SizedBox(width: VoxstenTokens.space8),
                                  actions[i],
                                ],
                              ],
                            ),
                          ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Non-blocking desktop notification toast banner.
class VoxToast extends StatelessWidget {
  const VoxToast({
    super.key,
    required this.message,
    this.title,
    this.tone = VoxBadgeTone.neutral,
    this.icon,
    this.actionLabel,
    this.onAction,
    this.onDismiss,
  });

  final String message;
  final String? title;
  final VoxBadgeTone tone;
  final VoxIconData? icon;
  final String? actionLabel;
  final VoidCallback? onAction;
  final VoidCallback? onDismiss;

  VoxIconData get _resolvedIcon {
    if (icon != null) {
      return icon!;
    }
    return switch (tone) {
      VoxBadgeTone.ok => VoxIconData.ok,
      VoxBadgeTone.warn => VoxIconData.warning,
      VoxBadgeTone.danger => VoxIconData.error,
      VoxBadgeTone.accent => VoxIconData.waveform,
      VoxBadgeTone.neutral => VoxIconData.info,
    };
  }

  /// Displays a floating [VoxToast] in the bottom-right corner of the window.
  static OverlayEntry show(
    BuildContext context, {
    required String message,
    String? title,
    VoxBadgeTone tone = VoxBadgeTone.neutral,
    VoxIconData? icon,
    String? actionLabel,
    VoidCallback? onAction,
    Duration duration = const Duration(seconds: 4),
  }) {
    late final OverlayEntry entry;
    var removed = false;

    void dismiss() {
      if (!removed) {
        removed = true;
        entry.remove();
      }
    }

    entry = OverlayEntry(
      builder: (overlayContext) {
        return Positioned(
          right: VoxstenTokens.space16,
          bottom: 72.0,
          child: Material(
            color: Colors.transparent,
            child: ConstrainedBox(
              constraints: const BoxConstraints(
                minWidth: 260.0,
                maxWidth: 420.0,
              ),
              child: VoxToast(
                message: message,
                title: title,
                tone: tone,
                icon: icon,
                actionLabel: actionLabel,
                onAction: onAction != null
                    ? () {
                        dismiss();
                        onAction();
                      }
                    : null,
                onDismiss: dismiss,
              ),
            ),
          ),
        );
      },
    );

    Overlay.of(context).insert(entry);
    Timer(duration, dismiss);
    return entry;
  }

  @override
  Widget build(BuildContext context) {
    final tokens = context.voxTokens;
    final strings = VoxStrings.of(context);

    final accentColor = switch (tone) {
      VoxBadgeTone.ok => tokens.ok,
      VoxBadgeTone.warn => tokens.warn,
      VoxBadgeTone.danger => tokens.danger,
      VoxBadgeTone.accent => tokens.accentText,
      VoxBadgeTone.neutral => tokens.textMuted,
    };

    return Semantics(
      liveRegion: true,
      child: Container(
        padding: const EdgeInsets.symmetric(
          horizontal: VoxstenTokens.space12,
          vertical: VoxstenTokens.space12,
        ),
        decoration: BoxDecoration(
          color: tokens.surface,
          borderRadius: BorderRadius.circular(tokens.radiusMd),
          border: Border.all(
            color: tone == VoxBadgeTone.neutral
                ? tokens.border
                : accentColor.withValues(alpha: 0.6),
          ),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            VoxIcon(_resolvedIcon, size: 16.0, color: accentColor),
            const SizedBox(width: VoxstenTokens.space8),
            Flexible(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[
                  if (title != null && title!.isNotEmpty)
                    Text(
                      title!,
                      style: TextStyle(
                        fontSize: 12.5,
                        fontWeight: FontWeight.w600,
                        color: tokens.text,
                      ),
                    ),
                  Text(
                    message,
                    style: TextStyle(
                      fontSize: 12.5,
                      color: tokens.text,
                      height: 1.3,
                    ),
                  ),
                ],
              ),
            ),
            if (actionLabel != null && onAction != null) ...<Widget>[
              const SizedBox(width: VoxstenTokens.space8),
              VoxButton.secondary(
                height: 28.0,
                label: actionLabel,
                onPressed: onAction,
              ),
            ],
            if (onDismiss != null) ...<Widget>[
              const SizedBox(width: VoxstenTokens.space4),
              VoxIconButton(
                size: 28.0,
                iconSize: 14.0,
                icon: VoxIconData.close,
                tooltip: strings.actionDismiss,
                onPressed: onDismiss,
              ),
            ],
          ],
        ),
      ),
    );
  }
}
