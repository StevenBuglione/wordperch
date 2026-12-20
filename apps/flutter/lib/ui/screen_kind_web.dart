import 'dart:math' as math;

import 'package:web/web.dart' as web;

bool get browserTablet =>
    !browserPhone &&
    web.window.navigator.maxTouchPoints > 0 &&
    web.window.matchMedia('(pointer: coarse)').matches;

bool get browserPhone {
  final window = web.window;
  final screen = window.screen;
  final short = math.min(screen.width, screen.height);
  return short > 0 &&
      short < 600 &&
      (window.navigator.maxTouchPoints > 0 ||
          window.matchMedia('(pointer: coarse)').matches);
}
