import 'package:flutter/services.dart';

import 'device_screen.dart';

DeviceScreen create() => const PhoneScreen();

class PhoneScreen implements DeviceScreen {
  const PhoneScreen();
  static const channel = MethodChannel('wordperch/screen');

  @override
  Future<void> stayOn({required bool on}) async {
    try {
      await channel.invokeMethod<void>('stayOn', on);
    } on PlatformException catch (_) {
    } on MissingPluginException catch (_) {}
  }
}
