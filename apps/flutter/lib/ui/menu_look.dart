import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import 'tones.dart';

class MenuLook {
  const MenuLook._(this.grown, this.tone);
  factory MenuLook.of(BuildContext context) => MenuLook._(
    MediaQuery.textScalerOf(context).scale(words) / words,
    Tones.of(context),
  );
  final double grown;
  final Tones tone;

  static const width = 250.0, widest = 346.0, inset = 10.0;
  static const row = 42.0, tiles = 58.0, gap = 22.0, rule = 14.0;
  static const words = 17.0, small = 13.0, value = 15.0;
  static const mark = 23.0, tile = 26.0, tick = 18.0, arrow = 17.0;
  static const picks = 19.0;
  static const markStart = 9.0, markRoom = 45.0;
  static const bare = 18.0, end = 14.0, arrowEnd = 12.0;
  static const round = 21.0;

  bool get large => grown > 1.3;
  double get marks => math.min(grown, 1.7);

  static double widthOf(BuildContext context) =>
      (width * MenuLook.of(context).marks).clamp(width, widest);

  bool get pale => tone == Tones.paper;
  Color get ink => pale ? Colors.black : tone.ink;
  Color get quiet => switch (tone) {
    Tones.paper => const Color(0xff212121),
    Tones.contrast => tone.secondary,
    _ => const Color(0xffd2d2d7),
  };
  Color get awaited => pale ? const Color(0x4d3c3c43) : const Color(0x4debebf5);
  Color danger(BuildContext context) =>
      switch ((pale, MediaQuery.highContrastOf(context))) {
        (true, true) => const Color(0xff960b0b),
        (true, false) => const Color(0xccf50005),
        (false, true) when tone != Tones.contrast => const Color(0xffffb3ad),
        _ => Theme.of(context).colorScheme.error,
      };

  Color get held => switch (tone) {
    Tones.paper => const Color(0x14000000),
    Tones.contrast => const Color(0x4dffffff),
    _ => const Color(0x1fffffff),
  };

  Color get line => switch (tone) {
    Tones.paper => const Color(0x1f000000),
    Tones.contrast => const Color(0x99ffffff),
    _ => const Color(0x21ffffff),
  };
}
