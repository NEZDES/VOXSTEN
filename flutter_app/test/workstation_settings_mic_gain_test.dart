import 'package:flutter_test/flutter_test.dart';
import 'package:voxsten_flutter/bridge/voxsten_models.dart';

/// Microphone gain is a persisted workstation preference, not ephemeral UI
/// state. These tests pin the wire contract (`mic_gain`) the Rust backend
/// reads and writes, so the slider value survives an application restart.
void main() {
  group('WorkstationSettings.micGain', () {
    test('defaults to 1.0 when the field is absent', () {
      final settings = WorkstationSettings.fromJson(const <String, dynamic>{});
      expect(settings.micGain, 1.0);
    });

    test('round-trips a persisted gain through JSON', () {
      final settings = const WorkstationSettings().copyWith(micGain: 3.5);
      final json = settings.toJson();
      expect(json['mic_gain'], 3.5);

      final restored = WorkstationSettings.fromJson(json);
      expect(restored.micGain, 3.5);
    });

    test('copyWith preserves micGain when other fields change', () {
      final settings = const WorkstationSettings().copyWith(micGain: 2.0);
      final changed = settings.copyWith(theme: 'light', selectedMicrophone: 'usb');
      expect(changed.micGain, 2.0);
    });
  });
}
