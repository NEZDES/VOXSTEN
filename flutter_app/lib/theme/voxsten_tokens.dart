import 'package:flutter/material.dart';

/// Semantic design tokens for VØXSTEN desktop workstation.
///
/// Enforces WCAG AA contrast guardrails:
/// - [accentFill] (`#8F2445`) is strictly for filled primary controls with
///   `#FFFFFF` foregrounds or accent borders — never for small body text on
///   dark surfaces.
/// - [accentText] (`#F4B8C9` on dark, `#7E1D3B` on light) is used for readable
///   rose highlights, active navigation labels, links, and inline accents.
@immutable
class VoxstenTokens extends ThemeExtension<VoxstenTokens> {
  const VoxstenTokens({
    required this.isDark,
    required this.bg,
    required this.surface,
    required this.surface2,
    required this.surfaceHover,
    required this.border,
    required this.accentFill,
    required this.accentHover,
    required this.accentText,
    required this.text,
    required this.textMuted,
    required this.ok,
    required this.warn,
    required this.danger,
    this.radiusSm = radiusSmall,
    this.radiusMd = radiusMedium,
    this.radiusLg = radiusLarge,
  });

  final bool isDark;
  final Color bg;
  final Color surface;
  final Color surface2;
  final Color surfaceHover;
  final Color border;
  final Color accentFill;
  final Color accentHover;
  final Color accentText;
  final Color text;
  final Color textMuted;
  final Color ok;
  final Color warn;
  final Color danger;

  final double radiusSm;
  final double radiusMd;
  final double radiusLg;

  // Radii scale (6 small controls, 8 panels/cards, 10 dialogs).
  static const double radiusSmall = 6.0;
  static const double radiusMedium = 8.0;
  static const double radiusLarge = 10.0;

  // Spacing scale (4 / 8 / 12 / 16 / 24).
  static const double space4 = 4.0;
  static const double space8 = 8.0;
  static const double space12 = 12.0;
  static const double space16 = 16.0;
  static const double space24 = 24.0;

  static const double xs = space4;
  static const double sm = space8;
  static const double md = space12;
  static const double lg = space16;
  static const double xl = space24;

  // Standard tactile desktop control height.
  static const double controlHeight = 34.0;

  // Subtle vertical press offset for tactile buttons (no layout shift).
  static const double pressOffsetY = 0.5;

  // Typography stacks (Windows native system fonts, zero external CDN).
  static const String fontFamily = 'Segoe UI';
  static const List<String> fontFamilyFallback = <String>[
    'Arial',
    'sans-serif',
  ];

  static const String monoFontFamily = 'Cascadia Code';
  static const List<String> monoFontFamilyFallback = <String>[
    'Consolas',
    'Courier New',
    'monospace',
  ];

  // Motion token: 120ms when enabled, Duration.zero when reduced-motion is set.
  static const Duration standardDuration = Duration(milliseconds: 120);

  static Duration motionDurationOf(BuildContext context) {
    final disableAnimations =
        MediaQuery.maybeDisableAnimationsOf(context) ?? false;
    return disableAnimations ? Duration.zero : standardDuration;
  }

  Duration motionDuration(BuildContext context) => motionDurationOf(context);

  // Editorial type roles (Windows system faces, no bundled assets):
  // serif display/reading voice, industrial label voice, neutral UI voice.
  static const String displayFontFamily = 'Georgia';
  static const List<String> displayFontFamilyFallback = <String>[
    'Cambria',
    'Times New Roman',
    'serif',
  ];
  static const String labelFontFamily = 'Bahnschrift';
  static const List<String> labelFontFamilyFallback = <String>[
    'Segoe UI',
    'Arial',
    'sans-serif',
  ];

  /// Graphite night palette: graphite planes, burgundy signal, rose ink.
  static const VoxstenTokens dark = VoxstenTokens(
    isDark: true,
    bg: Color(0xFF121014),
    surface: Color(0xFF1E1C22),
    surface2: Color(0xFF18161C),
    surfaceHover: Color(0xFF25222A),
    border: Color(0xFF332E39),
    accentFill: Color(0xFF8F2445),
    accentHover: Color(0xFFB63B60),
    accentText: Color(0xFFF4B8C9),
    text: Color(0xFFEEEAF1),
    textMuted: Color(0xFFA59EAF),
    ok: Color(0xFF63B892),
    warn: Color(0xFFDDAE5E),
    danger: Color(0xFFE56A7A),
  );

  /// Bone paper palette: same burgundy signal on warm graphite ink.
  static const VoxstenTokens light = VoxstenTokens(
    isDark: false,
    bg: Color(0xFFF4F1EE),
    surface: Color(0xFFFFFFFF),
    surface2: Color(0xFFEBE6E3),
    surfaceHover: Color(0xFFE6E0DD),
    border: Color(0xFFD3CBC8),
    accentFill: Color(0xFF8F2445),
    accentHover: Color(0xFFA83054),
    accentText: Color(0xFF7E1D3B),
    text: Color(0xFF1C181F),
    textMuted: Color(0xFF574F5C),
    ok: Color(0xFF22704F),
    warn: Color(0xFF8A5A12),
    danger: Color(0xFFAE2738),
  );

  /// Deepest plane, used behind the capture stage and the navigation spine.
  Color get ink => isDark ? const Color(0xFF0E0C10) : const Color(0xFFECE7E4);

  /// Tertiary text for timecodes and quiet metadata (AA on [bg]).
  Color get textFaint =>
      isDark ? const Color(0xFF8A8392) : const Color(0xFF6A6170);

  /// Very low-contrast hairline for editorial rules.
  Color get hairline => border.withValues(alpha: isDark ? 0.7 : 0.8);

  /// Burgundy wash behind selected rows and live states.
  Color get accentWash =>
      accentFill.withValues(alpha: isDark ? 0.16 : 0.09);

  /// Secondary readable rose highlight for dark/light subtle indicators.
  Color get accentSubtleText =>
      isDark ? const Color(0xFFD97895) : const Color(0xFF7E1D3B);

  /// Foreground on [accentFill] primary buttons (always crisp white).
  Color get onAccentFill => const Color(0xFFFFFFFF);

  /// Focus ring color with high visibility on both dark and light surfaces.
  Color get focusRing => isDark ? accentText : accentFill;

  /// Monospace text style with tabular numerals for timecodes and counters.
  TextStyle tabularMonoStyle({
    double fontSize = 12.0,
    FontWeight fontWeight = FontWeight.w500,
    Color? color,
    double? height,
    double? letterSpacing,
  }) {
    return TextStyle(
      fontFamily: monoFontFamily,
      fontFamilyFallback: monoFontFamilyFallback,
      fontSize: fontSize,
      fontWeight: fontWeight,
      color: color ?? text,
      height: height ?? 1.25,
      letterSpacing: letterSpacing,
      fontFeatures: const <FontFeature>[FontFeature.tabularFigures()],
    );
  }

  /// Resolves [VoxstenTokens] from the nearest [Theme], falling back to [dark].
  static VoxstenTokens of(BuildContext context) {
    return Theme.of(context).extension<VoxstenTokens>() ?? dark;
  }

  @override
  VoxstenTokens copyWith({
    bool? isDark,
    Color? bg,
    Color? surface,
    Color? surface2,
    Color? surfaceHover,
    Color? border,
    Color? accentFill,
    Color? accentHover,
    Color? accentText,
    Color? text,
    Color? textMuted,
    Color? ok,
    Color? warn,
    Color? danger,
    double? radiusSm,
    double? radiusMd,
    double? radiusLg,
  }) {
    return VoxstenTokens(
      isDark: isDark ?? this.isDark,
      bg: bg ?? this.bg,
      surface: surface ?? this.surface,
      surface2: surface2 ?? this.surface2,
      surfaceHover: surfaceHover ?? this.surfaceHover,
      border: border ?? this.border,
      accentFill: accentFill ?? this.accentFill,
      accentHover: accentHover ?? this.accentHover,
      accentText: accentText ?? this.accentText,
      text: text ?? this.text,
      textMuted: textMuted ?? this.textMuted,
      ok: ok ?? this.ok,
      warn: warn ?? this.warn,
      danger: danger ?? this.danger,
      radiusSm: radiusSm ?? this.radiusSm,
      radiusMd: radiusMd ?? this.radiusMd,
      radiusLg: radiusLg ?? this.radiusLg,
    );
  }

  @override
  VoxstenTokens lerp(ThemeExtension<VoxstenTokens>? other, double t) {
    if (other is! VoxstenTokens) {
      return this;
    }
    return VoxstenTokens(
      isDark: t < 0.5 ? isDark : other.isDark,
      bg: Color.lerp(bg, other.bg, t) ?? bg,
      surface: Color.lerp(surface, other.surface, t) ?? surface,
      surface2: Color.lerp(surface2, other.surface2, t) ?? surface2,
      surfaceHover:
          Color.lerp(surfaceHover, other.surfaceHover, t) ?? surfaceHover,
      border: Color.lerp(border, other.border, t) ?? border,
      accentFill: Color.lerp(accentFill, other.accentFill, t) ?? accentFill,
      accentHover: Color.lerp(accentHover, other.accentHover, t) ?? accentHover,
      accentText: Color.lerp(accentText, other.accentText, t) ?? accentText,
      text: Color.lerp(text, other.text, t) ?? text,
      textMuted: Color.lerp(textMuted, other.textMuted, t) ?? textMuted,
      ok: Color.lerp(ok, other.ok, t) ?? ok,
      warn: Color.lerp(warn, other.warn, t) ?? warn,
      danger: Color.lerp(danger, other.danger, t) ?? danger,
      radiusSm: radiusSm + (other.radiusSm - radiusSm) * t,
      radiusMd: radiusMd + (other.radiusMd - radiusMd) * t,
      radiusLg: radiusLg + (other.radiusLg - radiusLg) * t,
    );
  }
}

extension VoxstenTokensContext on BuildContext {
  VoxstenTokens get voxTokens => VoxstenTokens.of(this);
}
