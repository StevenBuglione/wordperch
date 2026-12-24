import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import 'device_screen_native.dart';

Future<bool> ask() async {
  if (defaultTargetPlatform != TargetPlatform.iOS) return false;
  try {
    return await PhoneScreen.channel.invokeMethod<bool>('wantsSolid') ?? false;
  } on PlatformException catch (_) {
    return false;
  } on MissingPluginException catch (_) {
    return false;
  }
}
