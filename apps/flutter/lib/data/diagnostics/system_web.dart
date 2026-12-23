import 'package:web/web.dart' as web;

import '../../domain/wire_values.dart';
import 'last_run.dart';

class PlatformSystem implements DeviceSystem {
  const PlatformSystem({required this.tv});
  final bool Function() tv;

  @override
  String get platform => 'web';

  @override
  Future<LastRun?> lastRun() async => (
    system: null,
    model: null,
    sinceStart: Duration(milliseconds: web.window.performance.now().round()),
    reports: const <Json>[],
  );

  @override
  Future<void> taken(int count) async {}

  @override
  void watch(void Function() more) {}
}
