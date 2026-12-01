import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:voxsten_flutter/bridge/mock_voxsten_backend.dart';
import 'package:voxsten_flutter/bridge/voxsten_models.dart';
import 'package:voxsten_flutter/screens/summary_settings_panel.dart';
import 'package:voxsten_flutter/state/voxsten_controller.dart';
import 'package:voxsten_flutter/theme/voxsten_theme.dart';

/// Behavior of the summary / LLM settings panel, exercised through the real
/// [VoxstenController] over a recording [MockVoxstenBackend]. Each test names
/// the production change that would break it.
///
/// The recording backend proves the two hard safety rules: opening or saving
/// the panel never touches the network or a download, and no transcript is ever
/// summarized/sent from here.
class _RecordingBackend extends MockVoxstenBackend {
  int summarySettingsSaves = 0;
  int networkCalls = 0;
  int setKeyCalls = 0;
  int installCalls = 0;
  int downloadCalls = 0;
  String? lastKey;
  String? lastKeyEndpoint;
  SummarySettings? lastSaved;

  void resetCounters() {
    summarySettingsSaves = 0;
    networkCalls = 0;
    setKeyCalls = 0;
    installCalls = 0;
    downloadCalls = 0;
    lastKey = null;
    lastKeyEndpoint = null;
    lastSaved = null;
  }

  @override
  Future<void> saveSummarySettings(SummarySettings settings) {
    summarySettingsSaves++;
    lastSaved = settings;
    return super.saveSummarySettings(settings);
  }

  @override
  Future<List<String>> listSummaryModels() {
    networkCalls++;
    return super.listSummaryModels();
  }

  @override
  Future<List<String>> listSummaryApiModels({
    required String endpoint,
    required String key,
  }) {
    networkCalls++;
    return super.listSummaryApiModels(endpoint: endpoint, key: key);
  }

  @override
  Future<String> summarizeOllama({
    required String id,
    String? model,
    required String prompt,
    double? temperature,
    int? maxTokens,
    int? timeoutSecs,
  }) {
    networkCalls++;
    return super.summarizeOllama(
      id: id,
      model: model,
      prompt: prompt,
      temperature: temperature,
      maxTokens: maxTokens,
      timeoutSecs: timeoutSecs,
    );
  }

  @override
  Future<String> summarizeGguf({
    required String id,
    required String modelPath,
    required String prompt,
  }) {
    networkCalls++;
    return super.summarizeGguf(id: id, modelPath: modelPath, prompt: prompt);
  }

  @override
  Future<String> summarizeApi({
    required String id,
    required String endpoint,
    required String model,
    required String prompt,
    double? temperature,
    int? maxTokens,
    int? timeoutSecs,
  }) {
    networkCalls++;
    return super.summarizeApi(
      id: id,
      endpoint: endpoint,
      model: model,
      prompt: prompt,
      temperature: temperature,
      maxTokens: maxTokens,
      timeoutSecs: timeoutSecs,
    );
  }

  @override
  Future<List<String>> testExternalStt({ExternalSttConfig? config}) {
    networkCalls++;
    return super.testExternalStt(config: config);
  }

  @override
  Future<void> setSummaryApiKey({
    required String key,
    required String endpoint,
  }) {
    setKeyCalls++;
    lastKey = key;
    lastKeyEndpoint = endpoint;
    return super.setSummaryApiKey(key: key, endpoint: endpoint);
  }

  @override
  Future<void> installSummaryRuntime() {
    installCalls++;
    return super.installSummaryRuntime();
  }

  @override
  Future<String> downloadSummaryModel() {
    downloadCalls++;
    return super.downloadSummaryModel();
  }
}

void main() {
  Future<(VoxstenController, _RecordingBackend)> boot(
    WidgetTester tester, {
    SummarySettings? seed,
    WorkstationSettings? workstation,
  }) async {
    final backend = _RecordingBackend();
    if (seed != null) {
      await backend.saveSummarySettings(seed);
    }
    if (workstation != null) {
      await backend.saveWorkstationSettings(workstation);
    }
    final controller = VoxstenController(backend: backend, autoInit: false);
    addTearDown(controller.dispose);
    await controller.initialize();
    // Controller startup legitimately reads the stored settings once. Count
    // only the panel's own behavior from here on.
    backend.resetCounters();

    await tester.binding.setSurfaceSize(const Size(1200, 1600));
    addTearDown(() => tester.binding.setSurfaceSize(null));

    await tester.pumpWidget(
      MaterialApp(
        theme: VoxstenTheme.dark(),
        home: Scaffold(
          body: SingleChildScrollView(
            child: SizedBox(
              width: 560,
              child: ListenableBuilder(
                listenable: controller,
                builder: (context, child) =>
                    SummarySettingsPanel(controller: controller),
              ),
            ),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    return (controller, backend);
  }

  testWidgets('opening the panel performs no network, install or download', (
    tester,
  ) async {
    final (controller, backend) = await boot(
      tester,
      seed: const SummarySettings(),
    );

    // Breaks if the panel refreshes models or installs a runtime on open.
    expect(
      find.byKey(const ValueKey<String>('summary-settings-panel')),
      findsOneWidget,
    );
    expect(find.byKey(const ValueKey<String>('summary-source')), findsOneWidget);
    expect(controller.summarySettings.source, 'ollama');
    expect(backend.networkCalls, 0);
    expect(backend.setKeyCalls, 0);
    expect(backend.installCalls, 0);
    expect(backend.downloadCalls, 0);
    expect(backend.summarySettingsSaves, 0);
  });

  testWidgets('saving a changed source preserves unrelated summary fields', (
    tester,
  ) async {
    const seed = SummarySettings(
      source: 'ollama',
      endpoint: 'https://llm.example.test/v1',
      model: 'gpt-test',
      ollama: 'custom-ollama',
      temperature: 0.65,
      maxTokens: 999,
      timeoutSecs: 123,
      promptPreset: 'brief',
      autoSummarize: false,
    );
    final (controller, backend) = await boot(tester, seed: seed);

    await tester.tap(find.text('Local GGUF'));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const ValueKey<String>('summary-gguf')),
      '/models/llm.gguf',
    );
    await tester.tap(find.byKey(const ValueKey<String>('summary-save')));
    await tester.pumpAndSettle();

    final saved = backend.lastSaved;
    expect(saved, isNotNull);
    // Breaks if save overwrites the whole object instead of merging.
    expect(saved!.source, 'gguf');
    expect(saved.gguf, '/models/llm.gguf');
    expect(saved.ollama, 'custom-ollama');
    expect(saved.endpoint, 'https://llm.example.test/v1');
    expect(saved.model, 'gpt-test');
    expect(saved.temperature, 0.65);
    expect(saved.maxTokens, 999);
    expect(saved.timeoutSecs, 123);
    expect(saved.promptPreset, 'brief');
    expect(saved.autoSummarize, isFalse);

    expect(controller.summarySettings.source, 'gguf');
    expect(backend.summarySettingsSaves, 1);
    // Saving preferences must never summarize or send a transcript.
    expect(backend.networkCalls, 0);
    expect(backend.installCalls, 0);
    expect(backend.downloadCalls, 0);
  });

  testWidgets('PrivateOffline blocks the external API source', (tester) async {
    final (controller, backend) = await boot(
      tester,
      seed: const SummarySettings(source: 'ollama', ollama: 'local-model'),
      workstation: const WorkstationSettings(
        activeProfile: 'private_offline',
        allowExternalNetwork: false,
      ),
    );

    // The blocked state is explained, not silently applied.
    expect(
      find.byKey(const ValueKey<String>('summary-private-block')),
      findsOneWidget,
    );

    // Breaks if a private profile can switch to the external API.
    await tester.tap(find.text('OpenAI-Compatible API'));
    await tester.pumpAndSettle();
    expect(find.byKey(const ValueKey<String>('summary-endpoint')), findsNothing);
    expect(find.byKey(const ValueKey<String>('summary-api-key')), findsNothing);

    // A local engine still saves normally, and nothing external is written.
    await tester.tap(find.text('Local GGUF'));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const ValueKey<String>('summary-gguf')),
      '/models/local.gguf',
    );
    await tester.tap(find.byKey(const ValueKey<String>('summary-save')));
    await tester.pumpAndSettle();

    expect(backend.lastSaved?.source, 'gguf');
    expect(backend.setKeyCalls, 0);
    expect(backend.networkCalls, 0);
    expect(controller.workstationSettings.allowExternalNetwork, isFalse);
  });

  testWidgets(
    'API key is optional: blank keeps it, explicit entry or remove writes it',
    (tester) async {
      final (controller, backend) = await boot(
        tester,
        seed: const SummarySettings(
          source: 'ollama',
          endpoint: 'https://llm.example.test/v1',
          model: 'gpt-test',
          ollama: 'local-model',
        ),
      );

      await tester.tap(find.text('OpenAI-Compatible API'));
      await tester.pumpAndSettle();
      expect(
        find.byKey(const ValueKey<String>('summary-api-key')),
        findsOneWidget,
      );

      // Blank field: save preferences but leave any stored key untouched.
      await tester.tap(find.byKey(const ValueKey<String>('summary-save')));
      await tester.pumpAndSettle();
      expect(backend.summarySettingsSaves, 1);
      expect(backend.lastSaved?.source, 'api');
      expect(backend.lastSaved?.endpoint, 'https://llm.example.test/v1');
      expect(backend.setKeyCalls, 0);

      // Explicit non-blank entry writes through set_summary_api_key.
      await tester.enterText(
        find.byKey(const ValueKey<String>('summary-api-key')),
        'test-key-not-real',
      );
      await tester.tap(find.byKey(const ValueKey<String>('summary-save')));
      await tester.pumpAndSettle();
      expect(backend.setKeyCalls, 1);
      expect(backend.lastKey, 'test-key-not-real');
      expect(backend.lastKeyEndpoint, 'https://llm.example.test/v1');

      // Explicit remove deletes the key with an empty value.
      await tester.tap(find.byKey(const ValueKey<String>('summary-remove-key')));
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const ValueKey<String>('summary-save')));
      await tester.pumpAndSettle();
      expect(backend.setKeyCalls, 2);
      expect(backend.lastKey, '');

      // No preference save ever triggered a network summarization.
      expect(backend.networkCalls, 0);
      expect(backend.installCalls, 0);
      expect(backend.downloadCalls, 0);
      expect(controller.summarySettings.source, 'api');
    },
  );
}
