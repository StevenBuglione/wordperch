import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

abstract final class Haptics {
  static bool get _supported =>
      !kIsWeb &&
      (defaultTargetPlatform == TargetPlatform.iOS ||
          defaultTargetPlatform == TargetPlatform.android);

  static void _play(Future<void> Function() feedback) {
    if (_supported) unawaited(feedback());
  }

  static void select() => _play(HapticFeedback.selectionClick);
  static void press() => _play(HapticFeedback.lightImpact);
  static void commit() => _play(HapticFeedback.mediumImpact);
}
