import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:voxsten_flutter/bridge/mock_voxsten_backend.dart';
import 'package:voxsten_flutter/bridge/voxsten_models.dart';
import 'package:voxsten_flutter/screens/settings_screen.dart';
import 'package:voxsten_flutter/state/voxsten_controller.dart';
import 'package:voxsten_flutter/theme/voxsten_theme.dart';
import 'package:voxsten_flutter/l10n/strings.dart';

/// Records which backend commands the panel actually issues, and lets a test
/// choose the reported base-model state. No real files, profiles or network.
class RecordingModelBackend extends MockVoxstenBackend {
  RecordingModelBackend({super.initialPreferences, ModelStatus? status})
    : status =
          status ??
          const ModelStatus(
            installed: true,
            downloading: false,
            downloadedBytes: 0,
            totalBytes: 224893347,
          );

  ModelStatus status;
  final List<String> calls = <String>[];
  final List<String> selectedIds = <String>[];

  @override
  Future<ModelStatus> modelStatus() async => status;

  @override
  Future<AsrModelCatalog> listAsrModels() async => AsrModelCatalog(
    selected: selectedIds.isEmpty ? 'v3_e2e_ctc.int8' : selectedIds.last,
    variants: const <VariantInfo>[
      VariantInfo(
        id: 'v3_e2e_ctc.int8',
        displayName: 'GigaAM v3 E2E CTC (INT8)',
        precision: 'int8',
        backend: 'native-ort',
        recommendedUse: 'Быстрый русский',
        vramHintMb: 450,
        totalBytes: 224893347,
        installed: true,
      ),
      VariantInfo(
        id: 'v3_ctc.fp32',
        displayName: 'GigaAM v3 CTC (FP32)',
        precision: 'fp32',
        backend: 'native-ort',
        recommendedUse: 'Максимальная точность',
        vramHintMb: 900,
        totalBytes: 419430400,
        installed: true,
      ),
      VariantInfo(
        id: 'v3_rnnt.int8',
        displayName: 'GigaAM v3 RNNT (INT8)',
        precision: 'int8',
        backend: 'native-ort',
        recommendedUse: 'Длинные записи',
        vramHintMb: 620,
        totalBytes: 335544320,
        installed: false,
      ),
    ],
  );

  @override
  Future<void> selectAsrModel(String variant) async {
    calls.add('select:$variant');
    selectedIds.add(variant);
  }

  @override
  Future<void> downloadModel({String? variant}) async {
    calls.add('download:${variant ?? '-'}');
  }

  @override
  Future<void> cancelModelDownload() async {
    calls.add('cancel');
  }

  Future<void> pumpPanel(
    WidgetTester tester,
    VoxstenController controller,
  ) async {
    await tester.binding.setSurfaceSize(const Size(1280, 900));
    await tester.pumpWidget(
      MaterialApp(
        theme: VoxstenTheme.dark(),
        home: ListenableBuilder(
          listenable: controller,
          builder: (_, _) => VoxStringsScope(
            strings: VoxStrings.fromLocale(controller.uiPrefs.locale),
            child: Scaffold(body: SettingsScreen(controller: controller)),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
  }
}

void main() {
  testWidgets(
    'models section lists the real catalogue with installed and active facts',
    (tester) async {
      final backend = RecordingModelBackend();
      final controller = VoxstenController(backend: backend, autoInit: false);
      addTearDown(controller.dispose);
      await controller.initialize();
      controller.openSettings(SettingsSection.models);

      await backend.pumpPanel(tester, controller);

      // The deep link to SettingsSection.models lands on the catalog section.
      expect(find.text('Модель распознавания речи'), findsOneWidget);
      expect(find.text('Полностью установлен'), findsOneWidget);

      // Every catalogue entry is shown, not a hard-coded subset.
      expect(find.text('GigaAM v3 E2E CTC (INT8)'), findsOneWidget);
      expect(find.text('GigaAM v3 CTC (FP32)'), findsOneWidget);
      expect(find.text('GigaAM v3 RNNT (INT8)'), findsOneWidget);

      // Only the installed variant that is the backend's current selection is
      // marked active; installed-but-not-selected is not active.
      expect(find.text('Активна'), findsOneWidget);
      final activeRow = tester
          .widgetList(
            find.byKey(const ValueKey<String>('model-row-v3_e2e_ctc.int8')),
          )
          .single;
      expect(activeRow, isNotNull);
      expect(
        find.descendant(
          of: find.byKey(const ValueKey<String>('model-row-v3_e2e_ctc.int8')),
          matching: find.text('Активна'),
        ),
        findsOneWidget,
      );
      expect(
        find.descendant(
          of: find.byKey(const ValueKey<String>('model-row-v3_ctc.fp32')),
          matching: find.text('Активна'),
        ),
        findsNothing,
      );

      // Installed-but-not-selected offers "Выбрать".
      expect(
        find.byKey(const ValueKey<String>('model-select-v3_ctc.fp32')),
        findsOneWidget,
      );
      // The not-installed variant offers an explicit download, labelled as such.
      expect(
        find.byKey(const ValueKey<String>('model-download-v3_rnnt.int8')),
        findsOneWidget,
      );

      // Nothing was downloaded or selected just by opening the panel.
      expect(backend.calls, isEmpty);
      expect(controller.modelStatus.downloading, isFalse);
      expect(controller.asrCatalog?.selected, 'v3_e2e_ctc.int8');
    },
  );

  testWidgets(
    'selecting an installed variant switches the active model through the controller',
    (tester) async {
      final backend = RecordingModelBackend();
      final controller = VoxstenController(backend: backend, autoInit: false);
      addTearDown(controller.dispose);
      await controller.initialize();
      controller.openSettings(SettingsSection.models);

      await backend.pumpPanel(tester, controller);

      final select = find.byKey(
        const ValueKey<String>('model-select-v3_ctc.fp32'),
      );
      await tester.ensureVisible(select);
      await tester.tap(select);
      await tester.pumpAndSettle();

      expect(backend.calls, <String>['select:v3_ctc.fp32']);
      expect(controller.asrCatalog?.selected, 'v3_ctc.fp32');
      expect(find.text('Активна'), findsOneWidget);
      expect(
        find.descendant(
          of: find.byKey(const ValueKey<String>('model-row-v3_ctc.fp32')),
          matching: find.text('Активна'),
        ),
        findsOneWidget,
      );
      // Selecting a model never triggers a download.
      expect(backend.calls.where((c) => c.startsWith('download')), isEmpty);
      await tester.pump(const Duration(seconds: 4));
    },
  );

  testWidgets('an installed variant is never offered for download', (
    tester,
  ) async {
    final backend = RecordingModelBackend();
    final controller = VoxstenController(backend: backend, autoInit: false);
    addTearDown(controller.dispose);
    await controller.initialize();

    await backend.pumpPanel(tester, controller);

    expect(
      find.byKey(const ValueKey<String>('model-download-v3_e2e_ctc.int8')),
      findsNothing,
    );
    expect(
      find.byKey(const ValueKey<String>('model-download-v3_ctc.fp32')),
      findsNothing,
    );
    expect(find.text('Скачать модель'), findsOneWidget);
  });
}
