import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import '../device_storage.dart';

typedef DownloadSaid = ({
  String id,
  String title,
  String text,
  int percent,
  String heading,
  String pause,
});

abstract interface class DownloadSign {
  Future<bool> show(DownloadSaid said);
  Future<void> hide();
  void listen({
    required void Function(String id) pause,
    required void Function() ended,
  });
  void leave();
}

DownloadSign? deviceDownloadSign() =>
    !kIsWeb &&
        DeviceStorage.ephemeral == null &&
        defaultTargetPlatform == TargetPlatform.android
    ? const PhoneDownloadSign()
    : null;

class PhoneDownloadSign implements DownloadSign {
  const PhoneDownloadSign();
  static const channel = MethodChannel('wordperch/downloads');

  @override
  Future<bool> show(DownloadSaid said) async {
    try {
      return await channel.invokeMethod<bool>('show', {
            'id': said.id,
            'title': said.title,
            'text': said.text,
            'percent': said.percent,
            'heading': said.heading,
            'pause': said.pause,
          }) ??
          false;
    } on PlatformException catch (_) {
    } on MissingPluginException catch (_) {}
    return false;
  }

  @override
  Future<void> hide() async {
    try {
      await channel.invokeMethod<void>('hide');
    } on PlatformException catch (_) {
    } on MissingPluginException catch (_) {}
  }

  @override
  void listen({
    required void Function(String id) pause,
    required void Function() ended,
  }) => channel.setMethodCallHandler((call) async {
    switch (call.method) {
      case 'pause':
        pause(call.arguments as String);
      case 'ended':
        ended();
    }
  });

  @override
  void leave() => channel.setMethodCallHandler(null);
}
