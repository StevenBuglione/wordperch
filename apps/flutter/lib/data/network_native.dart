import 'package:flutter/services.dart';

import 'network.dart';

Network create() => const PhoneNetwork();

class PhoneNetwork implements Network {
  const PhoneNetwork();
  static const channel = MethodChannel('wordperch/network');

  @override
  Future<bool> unmetered() async {
    try {
      return await channel.invokeMethod<bool>('unmetered') ?? false;
    } on PlatformException catch (_) {
    } on MissingPluginException catch (_) {}
    return false;
  }

  @override
  void Function() listen(void Function() changed) {
    channel.setMethodCallHandler((call) async {
      if (call.method == 'changed') changed();
    });
    return () => channel.setMethodCallHandler(null);
  }
}
