import 'dart:io';

import 'package:flutter/services.dart';

const _channel = MethodChannel('wordperch/installation');
Future<Map<String, String>> read(List<String> keys) async {
  if (!Platform.isAndroid && !Platform.isIOS) {
    throw UnsupportedError('No native host');
  }
  return (await _channel.invokeMapMethod<String, String>(
        'readDisplay',
        keys,
      )) ??
      {};
}

Future<void> write(Map<String, String?> changes) =>
    _channel.invokeMethod<void>('writeDisplay', changes);

Future<void> leaveOutOfBackup(String folder) async {
  if (!Platform.isIOS) return;
  try {
    await _channel.invokeMethod<void>('leaveOutOfBackup', folder);
  } on PlatformException catch (_) {
  } on MissingPluginException catch (_) {}
}
