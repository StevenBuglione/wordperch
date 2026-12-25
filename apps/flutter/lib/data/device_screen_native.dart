import 'package:flutter/services.dart';

import 'device_screen.dart';

DeviceScreen create() => const PhoneScreen();

class PhoneScreen implements DeviceScreen {
  const PhoneScreen();
  static const channel = MethodChannel('wordperch/screen');

  @override
  Future<void> stayOn({required bool on}) => _call('stayOn', on);

  @override
  Future<void> press(String key) => _call('press', key);

  Future<void> _call(String method, Object argument) async {
    try {
      await channel.invokeMethod<void>(method, argument);
    } on PlatformException catch (_) {
    } on MissingPluginException catch (_) {}
  }
}
