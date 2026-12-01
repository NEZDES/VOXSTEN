import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:voxsten_flutter/bridge/voxsten_ffi_client.dart';
import 'package:voxsten_flutter/bridge/voxsten_launch.dart';
import 'package:voxsten_flutter/bridge/voxsten_models.dart';
import 'package:voxsten_flutter/main.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  const channel = MethodChannel(VoxstenLaunchMode.channelName);
  final messenger =
      TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;

  tearDown(() => messenger.setMockMethodCallHandler(channel, null));

  test('an older runner without a launch channel stays in preview', () async {
    expect(await VoxstenLaunchMode.resolve(), VoxstenLaunchMode.preview);
    expect(
      VoxstenFfiClient.createSymbolFor(VoxstenLaunchMode.preview),
      'voxsten_service_create',
    );
  });

  testWidgets('an explicit production reply selects only the production ABI', (
    tester,
  ) async {
    final calls = <String>[];
    messenger.setMockMethodCallHandler(channel, (call) async {
      expect(call.method, 'getLaunchMode');
      calls.add('resolve');
      return 'production';
    });
    await tester.pumpWidget(
      VoxstenDesktopBootstrap(
        libraryPath: 'gigaam_desktop_lib.dll',
        openBackend: ({required libraryPath, required launchMode}) {
          expect(libraryPath, 'gigaam_desktop_lib.dll');
          calls.add(VoxstenFfiClient.createSymbolFor(launchMode));
          throw const VoxstenException(code: 'qa_no_backend', message: 'QA');
        },
      ),
    );
    await tester.pumpAndSettle();
    expect(calls, ['resolve', 'voxsten_service_create_windows']);
  });

  testWidgets('an unknown mode never opens either backend', (tester) async {
    messenger.setMockMethodCallHandler(channel, (_) async => 'future-mode');
    await tester.pumpWidget(
      VoxstenDesktopBootstrap(
        libraryPath: 'gigaam_desktop_lib.dll',
        openBackend: ({required libraryPath, required launchMode}) =>
            fail('Unknown launch mode must not open the Rust backend'),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.textContaining('launch_mode_unknown'), findsOneWidget);
  });
}
