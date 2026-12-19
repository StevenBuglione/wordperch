import 'dart:async';

class DeviceStorage {
  DeviceStorage(this.preferences);
  final Map<String, String> preferences;
  static DeviceStorage? get ephemeral =>
      Zone.current[DeviceStorage] as DeviceStorage?;

  T isolate<T>(T Function() work) =>
      runZoned(work, zoneValues: {DeviceStorage: this});

  Future<Map<String, String>> read(List<String> keys) async => {
    for (final k in keys) k: ?preferences[k],
  };

  Future<void> write(Map<String, String?> values) async {
    for (final entry in values.entries) {
      if (entry.value == null) {
        preferences.remove(entry.key);
      } else {
        preferences[entry.key] = entry.value!;
      }
    }
  }
}
