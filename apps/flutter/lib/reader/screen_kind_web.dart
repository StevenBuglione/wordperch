import 'dart:math' as math;
import 'package:web/web.dart' as web;

/// A tablet's keyboard can shrink the viewport below 540 CSS pixels.
/// Match WebPlatform.phoneScreen using the physical, orientation-safe size.
bool get browserPhone {
  final window = web.window;
  final screen = window.screen;
  final short = math.min(screen.width, screen.height);
  return short > 0 &&
      short < 600 &&
      (window.navigator.maxTouchPoints > 0 ||
          window.matchMedia('(pointer: coarse)').matches);
}
