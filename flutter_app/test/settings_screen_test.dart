import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:voxsten_flutter/bridge/mock_voxsten_backend.dart';
import 'package:voxsten_flutter/bridge/voxsten_models.dart';
import 'package:voxsten_flutter/screens/shell_screen.dart';
import 'package:voxsten_flutter/state/voxsten_controller.dart';
import 'package:voxsten_flutter/theme/voxsten_theme.dart';
import 'package:voxsten_flutter/widgets/vox_controls.dart';

void main() {
  testWidgets(
    'settings entry opens the native panel and persists theme and language',
    (tester) async {
      final backend = MockVoxstenBackend(
        initialPreferences: const UiPreferences(theme: 'dark', locale: 'ru'),
      );
      final controller = VoxstenController(backend: backend, autoInit: false);
      addTearDown(controller.dispose);
      await controller.initialize();

      await tester.binding.setSurfaceSize(const Size(1440, 900));
      addTearDown(() => tester.binding.setSurfaceSize(null));

      await tester.pumpWidget(
        MaterialApp(
          theme: VoxstenTheme.dark(),
          home: ShellScreen(controller: controller),
        ),
      );
      await tester.pumpAndSettle();

      // The redesigned shell exposes settings as a keyed icon action.
      final settingsEntry = find.byKey(
        const ValueKey<String>('shell-settings'),
      );
      expect(settingsEntry, findsOneWidget);
      await tester.ensureVisible(settingsEntry);
      await tester.tap(settingsEntry);
      await tester.pumpAndSettle();

      expect(find.text('Интерфейс и язык'), findsOneWidget);
      expect(controller.settingsOpen, isTrue);

      // The panel renders the preference the controller loaded from the
      // native service. The dialog also carries unrelated segmented lists in
      // diagnostics mode, so target the appearance rows by their values.
      final themeOptions = tester
          .widgetList<VoxSegmented<String>>(
            find.byWidgetPredicate(
              (widget) =>
                  widget is VoxSegmented<String> &&
                  (widget.value == 'dark' || widget.value == 'ru'),
            ),
          )
          .toList();
      expect(themeOptions, hasLength(2));
      expect(themeOptions.first.value, 'dark');
      expect(themeOptions.last.value, 'ru');

      await tester.tap(find.text('Светлая (Warm Paper)').last);
      await tester.pumpAndSettle();
      expect(controller.uiPrefs.theme, 'light');
      expect((await backend.getUiPreferences()).theme, 'light');

      await tester.tap(find.text('English (EN)'));
      await tester.pumpAndSettle();
      expect(controller.uiPrefs.locale, 'en');
      expect((await backend.getUiPreferences()).locale, 'en');

      // Unrelated preference fields stay as they were.
      final saved = await backend.getUiPreferences();
      expect(saved.sidebarWidth, const UiPreferences().sidebarWidth);
    },
  );
}
