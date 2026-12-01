import 'package:flutter/services.dart';

import 'voxsten_models.dart';

/// Build-time launch mode of the native Windows runner.
///
/// The mode is a property of the runner build, not of the DLL surface: the
/// runner compiles it in (CMake `VOXSTEN_PRODUCTION_LAUNCH`) and reports it on
/// the `voxsten/launch` channel. Dart never probes which FFI entrypoint the
/// library happens to export, because a library that exports both must still be
/// driven with the single mode its runner was built for.
///
/// - [preview] -- isolated, environment-gated profile. Default and fail-closed.
/// - [production] -- the machine continuity profile with the offline seed
///   beside the executable and no automatic Drive resume.
enum VoxstenLaunchMode {
  preview,
  production;

  /// Runner channel that answers [methodName].
  static const String channelName = 'voxsten/launch';

  /// Method answering with `'production'` or `'preview'`.
  static const String methodName = 'getLaunchMode';

  bool get isProduction => this == VoxstenLaunchMode.production;

  /// Parses the runner's reply. An unknown value is refused rather than
  /// mapped onto a default, so a future runner contract cannot silently
  /// downgrade production into preview or the other way round.
  static VoxstenLaunchMode parse(String? raw) {
    return switch (raw) {
      'production' => VoxstenLaunchMode.production,
      'preview' => VoxstenLaunchMode.preview,
      _ => throw VoxstenException(
        code: 'launch_mode_unknown',
        message: 'Native runner reported an unknown launch mode: $raw',
      ),
    };
  }

  /// Asks the runner which mode it was built for.
  ///
  /// A missing handler means this is not the Windows runner (tests, plain Dart
  /// VM, an older runner). That resolves to [preview], the fail-closed mode:
  /// only a runner that explicitly answers `production` may open the machine
  /// profile.
  static Future<VoxstenLaunchMode> resolve({MethodChannel? channel}) async {
    final host = channel ?? const MethodChannel(channelName);
    final String? raw;
    try {
      raw = await host.invokeMethod<String>(methodName);
    } on MissingPluginException {
      return VoxstenLaunchMode.preview;
    } on PlatformException catch (error) {
      throw VoxstenException(
        code: 'launch_mode_unavailable',
        message: 'Native runner could not report its launch mode: ${error.code}',
      );
    }
    return parse(raw);
  }
}