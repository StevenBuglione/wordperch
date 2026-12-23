import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import 'light.dart';
import 'spec.dart';

void weather(
  Canvas canvas,
  Size size,
  SceneSpec spec,
  SceneLight light,
  double turn, {
  required bool behind,
}) {
  final inside = spec.place.inside;
  if (inside && spec.weather != Weather.fog) return;
  final random = math.Random(behind ? 3 : 8);
  final w = size.width, h = size.height;
  switch (spec.weather) {
    case Weather.rain || Weather.storm:
      final hard = spec.weather == Weather.storm;
      final paint = Paint()
        ..color = Colors.white.withValues(alpha: behind ? .16 : .26)
        ..strokeWidth = behind ? .9 : 1.3
        ..strokeCap = StrokeCap.round;
      for (var i = 0; i < (hard ? 90 : 60); i++) {
        final pace = 18 + random.nextInt(10);
        final y = ((random.nextDouble() + turn * pace) % 1) * (h + 60) - 30;
        final x = random.nextDouble() * (w + 80) - y * (hard ? .26 : .1);
        final long = (behind ? 11.0 : 19.0) * (hard ? 1.4 : 1);
        canvas.drawLine(
          Offset(x, y),
          Offset(x - long * (hard ? .26 : .1), y + long),
          paint,
        );
      }
      final flash = math.max(0, 1 - ((turn * 3) % 1 - .1).abs() * 40);
      if (hard && !behind && flash > 0) {
        canvas.drawRect(
          Offset.zero & size,
          Paint()..color = Colors.white.withValues(alpha: .22 * flash),
        );
      }
    case Weather.snow:
      for (var i = 0; i < 60; i++) {
        final pace = 2 + random.nextInt(3);
        final y = ((random.nextDouble() + turn * pace) % 1) * (h + 20) - 10;
        final x =
            random.nextDouble() * w +
            math.sin(turn * math.pi * 2 * pace + i) * 9;
        canvas.drawCircle(
          Offset(x, y),
          (behind ? 1 : 1.6) + random.nextDouble() * 1.4,
          Paint()..color = Colors.white.withValues(alpha: behind ? .5 : .8),
        );
      }
    case Weather.fog:
      for (var i = 0; i < 4; i++) {
        final x = w * (.5 + .4 * math.sin(turn * math.pi * 2 + i * 1.7));
        final at = Offset(x, h * (.52 + i * .1));
        canvas.drawCircle(
          at,
          w * .8,
          Paint()
            ..shader = ui.Gradient.radial(at, w * .8, [
              light.low.withValues(alpha: inside ? .10 : .26),
              light.low.withValues(alpha: 0),
            ]),
        );
      }
    case Weather.wind:
      if (behind) return;
      for (var i = 0; i < 16; i++) {
        final pace = 4 + random.nextInt(4);
        final x = ((random.nextDouble() + turn * pace) % 1) * (w + 40) - 20;
        final y =
            h * random.nextDouble() * .8 +
            math.sin(turn * math.pi * 8 + i) * 16;
        canvas
          ..save()
          ..translate(x, y)
          ..rotate(turn * math.pi * 12 + i)
          ..drawOval(
            const Rect.fromLTWH(-4, -1.6, 8, 3.2),
            Paint()..color = const Color(0xffcf8f4a).withValues(alpha: .8),
          )
          ..restore();
      }
    case Weather.clear || Weather.cloud:
      break;
  }
}
