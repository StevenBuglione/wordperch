import '../../domain/wire_values.dart';

typedef LastRun = ({
  String? system,
  String? model,
  Duration? sinceStart,
  List<Json> reports,
});

abstract interface class DeviceSystem {
  String get platform;
  Future<LastRun?> lastRun();
  Future<void> taken(int count);
  void watch(void Function() more);
}
