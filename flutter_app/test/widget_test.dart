import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:voxsten_flutter/bridge/mock_voxsten_backend.dart';
import 'package:voxsten_flutter/main.dart';
import 'package:voxsten_flutter/screens/shell_screen.dart';

void main() {
  test(
    'resolves the DLL beside the executable, not in the working directory',
    () {
      final sep = Platform.pathSeparator;
      const directory = 'VØXSTEN preview';
      expect(
        resolveNativeLibraryPath('$directory${sep}voxsten.exe'),
        '$directory$sep$kNativeLibraryFileName',
      );
    },
  );

  testWidgets('the native startup boundary feeds the real shell', (
    tester,
  ) async {
    final backend = MockVoxstenBackend();
    await tester.binding.setSurfaceSize(const Size(1180, 760));
    addTearDown(() => tester.binding.setSurfaceSize(null));
    await tester.pumpWidget(
      VoxstenStartup(
        libraryPath: 'test-library.dll',
        openBackend: ({required libraryPath}) => backend,
      ),
    );
    await tester.pump();
    final shell = tester.widget<ShellScreen>(find.byType(ShellScreen));
    expect(shell.controller.backend, same(backend));
    expect(find.byKey(VoxstenStartupFailure.errorKey), findsNothing);
    await tester.pumpWidget(const SizedBox.shrink());
  });

  testWidgets('missing DLL shows diagnostics without building a shell', (
    tester,
  ) async {
    await tester.pumpWidget(
      const VoxstenStartup(libraryPath: 'missing_voxsten_test_library.dll'),
    );
    final error = tester.widget<SelectableText>(
      find.byKey(VoxstenStartupFailure.errorKey),
    );
    expect(error.data, contains('native_library_load_failed'));
    expect(error.data, contains(kNativeLibraryFileName));
    expect(find.byType(ShellScreen), findsNothing);
  });
}
