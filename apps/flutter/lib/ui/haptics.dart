import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

import '../domain/touch_feel.dart';

abstract final class Haptics {
  static bool get _supported =>
      !kIsWeb &&
      (defaultTargetPlatform == TargetPlatform.iOS ||
          defaultTargetPlatform == TargetPlatform.android);

  static final _turns = FeelTurns();

  static void _feel(TouchFeel feel) {
    if (!_supported || !_turns.ask(feel)) return;
    scheduleMicrotask(() {
      if (_turns.take() case final chosen?) unawaited(_play(chosen));
    });
  }

  static Future<void> _play(TouchFeel feel) => switch (feel) {
    TouchFeel.selection => HapticFeedback.selectionClick(),
    TouchFeel.press => HapticFeedback.lightImpact(),
    TouchFeel.open => HapticFeedback.mediumImpact(),
    TouchFeel.set => HapticFeedback.mediumImpact(),
    TouchFeel.limit => HapticFeedback.heavyImpact(),
    TouchFeel.success => HapticFeedback.successNotification(),
    TouchFeel.warning => HapticFeedback.warningNotification(),
  };

  static void selection() => _feel(TouchFeel.selection);
  static void step(num next, {required num low, required num high}) =>
      _feel(TouchFeel.at(next, low: low, high: high));
  static void press() => _feel(TouchFeel.press);
  static void open() => _feel(TouchFeel.open);
  static void set() => _feel(TouchFeel.set);
  static void limit() => _feel(TouchFeel.limit);
  static void success() => _feel(TouchFeel.success);
  static void warning() => _feel(TouchFeel.warning);
}
