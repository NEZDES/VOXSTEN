import 'dart:async';
import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import 'bridge/voxsten_api.dart';
import 'bridge/voxsten_android_host.dart';
import 'bridge/voxsten_ffi_client.dart';
import 'bridge/voxsten_launch.dart';
import 'bridge/voxsten_models.dart';
import 'screens/shell_screen.dart';
import 'state/voxsten_controller.dart';
import 'theme/voxsten_logo.dart';
import 'theme/voxsten_theme.dart';

/// Full VØXSTEN workspace once the native service is up.
class VoxstenApp extends StatelessWidget {
  const VoxstenApp({super.key, required this.controller});

  final VoxstenController controller;

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: controller,
      builder: (context, _) {
        return MaterialApp(
          title: 'VØXSTEN',
          debugShowCheckedModeBanner: false,
          theme: VoxstenTheme.light(),
          darkTheme: VoxstenTheme.dark(),
          themeMode: switch (controller.uiPrefs.theme) {
            'light' => ThemeMode.light,
            'dark' => ThemeMode.dark,
            _ => ThemeMode.system,
          },
          home: ShellScreen(controller: controller),
        );
      },
    );
  }
}

/// Startup fallback shown when the native service cannot be started.
///
/// Reports a stable failure code rather than raw native diagnostics.
class VoxstenStartupFailure extends StatelessWidget {
  const VoxstenStartupFailure({super.key, required this.detail});

  static const Key errorKey = Key('voxsten-startup-failure');

  final String detail;

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'VØXSTEN',
      debugShowCheckedModeBanner: false,
      theme: VoxstenTheme.dark(),
      home: Scaffold(
        backgroundColor: const Color(0xFF121014),
        body: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 640),
            child: Padding(
              padding: const EdgeInsets.all(32),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  const VoxstenLogo(size: 56),
                  const SizedBox(height: 24),
                  const Text(
                    'Не удалось запустить VØXSTEN',
                    style: TextStyle(
                      color: Color(0xFFF2EEF5),
                      fontSize: 22,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                  const SizedBox(height: 12),
                  SelectableText(
                    detail,
                    key: errorKey,
                    style: const TextStyle(
                      color: Color(0xFFB63B60),
                      fontSize: 14,
                      height: 1.5,
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Native library name shipped next to `voxsten.exe`.
const String kNativeLibraryFileName = 'gigaam_desktop_lib.dll';

/// Resolves the absolute native library path for a running desktop build.
String resolveNativeLibraryPath(
  String executablePath, {
  String fileName = kNativeLibraryFileName,
}) {
  return '${File(executablePath).parent.path}${Platform.pathSeparator}$fileName';
}

class VoxstenStartup extends StatefulWidget {
  const VoxstenStartup({
    super.key,
    required this.libraryPath,
    this.openBackend = VoxstenFfiClient.open,
    this.failureHint,
    this.liveCaptureSupported = true,
    this.androidRecorder,
    this.drainSharedAudio,
  });

  final String libraryPath;
  final VoxstenBackend Function({required String libraryPath}) openBackend;

  /// Platform specific remediation line; defaults to the Windows DLL hint.
  final String? failureHint;
  final bool liveCaptureSupported;
  final VoxstenMicrophoneRecorder? androidRecorder;

  /// Android-only explicit share drain; null on desktop and never auto-invoked.
  final Future<List<String>> Function()? drainSharedAudio;

  @override
  State<VoxstenStartup> createState() => _VoxstenStartupState();
}

class _VoxstenStartupState extends State<VoxstenStartup> {
  static const _windowChannel = MethodChannel('voxsten/window');
  VoxstenBackend? _backend;
  VoxstenController? _controller;
  Future<bool>? _closing;
  String _errorCode = 'native_startup_failed';

  @override
  void initState() {
    super.initState();
    _windowChannel.setMethodCallHandler((call) async {
      if (call.method != 'close') throw MissingPluginException();
      return _closing ??= _close().whenComplete(() => _closing = null);
    });
    try {
      final backend = widget.openBackend(libraryPath: widget.libraryPath);
      _backend = backend;
      _controller = VoxstenController(
        backend: backend,
        liveCaptureSupported: widget.liveCaptureSupported,
        androidRecorder: widget.androidRecorder,
        drainSharedAudio: widget.drainSharedAudio,
      );
    } catch (error) {
      _errorCode = switch (error) {
        VoxstenException(:final code) => code,
        ArgumentError() => 'native_library_load_failed',
        _ => 'native_startup_failed',
      };
    }
  }

  Future<bool> _close() async {
    final controller = _controller;
    if (controller == null || _backend == null) return true;
    if (!await controller.prepareWindowClose()) return false;
    final backend = _backend;
    await backend?.dispose();
    _backend = null;
    return true;
  }

  @override
  Widget build(BuildContext context) {
    final controller = _controller;
    if (controller != null) return VoxstenApp(controller: controller);
    final hint =
        widget.failureHint ??
        'Проверьте, что рядом с voxsten.exe есть $kNativeLibraryFileName.';
    return VoxstenStartupFailure(
      detail: 'Не удалось запустить локальное ядро ($_errorCode).\n$hint',
    );
  }

  @override
  void dispose() {
    _windowChannel.setMethodCallHandler(null);
    _controller?.dispose();
    unawaited(_backend?.dispose());
    super.dispose();
  }
}

/// Desktop launch boundary.
///
/// The runner compiles one launch mode in and reports it over
/// [VoxstenLaunchMode.channelName]. Only after that answer is known does the
/// app open a backend, and it opens the one entrypoint that mode names: the
/// isolated preview entrypoint or the machine-profile production entrypoint.
/// A missing answer never guesses -- it stays in the fail-closed preview mode.
typedef VoxstenDesktopBackendOpener =
    VoxstenBackend Function({
      required String libraryPath,
      required VoxstenLaunchMode launchMode,
    });

class VoxstenDesktopBootstrap extends StatefulWidget {
  const VoxstenDesktopBootstrap({
    super.key,
    required this.libraryPath,
    this.resolveLaunchMode = VoxstenLaunchMode.resolve,
    this.openBackend,
  });

  final String libraryPath;
  final Future<VoxstenLaunchMode> Function() resolveLaunchMode;
  final VoxstenDesktopBackendOpener? openBackend;

  @override
  State<VoxstenDesktopBootstrap> createState() =>
      _VoxstenDesktopBootstrapState();
}

class _VoxstenDesktopBootstrapState extends State<VoxstenDesktopBootstrap> {
  VoxstenLaunchMode? _launchMode;
  String? _errorCode;

  @override
  void initState() {
    super.initState();
    unawaited(_resolveLaunchMode());
  }

  Future<void> _resolveLaunchMode() async {
    try {
      final mode = await widget.resolveLaunchMode();
      if (!mounted) return;
      setState(() => _launchMode = mode);
    } on VoxstenException catch (error) {
      if (!mounted) return;
      setState(() => _errorCode = error.code);
    } catch (_) {
      if (!mounted) return;
      setState(() => _errorCode = 'launch_mode_unavailable');
    }
  }

  VoxstenDesktopBackendOpener get _opener =>
      widget.openBackend ??
      ({required libraryPath, required launchMode}) => VoxstenFfiClient.open(
        libraryPath: libraryPath,
        launchMode: launchMode,
      );

  @override
  Widget build(BuildContext context) {
    final mode = _launchMode;
    if (mode == null) {
      final code = _errorCode;
      if (code != null) {
        return VoxstenStartupFailure(
          detail: 'Не удалось определить режим запуска ($code).',
        );
      }
      return const MaterialApp(
        title: 'VØXSTEN',
        debugShowCheckedModeBanner: false,
        home: Scaffold(
          backgroundColor: Color(0xFF121014),
          body: Center(child: CircularProgressIndicator()),
        ),
      );
    }
    final opener = _opener;
    return VoxstenStartup(
      libraryPath: widget.libraryPath,
      openBackend: ({required libraryPath}) =>
          opener(libraryPath: libraryPath, launchMode: mode),
    );
  }
}

/// Opens the Android backend once the host has reported app-private storage.
typedef VoxstenAndroidBackendOpener =
    VoxstenBackend Function({
      required String soname,
      required String privateBasePath,
    });

/// Android launch boundary.
///
/// The native `voxsten/host` channel is the only source of the app sandbox
/// location. Once paths and packaged Essential asset preparation complete, the
/// unchanged [VoxstenStartup] boundary runs the Rust bridge by SONAME with an
/// isolated profile under `filesDir`.
///
/// No desktop profile, DLL path or mock backend is consulted on Android, and
/// the picker/share seam is never drained or enqueued automatically.
class VoxstenAndroidBootstrap extends StatefulWidget {
  const VoxstenAndroidBootstrap({
    super.key,
    required this.host,
    this.openAndroidBackend,
  });

  final VoxstenAndroidHost host;
  final VoxstenAndroidBackendOpener? openAndroidBackend;

  @override
  State<VoxstenAndroidBootstrap> createState() =>
      _VoxstenAndroidBootstrapState();
}

class _VoxstenAndroidBootstrapState extends State<VoxstenAndroidBootstrap> {
  VoxstenAndroidPaths? _paths;
  String? _errorCode;

  @override
  void initState() {
    super.initState();
    unawaited(_resolvePaths());
  }

  Future<void> _resolvePaths() async {
    try {
      final paths = await widget.host.getPaths();
      await widget.host.prepareEssentialAssets();
      if (!mounted) return;
      setState(() => _paths = paths);
    } on VoxstenException catch (error) {
      if (!mounted) return;
      setState(() => _errorCode = error.code);
    } catch (_) {
      if (!mounted) return;
      setState(() => _errorCode = 'android_paths_unavailable');
    }
  }

  VoxstenAndroidBackendOpener get _opener =>
      widget.openAndroidBackend ??
      ({required soname, required privateBasePath}) =>
          VoxstenFfiClient.openAndroid(
            privateBasePath: privateBasePath,
            soname: soname,
            pickAudio: widget.host.pickAudio,
          );

  @override
  Widget build(BuildContext context) {
    final paths = _paths;
    if (paths == null) {
      final code = _errorCode;
      if (code != null) {
        return VoxstenStartupFailure(
          detail: 'Не удалось получить пути приложения ($code).',
        );
      }
      return const MaterialApp(
        title: 'VØXSTEN',
        debugShowCheckedModeBanner: false,
        home: Scaffold(
          backgroundColor: Color(0xFF121014),
          body: Center(child: CircularProgressIndicator()),
        ),
      );
    }
    final opener = _opener;
    return VoxstenStartup(
      libraryPath: kAndroidLibrarySoname,
      failureHint: 'Проверьте, что $kAndroidLibrarySoname входит в APK.',
      liveCaptureSupported: false,
      androidRecorder: widget.host,
      drainSharedAudio: widget.host.drainSharedAudio,
      openBackend: ({required libraryPath}) =>
          opener(soname: libraryPath, privateBasePath: paths.filesDir),
    );
  }
}

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  if (Platform.isAndroid) {
    // Android never derives paths from the desktop executable or profile.
    runApp(VoxstenAndroidBootstrap(host: VoxstenAndroidHost()));
    return;
  }
  runApp(
    VoxstenDesktopBootstrap(
      libraryPath: resolveNativeLibraryPath(Platform.resolvedExecutable),
    ),
  );
}
