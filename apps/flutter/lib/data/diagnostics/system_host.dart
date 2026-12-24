import 'dart:io';

import 'package:flutter/services.dart';

import '../../domain/wire_values.dart';
import 'last_run.dart';

class PlatformSystem implements DeviceSystem {
  const PlatformSystem({required this.tv});
  static const _channel = MethodChannel('wordperch/diagnostics');
  final bool Function() tv;

  @override
  String get platform => tv() ? 'tv' : Platform.operatingSystem;

  bool get _hosted => Platform.isAndroid || Platform.isIOS;

  @override
  Future<LastRun?> lastRun() async {
    if (!_hosted) return null;
    final told = await _channel.invokeMapMethod<String, Object?>('lastRun');
    if (told == null) return null;
    return (
      system: told['system'] as String?,
      model: told['model'] as String?,
      sinceStart: switch (told['sinceStart']) {
        final int ms => Duration(milliseconds: ms),
        _ => null,
      },
      reports: [
        for (final one in told['reports'] as List? ?? const <Object?>[])
          Json.from(one as Map),
      ],
    );
  }

  @override
  Future<void> taken(int count) async {
    if (_hosted) await _channel.invokeMethod<void>('taken', count);
  }

  @override
  void watch(void Function() more) {
    if (!_hosted) return;
    _channel.setMethodCallHandler((call) async {
      if (call.method == 'more') more();
    });
  }
}
