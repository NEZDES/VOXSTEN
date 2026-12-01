import 'package:flutter/material.dart';

import 'voxsten_tokens.dart';

/// Builds deterministic Windows desktop [ThemeData] for VØXSTEN without relying
/// on `uses-material-design: true` or external font assets.
abstract final class VoxstenTheme {
  static ThemeData dark() => fromTokens(VoxstenTokens.dark);

  static ThemeData light() => fromTokens(VoxstenTokens.light);

  /// Resolves `'dark'`, `'light'`, or `'system'` against [platformBrightness].
  static ThemeData resolve({
    required String preference,
    Brightness platformBrightness = Brightness.dark,
  }) {
    final normalized = preference.trim().toLowerCase();
    if (normalized == 'light') {
      return light();
    }
    if (normalized == 'dark') {
      return dark();
    }
    return platformBrightness == Brightness.light ? light() : dark();
  }

  static ThemeData fromTokens(VoxstenTokens tokens) {
    final brightness = tokens.isDark ? Brightness.dark : Brightness.light;
    final baseTextStyle = TextStyle(
      fontFamily: VoxstenTokens.fontFamily,
      fontFamilyFallback: VoxstenTokens.fontFamilyFallback,
      color: tokens.text,
      height: 1.38,
    );

    final textTheme = TextTheme(
      headlineLarge: baseTextStyle.copyWith(
        fontSize: 22,
        fontWeight: FontWeight.w600,
        letterSpacing: -0.3,
      ),
      headlineMedium: baseTextStyle.copyWith(
        fontSize: 18,
        fontWeight: FontWeight.w600,
        letterSpacing: -0.2,
      ),
      headlineSmall: baseTextStyle.copyWith(
        fontSize: 15,
        fontWeight: FontWeight.w600,
      ),
      titleLarge: baseTextStyle.copyWith(
        fontSize: 15,
        fontWeight: FontWeight.w600,
      ),
      titleMedium: baseTextStyle.copyWith(
        fontSize: 13,
        fontWeight: FontWeight.w600,
      ),
      titleSmall: baseTextStyle.copyWith(
        fontSize: 12,
        fontWeight: FontWeight.w600,
      ),
      bodyLarge: baseTextStyle.copyWith(
        fontSize: 14,
        fontWeight: FontWeight.w400,
        height: 1.45,
      ),
      bodyMedium: baseTextStyle.copyWith(
        fontSize: 13,
        fontWeight: FontWeight.w400,
        height: 1.4,
      ),
      bodySmall: baseTextStyle.copyWith(
        fontSize: 12,
        fontWeight: FontWeight.w400,
        color: tokens.textMuted,
      ),
      labelLarge: baseTextStyle.copyWith(
        fontSize: 13,
        fontWeight: FontWeight.w500,
      ),
      labelMedium: baseTextStyle.copyWith(
        fontSize: 12,
        fontWeight: FontWeight.w500,
        color: tokens.textMuted,
      ),
      labelSmall: baseTextStyle.copyWith(
        fontSize: 11,
        fontWeight: FontWeight.w500,
        color: tokens.textMuted,
      ),
    );

    final colorScheme = ColorScheme(
      brightness: brightness,
      primary: tokens.accentFill,
      onPrimary: tokens.onAccentFill,
      secondary: tokens.accentText,
      onSecondary: tokens.bg,
      error: tokens.danger,
      onError: tokens.onAccentFill,
      surface: tokens.surface,
      onSurface: tokens.text,
      outline: tokens.border,
    );

    return ThemeData(
      useMaterial3: true,
      brightness: brightness,
      fontFamily: VoxstenTokens.fontFamily,
      fontFamilyFallback: VoxstenTokens.fontFamilyFallback,
      colorScheme: colorScheme,
      scaffoldBackgroundColor: tokens.bg,
      canvasColor: tokens.surface,
      cardColor: tokens.surface,
      dividerColor: tokens.border,
      splashFactory: NoSplash.splashFactory,
      highlightColor: Colors.transparent,
      hoverColor: tokens.surfaceHover,
      focusColor: tokens.focusRing.withValues(alpha: 0.2),
      textTheme: textTheme,
      textSelectionTheme: TextSelectionThemeData(
        cursorColor: tokens.accentText,
        selectionColor: tokens.accentFill.withValues(alpha: 0.35),
        selectionHandleColor: tokens.accentHover,
      ),
      tooltipTheme: TooltipThemeData(
        waitDuration: const Duration(milliseconds: 350),
        showDuration: const Duration(seconds: 3),
        padding: const EdgeInsets.symmetric(
          horizontal: VoxstenTokens.space8,
          vertical: VoxstenTokens.space4,
        ),
        decoration: BoxDecoration(
          color: tokens.isDark ? tokens.surface2 : tokens.text,
          borderRadius: BorderRadius.circular(tokens.radiusSm),
          border: Border.all(color: tokens.border),
        ),
        textStyle: baseTextStyle.copyWith(
          fontSize: 11.5,
          fontWeight: FontWeight.w500,
          color: tokens.isDark ? tokens.text : tokens.surface,
        ),
      ),
      scrollbarTheme: ScrollbarThemeData(
        thumbColor: WidgetStateProperty.resolveWith((states) {
          if (states.contains(WidgetState.hovered) ||
              states.contains(WidgetState.dragged)) {
            return tokens.textMuted.withValues(alpha: 0.55);
          }
          return tokens.border;
        }),
        thickness: const WidgetStatePropertyAll<double>(6.0),
        radius: const Radius.circular(3.0),
      ),
      menuTheme: MenuThemeData(
        style: MenuStyle(
          backgroundColor: WidgetStatePropertyAll<Color>(tokens.surface),
          surfaceTintColor: const WidgetStatePropertyAll<Color>(
            Colors.transparent,
          ),
          elevation: const WidgetStatePropertyAll<double>(8.0),
          shadowColor: const WidgetStatePropertyAll<Color>(Color(0x66000000)),
          padding: const WidgetStatePropertyAll<EdgeInsets>(
            EdgeInsets.symmetric(vertical: 6.0),
          ),
          shape: WidgetStatePropertyAll<OutlinedBorder>(
            RoundedRectangleBorder(
              borderRadius: BorderRadius.circular(tokens.radiusMd),
              side: BorderSide(color: tokens.border),
            ),
          ),
        ),
      ),
      menuButtonTheme: MenuButtonThemeData(
        style: ButtonStyle(
          minimumSize: const WidgetStatePropertyAll<Size>(Size(200.0, 40.0)),
          padding: const WidgetStatePropertyAll<EdgeInsets>(
            EdgeInsets.symmetric(horizontal: 16.0),
          ),
          foregroundColor: WidgetStateProperty.resolveWith((states) {
            if (states.contains(WidgetState.disabled)) {
              return tokens.textMuted.withValues(alpha: 0.5);
            }
            return tokens.text;
          }),
          backgroundColor: WidgetStateProperty.resolveWith((states) {
            if (states.contains(WidgetState.hovered) ||
                states.contains(WidgetState.focused)) {
              return tokens.surfaceHover;
            }
            return Colors.transparent;
          }),
          overlayColor: const WidgetStatePropertyAll<Color>(Colors.transparent),
          textStyle: WidgetStatePropertyAll<TextStyle>(
            baseTextStyle.copyWith(fontSize: 13.5, fontWeight: FontWeight.w500),
          ),
        ),
      ),
      sliderTheme: SliderThemeData(
        trackHeight: 2.0,
        activeTrackColor: tokens.accentHover,
        inactiveTrackColor: tokens.border,
        thumbColor: tokens.accentText,
        overlayColor: tokens.accentFill.withValues(alpha: 0.18),
        thumbShape: const RoundSliderThumbShape(enabledThumbRadius: 6.0),
        overlayShape: const RoundSliderOverlayShape(overlayRadius: 16.0),
        showValueIndicator: ShowValueIndicator.never,
      ),
      extensions: <ThemeExtension<dynamic>>[tokens],
    );
  }
}
