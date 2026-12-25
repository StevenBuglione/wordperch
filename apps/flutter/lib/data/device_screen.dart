import 'device_screen_native.dart'
    if (dart.library.js_interop) 'device_screen_web.dart'
    as platform;

abstract interface class DeviceScreen {
  factory DeviceScreen() => platform.create();
  Future<void> stayOn({required bool on});
  Future<void> press(String key);
}
