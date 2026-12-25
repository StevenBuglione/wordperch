import 'package:wordperch_playground/data/device_screen.dart';

class TestScreen implements DeviceScreen {
  TestScreen({this.on = false});
  bool on;
  final told = <bool>[];
  final pressed = <String>[];

  @override
  Future<void> stayOn({required bool on}) async {
    told.add(on);
    this.on = on;
  }

  @override
  Future<void> press(String key) async => pressed.add(key);
}
