import 'package:flutter/widgets.dart';

import 'voxsten_tokens.dart';

/// Editorial type system for the VØXSTEN consumer surface.
///
/// Three voices, all Windows system faces with honest fallbacks:
/// * **serif** (Georgia) — headlines and the reading column: the text is the
///   product, so it is set like a page, not like a log;
/// * **industrial** (Bahnschrift) — eyebrows, counters and the live timer;
/// * **neutral** (Segoe UI) — controls and short UI copy.
abstract final class VxType {
  static TextStyle display(VoxstenTokens t, {double size = 44.0, Color? color}) {
    return TextStyle(
      fontFamily: VoxstenTokens.displayFontFamily,
      fontFamilyFallback: VoxstenTokens.displayFontFamilyFallback,
      fontSize: size,
      height: 1.08,
      letterSpacing: size > 30 ? -0.8 : -0.3,
      fontWeight: FontWeight.w400,
      color: color ?? t.text,
    );
  }

  static TextStyle headline(VoxstenTokens t, {double size = 24.0, Color? color}) {
    return TextStyle(
      fontFamily: VoxstenTokens.displayFontFamily,
      fontFamilyFallback: VoxstenTokens.displayFontFamilyFallback,
      fontSize: size,
      height: 1.2,
      letterSpacing: -0.2,
      fontWeight: FontWeight.w400,
      color: color ?? t.text,
    );
  }

  static TextStyle title(VoxstenTokens t, {double size = 15.0, Color? color}) {
    return TextStyle(
      fontFamily: VoxstenTokens.fontFamily,
      fontFamilyFallback: VoxstenTokens.fontFamilyFallback,
      fontSize: size,
      height: 1.3,
      fontWeight: FontWeight.w600,
      color: color ?? t.text,
    );
  }

  static TextStyle body(VoxstenTokens t, {double size = 14.0, Color? color}) {
    return TextStyle(
      fontFamily: VoxstenTokens.fontFamily,
      fontFamilyFallback: VoxstenTokens.fontFamilyFallback,
      fontSize: size,
      height: 1.5,
      fontWeight: FontWeight.w400,
      color: color ?? t.text,
    );
  }

  static TextStyle small(VoxstenTokens t, {double size = 12.5, Color? color}) {
    return TextStyle(
      fontFamily: VoxstenTokens.fontFamily,
      fontFamilyFallback: VoxstenTokens.fontFamilyFallback,
      fontSize: size,
      height: 1.4,
      fontWeight: FontWeight.w400,
      color: color ?? t.textMuted,
    );
  }

  static TextStyle control(VoxstenTokens t, {double size = 13.5, Color? color}) {
    return TextStyle(
      fontFamily: VoxstenTokens.fontFamily,
      fontFamilyFallback: VoxstenTokens.fontFamilyFallback,
      fontSize: size,
      height: 1.2,
      letterSpacing: 0.1,
      fontWeight: FontWeight.w600,
      color: color ?? t.text,
    );
  }

  /// Uppercase tracked label. Callers pass already-uppercased copy so the
  /// semantics tree reads the natural word.
  static TextStyle eyebrow(VoxstenTokens t, {Color? color, double size = 11.0}) {
    return TextStyle(
      fontFamily: VoxstenTokens.labelFontFamily,
      fontFamilyFallback: VoxstenTokens.labelFontFamilyFallback,
      fontSize: size,
      height: 1.2,
      letterSpacing: 1.8,
      fontWeight: FontWeight.w600,
      color: color ?? t.textMuted,
    );
  }

  /// Long-form reading voice for transcripts, summaries and proofreads.
  static TextStyle reading(VoxstenTokens t, {double size = 17.0, Color? color}) {
    return TextStyle(
      fontFamily: VoxstenTokens.displayFontFamily,
      fontFamilyFallback: VoxstenTokens.displayFontFamilyFallback,
      fontSize: size,
      height: 1.68,
      fontWeight: FontWeight.w400,
      color: color ?? t.text,
    );
  }

  /// Large industrial numerals (live timer, counters).
  static TextStyle numeral(VoxstenTokens t, {double size = 72.0, Color? color}) {
    return TextStyle(
      fontFamily: VoxstenTokens.labelFontFamily,
      fontFamilyFallback: VoxstenTokens.labelFontFamilyFallback,
      fontSize: size,
      height: 1.0,
      letterSpacing: size > 40 ? -1.0 : 0.0,
      fontWeight: FontWeight.w300,
      color: color ?? t.text,
      fontFeatures: const <FontFeature>[FontFeature.tabularFigures()],
    );
  }

  static TextStyle mono(VoxstenTokens t, {double size = 12.0, Color? color}) {
    return t.tabularMonoStyle(fontSize: size, color: color ?? t.textFaint);
  }
}
