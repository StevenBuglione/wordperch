import 'package:flutter/animation.dart';

abstract final class PortraitDock {
  static const tabs = 62.0;
  static const gap = 8.0;
  static const height = 48.0;
  static const lift = tabs + gap;
  static const expanded = lift + height;
  static const inset = (tabs - height) / 2;
  static const duration = 350;
  static const narrow = Interval(0, .82, curve: Cubic(.28, .3, .18, 1));
  static const descend = Interval(.2, 1, curve: Cubic(.4, .04, .37, 1));

  static double edge(double width) => ((width - 360) / 10 + 16).clamp(16, 20);

  static ({double bottom, double inset}) player(double width, double fold) => (
    bottom: lift + (inset - lift) * descend.transform(fold),
    inset: playerInset(width) * narrow.transform(fold),
  );

  static double playerInset(double width) =>
      ((width - 168) / 2).clamp(height + inset + 4, height + inset + gap);
}
