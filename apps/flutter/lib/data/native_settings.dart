import 'dart:io';

import 'package:flutter/services.dart';

const _channel = MethodChannel('wordperch/installation');
Future<Map<String, String>> read(List<String> keys) async {
  if (!Platform.isAndroid && !Platform.isIOS) {
    throw UnsupportedError('No native host');
  }
  return readKnown(
    keys,
    (keys) async =>
        (await _channel.invokeMapMethod<String, String>('readDisplay', keys)) ??
        {},
  );
}

Future<Map<String, String>> readKnown(
  List<String> keys,
  Future<Map<String, String>> Function(List<String> keys) ask,
) async {
  bool unknown(PlatformException refusal) => refusal.code == 'invalid_key';
  try {
    return await ask(keys);
  } on PlatformException catch (refusal) {
    if (!unknown(refusal) || keys.length < 2) rethrow;
  }
  final found = <String, String>{};
  for (final key in keys) {
    try {
      found.addAll(await ask([key]));
    } on PlatformException catch (refusal) {
      if (!unknown(refusal)) rethrow;
    }
  }
  return found;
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
