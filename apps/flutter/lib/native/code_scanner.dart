import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

enum CameraAccess { ready, refused, missing }

@immutable
class SeenCode {
  const SeenCode(this.text, [this.place]);
  final String text;
  final Rect? place;
}

abstract interface class CodeScanner {
  Future<bool> available();
  Future<CameraAccess> start(ValueChanged<SeenCode> seen);
  Future<void> stop();
  Future<void> openSettings();
  Widget picture();
}

class PhoneCodeScanner implements CodeScanner {
  const PhoneCodeScanner();
  static const _channel = MethodChannel('wordperch/scanner');
  static bool get _supported =>
      !kIsWeb && defaultTargetPlatform == TargetPlatform.iOS;

  @override
  Future<bool> available() async {
    if (!_supported) return false;
    try {
      return await _channel.invokeMethod<bool>('available') ?? false;
    } on PlatformException {
      return false;
    } on MissingPluginException {
      return false;
    }
  }

  @override
  Future<CameraAccess> start(ValueChanged<SeenCode> seen) async {
    _channel.setMethodCallHandler((call) async {
      if (call.method != 'seen') return;
      if (_code(call.arguments) case final code?) seen(code);
    });
    try {
      return switch (await _channel.invokeMethod<String>('start')) {
        'ready' => CameraAccess.ready,
        'refused' => CameraAccess.refused,
        _ => CameraAccess.missing,
      };
    } on PlatformException {
      return CameraAccess.missing;
    }
  }

  static SeenCode? _code(Object? message) {
    if (message case {'text': final String text}) {
      return SeenCode(text, switch (message) {
        {
          'left': final double left,
          'top': final double top,
          'width': final double width,
          'height': final double height,
        } =>
          Rect.fromLTWH(left, top, width, height),
        _ => null,
      });
    }
    return null;
  }

  @override
  Future<void> stop() async {
    _channel.setMethodCallHandler(null);
    await _channel.invokeMethod<void>('stop');
  }

  @override
  Future<void> openSettings() => _channel.invokeMethod<void>('settings');

  @override
  Widget picture() => const UiKitView(
    viewType: 'wordperch/scanner',
    hitTestBehavior: PlatformViewHitTestBehavior.transparent,
  );
}
